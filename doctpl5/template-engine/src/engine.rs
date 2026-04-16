//! Main engine for template rendering

use std::path::Path;

use serde_json::Value as JsonValue;

use crate::ast::TemplateAst;
use crate::error::TemplateError;
use crate::formats::{detect_format, DocxProcessor};
use crate::parser::Parser;
use crate::renderer::{RenderContext, RenderFormat, Renderer};
use crate::value::Value;

/// Detected or specified template format
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateFormat {
    Html,
    Xml,
    Docx,
}

/// Behavior when a variable is missing from data
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum MissingVariableBehavior {
    /// Return an error
    #[default]
    Strict,
    /// Keep placeholder as-is
    Preserve,
    /// Replace with empty string
    Empty,
}

/// Engine configuration
#[derive(Debug, Clone)]
pub struct EngineConfig {
    /// Behavior when a variable is missing from data
    pub missing_variable_behavior: MissingVariableBehavior,
    /// Auto-escape output (HTML entities for HTML, XML entities for XML)
    pub auto_escape: bool,
    /// Strict mode: fail on any warning
    pub strict_mode: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            missing_variable_behavior: MissingVariableBehavior::Strict,
            auto_escape: true,
            strict_mode: false,
        }
    }
}

impl EngineConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn missing_variable_behavior(mut self, behavior: MissingVariableBehavior) -> Self {
        self.missing_variable_behavior = behavior;
        self
    }

    pub fn auto_escape(mut self, enabled: bool) -> Self {
        self.auto_escape = enabled;
        self
    }

    pub fn strict_mode(mut self, enabled: bool) -> Self {
        self.strict_mode = enabled;
        self
    }
}

/// Compiled template (can be reused with different data)
pub struct Template {
    format: TemplateFormat,
    ast: TemplateAst,
    /// Original bytes for DOCX (needed for ZIP repacking)
    original_bytes: Option<Vec<u8>>,
}

/// Main template engine
pub struct Engine {
    config: EngineConfig,
}

impl Engine {
    /// Create engine with default configuration
    pub fn new() -> Self {
        Self {
            config: EngineConfig::default(),
        }
    }

    /// Create engine with custom configuration
    pub fn with_config(config: EngineConfig) -> Self {
        Self { config }
    }

    /// Compile a template from string (format auto-detected or specified)
    pub fn compile(
        &self,
        template: &str,
        format: Option<TemplateFormat>,
    ) -> Result<Template, TemplateError> {
        let format = format.unwrap_or(TemplateFormat::Html);
        let mut parser = Parser::new(template);
        let ast = parser.parse()?;

        Ok(Template {
            format,
            ast,
            original_bytes: None,
        })
    }

    /// Compile a template from file
    pub fn compile_file(&self, path: impl AsRef<Path>) -> Result<Template, TemplateError> {
        let path = path.as_ref();
        let format = detect_format(path);

        if format == TemplateFormat::Docx {
            let bytes = std::fs::read(path).map_err(|e| TemplateError::IoError {
                operation: "read".to_string(),
                path: path.to_path_buf(),
                message: e.to_string(),
            })?;
            return self.compile_bytes(&bytes, format);
        }

        let content = std::fs::read_to_string(path).map_err(|e| TemplateError::IoError {
            operation: "read".to_string(),
            path: path.to_path_buf(),
            message: e.to_string(),
        })?;

        self.compile(&content, Some(format))
    }

    /// Compile a template from bytes (for DOCX)
    pub fn compile_bytes(
        &self,
        bytes: &[u8],
        format: TemplateFormat,
    ) -> Result<Template, TemplateError> {
        match format {
            TemplateFormat::Docx => {
                let processor = DocxProcessor::new();
                let (template_content, _) = processor.extract(bytes)?;

                let mut parser = Parser::new(&template_content);
                let ast = parser.parse()?;

                Ok(Template {
                    format,
                    ast,
                    original_bytes: Some(bytes.to_vec()),
                })
            }
            _ => {
                let content = String::from_utf8(bytes.to_vec()).map_err(|e| {
                    TemplateError::InvalidDocx {
                        message: format!("Invalid UTF-8: {}", e),
                    }
                })?;
                self.compile(&content, Some(format))
            }
        }
    }

    /// Render template with JSON data, returning string (for HTML/XML)
    pub fn render(&self, template: &Template, data: &JsonValue) -> Result<String, TemplateError> {
        let value = Value::from(data.clone());
        let render_format = match template.format {
            TemplateFormat::Html => RenderFormat::Html,
            TemplateFormat::Xml => RenderFormat::Xml,
            TemplateFormat::Docx => RenderFormat::Docx,
        };

        let mut ctx = RenderContext::new(value)
            .with_missing_behavior(self.config.missing_variable_behavior)
            .with_auto_escape(self.config.auto_escape)
            .with_format(render_format);

        let renderer = Renderer::new();
        renderer.render(&template.ast, &mut ctx)
    }

    /// Render template with JSON data, returning bytes (for DOCX)
    pub fn render_to_bytes(
        &self,
        template: &Template,
        data: &JsonValue,
    ) -> Result<Vec<u8>, TemplateError> {
        match template.format {
            TemplateFormat::Docx => {
                let original_bytes = template.original_bytes.as_ref().ok_or_else(|| {
                    TemplateError::InvalidDocx {
                        message: "No original DOCX bytes available".to_string(),
                    }
                })?;

                let processor = DocxProcessor::new();
                processor.render(original_bytes, data, &self.config)
            }
            _ => {
                let rendered = self.render(template, data)?;
                Ok(rendered.into_bytes())
            }
        }
    }

    /// Convenience: compile and render in one step
    pub fn render_str(&self, template: &str, data: &JsonValue) -> Result<String, TemplateError> {
        let compiled = self.compile(template, None)?;
        self.render(&compiled, data)
    }

    /// Convenience: compile and render file
    pub fn render_file(
        &self,
        template_path: impl AsRef<Path>,
        data: &JsonValue,
        output_path: impl AsRef<Path>,
    ) -> Result<(), TemplateError> {
        let template_path = template_path.as_ref();
        let output_path = output_path.as_ref();

        let template = self.compile_file(template_path)?;
        let format = detect_format(template_path);

        match format {
            TemplateFormat::Docx => {
                let bytes = self.render_to_bytes(&template, data)?;
                std::fs::write(output_path, bytes).map_err(|e| TemplateError::IoError {
                    operation: "write".to_string(),
                    path: output_path.to_path_buf(),
                    message: e.to_string(),
                })?;
            }
            _ => {
                let rendered = self.render(&template, data)?;
                std::fs::write(output_path, rendered).map_err(|e| TemplateError::IoError {
                    operation: "write".to_string(),
                    path: output_path.to_path_buf(),
                    message: e.to_string(),
                })?;
            }
        }

        Ok(())
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn engine_simple_render() {
        let engine = Engine::new();
        let result = engine
            .render_str("Hello, {{ name }}!", &json!({"name": "World"}))
            .unwrap();
        assert_eq!(result, "Hello, World!");
    }

    #[test]
    fn engine_missing_variable_strict() {
        let engine = Engine::new();
        let result = engine.render_str("{{ missing }}", &json!({}));
        assert!(result.is_err());
    }

    #[test]
    fn engine_missing_variable_empty() {
        let engine = Engine::with_config(
            EngineConfig::new().missing_variable_behavior(MissingVariableBehavior::Empty),
        );
        let result = engine.render_str("{{ missing }}", &json!({})).unwrap();
        assert_eq!(result, "");
    }

    #[test]
    fn engine_missing_variable_preserve() {
        let engine = Engine::with_config(
            EngineConfig::new().missing_variable_behavior(MissingVariableBehavior::Preserve),
        );
        let result = engine.render_str("{{ missing }}", &json!({})).unwrap();
        assert_eq!(result, "{{ missing }}");
    }

    #[test]
    fn engine_auto_escape() {
        let engine = Engine::new();
        let result = engine
            .render_str("{{ content }}", &json!({"content": "<script>"}))
            .unwrap();
        assert_eq!(result, "&lt;script&gt;");
    }

    #[test]
    fn engine_no_auto_escape() {
        let engine = Engine::with_config(EngineConfig::new().auto_escape(false));
        let result = engine
            .render_str("{{ content }}", &json!({"content": "<script>"}))
            .unwrap();
        assert_eq!(result, "<script>");
    }
}
