//! The main template engine that orchestrates the rendering pipeline.

use minijinja::Environment;
use serde_json::Value as JsonValue;
use std::path::Path;

use crate::config::Config;
use crate::docx::{postprocess, preprocess, DocxArchive};
use crate::error::{Result, TemplateError};
use crate::filters::register_filters;

/// The main template engine for rendering DOCX templates.
pub struct TemplateEngine {
    config: Config,
}

impl TemplateEngine {
    /// Creates a new template engine with the given configuration.
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    /// Creates a new template engine with default configuration.
    pub fn with_defaults() -> Self {
        Self::new(Config::default())
    }

    /// Renders a DOCX template with the given JSON data.
    pub fn render(&self, template: &[u8], data: &JsonValue) -> Result<Vec<u8>> {
        // 1. Extract the DOCX archive
        let mut archive = DocxArchive::from_bytes(template)?;

        // 2. Set up MiniJinja environment
        let mut env = Environment::new();
        register_filters(&mut env);

        // Configure undefined behavior
        if self.config.strict_mode {
            env.set_undefined_behavior(minijinja::UndefinedBehavior::Strict);
        } else {
            env.set_undefined_behavior(minijinja::UndefinedBehavior::Lenient);
        }

        // 3. Process each template file
        for path in crate::docx::archive::TEMPLATE_FILES {
            if let Some(content) = archive.get_file_str(path)? {
                let rendered = self.render_xml(content, data, &env)?;
                archive.set_file_str(path, &rendered);
            }
        }

        // 4. Repackage and return
        archive.to_bytes()
    }

    /// Renders a DOCX template file to an output file.
    pub fn render_file(
        &self,
        template_path: &Path,
        data: &JsonValue,
        output_path: &Path,
    ) -> Result<()> {
        let template = std::fs::read(template_path)?;
        let rendered = self.render(&template, data)?;
        std::fs::write(output_path, rendered)?;
        Ok(())
    }

    /// Renders a DOCX template file with JSON data from a file.
    pub fn render_from_files(
        &self,
        template_path: &Path,
        data_path: &Path,
        output_path: &Path,
    ) -> Result<()> {
        let data_str = std::fs::read_to_string(data_path)?;
        let data: JsonValue = serde_json::from_str(&data_str)?;
        self.render_file(template_path, &data, output_path)
    }

    /// Renders XML content through the full pipeline.
    fn render_xml(&self, xml: &str, data: &JsonValue, env: &Environment) -> Result<String> {
        // Step 1: Pre-process (normalize + mark control elements)
        let preprocessed = preprocess(xml)?;

        // Step 2: Render with MiniJinja
        let rendered = self.render_with_minijinja(&preprocessed, data, env)?;

        // Step 3: Post-process (remove marked elements + cleanup)
        let postprocessed = postprocess(&rendered, self.config.cleanup_empty_structures)?;

        Ok(postprocessed)
    }

    /// Renders content using MiniJinja.
    fn render_with_minijinja(
        &self,
        template_str: &str,
        data: &JsonValue,
        env: &Environment,
    ) -> Result<String> {
        let template =
            env.template_from_str(template_str)
                .map_err(|e| TemplateError::SyntaxError {
                    message: e.to_string(),
                    context: String::new(),
                })?;

        let rendered = template.render(data).map_err(|e| {
            if e.kind() == minijinja::ErrorKind::UndefinedError {
                TemplateError::MissingVariable {
                    name: e.to_string(),
                }
            } else {
                TemplateError::Render(e)
            }
        })?;

        Ok(rendered)
    }

    /// Validates a template without rendering.
    pub fn validate(&self, template: &[u8]) -> Result<ValidationResult> {
        let archive = DocxArchive::from_bytes(template)?;
        let mut result = ValidationResult::default();

        for path in crate::docx::archive::TEMPLATE_FILES {
            if let Some(content) = archive.get_file_str(path)? {
                // Try to preprocess
                match preprocess(content) {
                    Ok(preprocessed) => {
                        // Try to parse with MiniJinja
                        let env = Environment::new();
                        match env.template_from_str(&preprocessed) {
                            Ok(_) => {
                                // Extract expression info
                                let expressions = crate::docx::find_expressions(content)?;
                                result.expression_count += expressions.len();
                                result.files_processed.push(path.to_string());
                            }
                            Err(e) => {
                                result.errors.push(format!("{}: {}", path, e));
                            }
                        }
                    }
                    Err(e) => {
                        result.errors.push(format!("{}: {}", path, e));
                    }
                }
            }
        }

        result.valid = result.errors.is_empty();
        Ok(result)
    }

    /// Returns the configuration.
    pub fn config(&self) -> &Config {
        &self.config
    }
}

impl Default for TemplateEngine {
    fn default() -> Self {
        Self::with_defaults()
    }
}

/// Result of template validation.
#[derive(Debug, Default)]
pub struct ValidationResult {
    /// Whether the template is valid.
    pub valid: bool,
    /// Number of template expressions found.
    pub expression_count: usize,
    /// Files that were processed.
    pub files_processed: Vec<String>,
    /// Errors found during validation.
    pub errors: Vec<String>,
}

impl ValidationResult {
    /// Returns true if the template is valid.
    pub fn is_valid(&self) -> bool {
        self.valid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_engine_creation() {
        let engine = TemplateEngine::with_defaults();
        assert!(!engine.config().strict_mode);
    }

    #[test]
    fn test_engine_strict_mode() {
        let config = Config::strict();
        let engine = TemplateEngine::new(config);
        assert!(engine.config().strict_mode);
    }

    #[test]
    fn test_render_xml_simple() {
        let engine = TemplateEngine::with_defaults();
        let env = Environment::new();
        let data = serde_json::json!({"name": "World"});

        let xml = r#"<root><text>Hello {{ name }}!</text></root>"#;
        let result = engine.render_with_minijinja(xml, &data, &env).unwrap();

        assert!(result.contains("Hello World!"));
    }
}
