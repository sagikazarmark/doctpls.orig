//! Main template engine that handles all supported formats.

use crate::error::{DocTemplateError, Result};
use crate::formats::{docx, html, xml};
use serde::Serialize;
use std::fs;
use std::path::Path;

/// Supported file formats for template processing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Microsoft Word DOCX format (ZIP archive with XML content).
    Docx,
    /// Plain XML format.
    Xml,
    /// HTML format.
    Html,
}

impl Format {
    /// Detect format from file extension.
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_lowercase().as_str() {
            "docx" => Some(Self::Docx),
            "xml" => Some(Self::Xml),
            "html" | "htm" => Some(Self::Html),
            _ => None,
        }
    }

    /// Detect format from file path.
    pub fn from_path(path: &Path) -> Option<Self> {
        path.extension()
            .and_then(|ext| ext.to_str())
            .and_then(Self::from_extension)
    }
}

/// Document template engine for processing templates in various formats.
pub struct DocTemplateEngine;

impl DocTemplateEngine {
    /// Create a new engine instance.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Render a template file with JSON data.
    ///
    /// The format is automatically detected from the file extension.
    ///
    /// # Arguments
    ///
    /// * `template_path` - Path to the template file
    /// * `data` - The JSON data to render into the template
    ///
    /// # Returns
    ///
    /// For DOCX files, returns the rendered document bytes.
    /// For XML/HTML files, returns the rendered content as UTF-8 bytes.
    pub fn render_file<S: Serialize>(&self, template_path: &Path, data: &S) -> Result<Vec<u8>> {
        let format = Format::from_path(template_path).ok_or_else(|| {
            DocTemplateError::UnsupportedFormat(
                template_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("unknown")
                    .to_string(),
            )
        })?;

        self.render_file_with_format(template_path, data, format)
    }

    /// Render a template file with explicit format specification.
    pub fn render_file_with_format<S: Serialize>(
        &self,
        template_path: &Path,
        data: &S,
        format: Format,
    ) -> Result<Vec<u8>> {
        match format {
            Format::Docx => {
                let template_data = fs::read(template_path)?;
                let result = docx::process_docx(&template_data, data)?;
                Ok(result)
            }
            Format::Xml => {
                let template = fs::read_to_string(template_path)?;
                let result = xml::process_xml(&template, data)?;
                Ok(result.into_bytes())
            }
            Format::Html => {
                let template = fs::read_to_string(template_path)?;
                let result = html::process_html(&template, data)?;
                Ok(result.into_bytes())
            }
        }
    }

    /// Render XML content directly.
    pub fn render_xml<S: Serialize>(&self, xml: &str, data: &S) -> Result<String> {
        xml::process_xml(xml, data)
    }

    /// Render HTML content directly.
    pub fn render_html<S: Serialize>(&self, html: &str, data: &S) -> Result<String> {
        html::process_html(html, data)
    }

    /// Render DOCX content directly from bytes.
    pub fn render_docx<S: Serialize>(&self, docx_bytes: &[u8], data: &S) -> Result<Vec<u8>> {
        docx::process_docx(docx_bytes, data)
    }
}

impl Default for DocTemplateEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_format_from_extension() {
        assert_eq!(Format::from_extension("docx"), Some(Format::Docx));
        assert_eq!(Format::from_extension("DOCX"), Some(Format::Docx));
        assert_eq!(Format::from_extension("xml"), Some(Format::Xml));
        assert_eq!(Format::from_extension("html"), Some(Format::Html));
        assert_eq!(Format::from_extension("htm"), Some(Format::Html));
        assert_eq!(Format::from_extension("txt"), None);
    }

    #[test]
    fn test_format_from_path() {
        assert_eq!(
            Format::from_path(Path::new("/path/to/file.docx")),
            Some(Format::Docx)
        );
        assert_eq!(
            Format::from_path(Path::new("template.xml")),
            Some(Format::Xml)
        );
        assert_eq!(
            Format::from_path(Path::new("page.HTML")),
            Some(Format::Html)
        );
        assert_eq!(Format::from_path(Path::new("file.pdf")), None);
    }

    #[test]
    fn test_render_xml_directly() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root><name>{{ name }}</name></root>"#;
        let data = json!({"name": "Test"});

        let result = engine.render_xml(xml, &data).unwrap();
        assert!(result.contains("<name>Test</name>"));
    }

    #[test]
    fn test_render_html_directly() {
        let engine = DocTemplateEngine::new();
        let html = r#"<h1>{{ title }}</h1>"#;
        let data = json!({"title": "Hello"});

        let result = engine.render_html(html, &data).unwrap();
        assert!(result.contains("<h1>Hello</h1>"));
    }

    #[test]
    fn test_render_xml_file() {
        let engine = DocTemplateEngine::new();

        let mut file = NamedTempFile::with_suffix(".xml").unwrap();
        file.write_all(b"<root><name>{{ name }}</name></root>")
            .unwrap();

        let data = json!({"name": "FileTest"});
        let result = engine.render_file(file.path(), &data).unwrap();

        let result_str = String::from_utf8(result).unwrap();
        assert!(result_str.contains("FileTest"));
    }

    #[test]
    fn test_render_html_file() {
        let engine = DocTemplateEngine::new();

        let mut file = NamedTempFile::with_suffix(".html").unwrap();
        file.write_all(b"<p>{{ message }}</p>").unwrap();

        let data = json!({"message": "Hello HTML"});
        let result = engine.render_file(file.path(), &data).unwrap();

        let result_str = String::from_utf8(result).unwrap();
        assert!(result_str.contains("Hello HTML"));
    }

    #[test]
    fn test_unsupported_format_error() {
        let engine = DocTemplateEngine::new();

        let mut file = NamedTempFile::with_suffix(".txt").unwrap();
        file.write_all(b"Hello").unwrap();

        let data = json!({});
        let result = engine.render_file(file.path(), &data);

        assert!(result.is_err());
        assert!(matches!(
            result.unwrap_err(),
            DocTemplateError::UnsupportedFormat(_)
        ));
    }
}
