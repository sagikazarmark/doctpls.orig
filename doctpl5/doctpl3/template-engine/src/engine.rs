//! Main template engine implementation.
//!
//! The `TemplateEngine` struct provides the main interface for rendering
//! templates with JSON data. It supports HTML, XML, and DOCX formats.

use crate::config::{EngineConfig, MissingVariableBehavior};
use crate::docx::{normalize_docx_xml, DocxArchive, expand_table_row_loops};
use crate::error::RenderError;
use crate::filters::register_custom_filters;
use crate::format::{detect_format, Format};
use minijinja::{Environment, UndefinedBehavior};
use serde_json::Value;
use std::io::Cursor;

/// The main template engine.
pub struct TemplateEngine {
    env: Environment<'static>,
    #[allow(dead_code)]
    config: EngineConfig,
}

impl TemplateEngine {
    /// Create a new template engine with the given configuration.
    pub fn new(config: EngineConfig) -> Self {
        let mut env = Environment::new();

        // Register custom filters
        register_custom_filters(&mut env);

        // Configure undefined behavior
        match config.missing_variable_behavior {
            MissingVariableBehavior::Strict => {
                env.set_undefined_behavior(UndefinedBehavior::Strict);
            }
            MissingVariableBehavior::Empty => {
                env.set_undefined_behavior(UndefinedBehavior::Lenient);
            }
            MissingVariableBehavior::Preserve => {
                // For preserve, we use lenient and handle it specially
                env.set_undefined_behavior(UndefinedBehavior::Lenient);
            }
        }

        Self { env, config }
    }

    /// Render a template with the given data.
    ///
    /// The format is auto-detected from the input content.
    pub fn render(&self, input: &[u8], data: &Value) -> Result<Vec<u8>, RenderError> {
        let format = detect_format(input)?;
        self.render_with_format(input, data, format)
    }

    /// Render a template with a specific format.
    pub fn render_with_format(
        &self,
        input: &[u8],
        data: &Value,
        format: Format,
    ) -> Result<Vec<u8>, RenderError> {
        match format {
            Format::Html | Format::Xml => self.render_text(input, data),
            Format::Docx => self.render_docx(input, data),
        }
    }

    /// Render a text-based template (HTML or XML).
    fn render_text(&self, input: &[u8], data: &Value) -> Result<Vec<u8>, RenderError> {
        let template_str = std::str::from_utf8(input)?;
        let rendered = self.env.render_str(template_str, data)?;
        Ok(rendered.into_bytes())
    }

    /// Render a DOCX template.
    fn render_docx(&self, input: &[u8], data: &Value) -> Result<Vec<u8>, RenderError> {
        // 1. Extract ZIP
        let mut archive = DocxArchive::from_reader(Cursor::new(input))?;

        // 2. Process each template file
        let template_names: Vec<String> = archive.template_files.keys().cloned().collect();

        for path in template_names {
            if let Some(content) = archive.template_files.get(&path).cloned() {
                // 2a. Normalize XML (merge fragmented expressions)
                let normalized = normalize_docx_xml(&content)?;

                // 2b. Expand table row loops
                let expanded = expand_table_row_loops(&normalized, data, &self.env)?;

                // 2c. Render with MiniJinja
                let rendered = self.env.render_str(&expanded, data)?;

                // Update the archive
                archive.template_files.insert(path, rendered);
            }
        }

        // 3. Repackage ZIP
        let mut output = Vec::new();
        archive.to_writer(Cursor::new(&mut output))?;

        Ok(output)
    }

    /// Get a reference to the internal MiniJinja environment.
    ///
    /// This allows advanced users to register additional filters or
    /// configure the environment further.
    pub fn environment(&self) -> &Environment<'static> {
        &self.env
    }

    /// Get a mutable reference to the internal MiniJinja environment.
    pub fn environment_mut(&mut self) -> &mut Environment<'static> {
        &mut self.env
    }
}

impl Default for TemplateEngine {
    fn default() -> Self {
        Self::new(EngineConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_render_html_simple() {
        let engine = TemplateEngine::default();
        let template = b"Hello {{ name }}!";
        let data = json!({"name": "World"});
        let result = engine.render(template, &data).unwrap();
        assert_eq!(result, b"Hello World!");
    }

    #[test]
    fn test_render_html_loop() {
        let engine = TemplateEngine::default();
        let template = b"{% for x in items %}{{ x }}{% endfor %}";
        let data = json!({"items": ["a", "b", "c"]});
        let result = engine.render(template, &data).unwrap();
        assert_eq!(result, b"abc");
    }

    #[test]
    fn test_render_html_conditional() {
        let engine = TemplateEngine::default();
        let template = b"{% if show %}visible{% endif %}";
        let data = json!({"show": true});
        let result = engine.render(template, &data).unwrap();
        assert_eq!(result, b"visible");

        let data = json!({"show": false});
        let result = engine.render(template, &data).unwrap();
        assert_eq!(result, b"");
    }

    #[test]
    fn test_render_html_nested_access() {
        let engine = TemplateEngine::default();
        let template = b"{{ user.name }} ({{ user.email }})";
        let data = json!({
            "user": {
                "name": "John",
                "email": "john@example.com"
            }
        });
        let result = engine.render(template, &data).unwrap();
        assert_eq!(result, b"John (john@example.com)");
    }

    #[test]
    fn test_render_html_filter() {
        let engine = TemplateEngine::default();
        let template = b"{{ name | upper }}";
        let data = json!({"name": "hello"});
        let result = engine.render(template, &data).unwrap();
        assert_eq!(result, b"HELLO");
    }

    #[test]
    fn test_render_html_loop_variables() {
        let engine = TemplateEngine::default();
        let template = b"{% for x in items %}{{ loop.index }}:{{ x }}{% if not loop.last %},{% endif %}{% endfor %}";
        let data = json!({"items": ["a", "b", "c"]});
        let result = engine.render(template, &data).unwrap();
        assert_eq!(result, b"1:a,2:b,3:c");
    }

    #[test]
    fn test_missing_variable_strict() {
        let config = EngineConfig::new()
            .with_missing_variable_behavior(MissingVariableBehavior::Strict);
        let engine = TemplateEngine::new(config);
        let template = b"Hello {{ name }}!";
        let data = json!({});
        let result = engine.render(template, &data);
        assert!(result.is_err());
    }

    #[test]
    fn test_missing_variable_empty() {
        let config = EngineConfig::new()
            .with_missing_variable_behavior(MissingVariableBehavior::Empty);
        let engine = TemplateEngine::new(config);
        let template = b"Hello {{ name }}!";
        let data = json!({});
        let result = engine.render(template, &data).unwrap();
        assert_eq!(result, b"Hello !");
    }
}
