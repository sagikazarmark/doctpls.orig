//! Main template engine API.

use std::path::Path;

use serde_json::Value as JsonValue;

use crate::ast::TemplateAst;
use crate::error::{Result, TemplateError};
use crate::formats::docx::DocxProcessor;
use crate::formats::html::HtmlProcessor;
use crate::formats::xml::XmlProcessor;
use crate::formats::TemplateFormat;
use crate::parser::parse;
use crate::renderer::MissingVariableBehavior;
use crate::value::Value;

/// Engine configuration
#[derive(Clone)]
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
    /// Create new default configuration
    pub fn new() -> Self {
        Self::default()
    }

    /// Set missing variable behavior
    pub fn missing_variable_behavior(mut self, behavior: MissingVariableBehavior) -> Self {
        self.missing_variable_behavior = behavior;
        self
    }

    /// Set auto-escape
    pub fn auto_escape(mut self, enabled: bool) -> Self {
        self.auto_escape = enabled;
        self
    }

    /// Set strict mode
    pub fn strict_mode(mut self, enabled: bool) -> Self {
        self.strict_mode = enabled;
        self
    }
}

/// Compiled template (can be reused with different data)
pub struct Template {
    format: TemplateFormat,
    /// For HTML/XML: the AST
    ast: Option<TemplateAst>,
    /// For DOCX: the compiled archive
    docx_bytes: Option<Vec<u8>>,
}

/// Main template engine
pub struct Engine {
    config: EngineConfig,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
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
    pub fn compile(&self, template: &str, format: Option<TemplateFormat>) -> Result<Template> {
        let format = format.unwrap_or(TemplateFormat::Html);

        match format {
            TemplateFormat::Html | TemplateFormat::Xml => {
                let ast = parse(template)?;
                Ok(Template {
                    format,
                    ast: Some(ast),
                    docx_bytes: None,
                })
            }
            TemplateFormat::Docx => {
                Err(TemplateError::InvalidDocx {
                    message: "use compile_bytes for DOCX templates".to_string(),
                })
            }
        }
    }

    /// Compile a template from file
    pub fn compile_file(&self, path: impl AsRef<Path>) -> Result<Template> {
        let path = path.as_ref();

        // Detect format from extension
        let format = path
            .extension()
            .and_then(|ext| ext.to_str())
            .and_then(TemplateFormat::from_extension)
            .or_else(|| {
                // Try to detect from content
                std::fs::read(path).ok().and_then(|content| TemplateFormat::from_content(&content))
            })
            .unwrap_or(TemplateFormat::Html);

        match format {
            TemplateFormat::Html | TemplateFormat::Xml => {
                let content = std::fs::read_to_string(path).map_err(|e| TemplateError::IoError {
                    operation: "read".to_string(),
                    path: path.to_path_buf(),
                    message: e.to_string(),
                })?;
                self.compile(&content, Some(format))
            }
            TemplateFormat::Docx => {
                let bytes = std::fs::read(path).map_err(|e| TemplateError::IoError {
                    operation: "read".to_string(),
                    path: path.to_path_buf(),
                    message: e.to_string(),
                })?;
                self.compile_bytes(&bytes, format)
            }
        }
    }

    /// Compile a template from bytes (for DOCX)
    pub fn compile_bytes(&self, bytes: &[u8], format: TemplateFormat) -> Result<Template> {
        match format {
            TemplateFormat::Docx => {
                // Validate DOCX structure by creating processor
                let processor = DocxProcessor::new();
                let _ = processor.compile(bytes)?;

                Ok(Template {
                    format,
                    ast: None,
                    docx_bytes: Some(bytes.to_vec()),
                })
            }
            TemplateFormat::Html | TemplateFormat::Xml => {
                let content = String::from_utf8(bytes.to_vec())
                    .map_err(|e| TemplateError::InvalidDocx { message: e.to_string() })?;
                self.compile(&content, Some(format))
            }
        }
    }

    /// Render template with JSON data, returning string (for HTML/XML)
    pub fn render(&self, template: &Template, data: &JsonValue) -> Result<String> {
        let value: Value = data.clone().into();

        match template.format {
            TemplateFormat::Html => {
                let mut processor = HtmlProcessor::new();
                processor.auto_escape = self.config.auto_escape;
                processor.missing_behavior = self.config.missing_variable_behavior;
                processor.render(template.ast.as_ref().unwrap(), value)
            }
            TemplateFormat::Xml => {
                let mut processor = XmlProcessor::new();
                processor.auto_escape = self.config.auto_escape;
                processor.missing_behavior = self.config.missing_variable_behavior;
                processor.render(template.ast.as_ref().unwrap(), value)
            }
            TemplateFormat::Docx => {
                Err(TemplateError::InvalidDocx {
                    message: "use render_to_bytes for DOCX templates".to_string(),
                })
            }
        }
    }

    /// Render template with JSON data, returning bytes (for DOCX)
    pub fn render_to_bytes(&self, template: &Template, data: &JsonValue) -> Result<Vec<u8>> {
        let value: Value = data.clone().into();

        match template.format {
            TemplateFormat::Docx => {
                let bytes = template.docx_bytes.as_ref().ok_or_else(|| TemplateError::InvalidDocx {
                    message: "template not compiled".to_string(),
                })?;

                let mut processor = DocxProcessor::new();
                processor.missing_behavior = self.config.missing_variable_behavior;
                processor.render_bytes(bytes, value)
            }
            TemplateFormat::Html | TemplateFormat::Xml => {
                let rendered = self.render(template, data)?;
                Ok(rendered.into_bytes())
            }
        }
    }

    /// Convenience: compile and render in one step
    pub fn render_str(&self, template: &str, data: &JsonValue) -> Result<String> {
        let compiled = self.compile(template, None)?;
        self.render(&compiled, data)
    }

    /// Convenience: compile and render file
    pub fn render_file(
        &self,
        template_path: impl AsRef<Path>,
        data: &JsonValue,
        output_path: impl AsRef<Path>,
    ) -> Result<()> {
        let template_path = template_path.as_ref();
        let output_path = output_path.as_ref();

        let compiled = self.compile_file(template_path)?;

        match compiled.format {
            TemplateFormat::Docx => {
                let bytes = self.render_to_bytes(&compiled, data)?;
                std::fs::write(output_path, bytes).map_err(|e| TemplateError::IoError {
                    operation: "write".to_string(),
                    path: output_path.to_path_buf(),
                    message: e.to_string(),
                })?;
            }
            TemplateFormat::Html | TemplateFormat::Xml => {
                let rendered = self.render(&compiled, data)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_engine_simple() {
        let engine = Engine::new();
        let result = engine.render_str("Hello, {{ name }}!", &json!({"name": "World"})).unwrap();
        assert_eq!(result, "Hello, World!");
    }

    #[test]
    fn test_engine_config() {
        let config = EngineConfig::new()
            .missing_variable_behavior(MissingVariableBehavior::Empty)
            .auto_escape(false);

        let engine = Engine::with_config(config);
        let result = engine.render_str("{{ missing }}", &json!({})).unwrap();
        assert_eq!(result, "");
    }

    #[test]
    fn test_engine_html_auto_escape() {
        let engine = Engine::new();
        let result = engine
            .render_str("{{ content }}", &json!({"content": "<script>alert('xss')</script>"}))
            .unwrap();
        assert!(result.contains("&lt;script&gt;"));
    }

    #[test]
    fn test_engine_compile_and_reuse() {
        let engine = Engine::new();
        let template = engine.compile("Hello, {{ name }}!", None).unwrap();

        let result1 = engine.render(&template, &json!({"name": "Alice"})).unwrap();
        let result2 = engine.render(&template, &json!({"name": "Bob"})).unwrap();

        assert_eq!(result1, "Hello, Alice!");
        assert_eq!(result2, "Hello, Bob!");
    }
}
