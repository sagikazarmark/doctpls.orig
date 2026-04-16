//! Format handlers for different template types.

pub mod html;
pub mod xml;
pub mod docx;

pub use html::HtmlProcessor;
pub use xml::XmlProcessor;
pub use docx::DocxProcessor;

/// Detected or specified template format
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateFormat {
    Html,
    Xml,
    Docx,
}

impl TemplateFormat {
    /// Detect format from file extension
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_lowercase().as_str() {
            "html" | "htm" => Some(TemplateFormat::Html),
            "xml" => Some(TemplateFormat::Xml),
            "docx" => Some(TemplateFormat::Docx),
            _ => None,
        }
    }

    /// Detect format from content (magic bytes / content inspection)
    pub fn from_content(content: &[u8]) -> Option<Self> {
        // Check for ZIP magic bytes (DOCX is a ZIP file)
        if content.len() >= 4 && content[0..4] == [0x50, 0x4B, 0x03, 0x04] {
            return Some(TemplateFormat::Docx);
        }

        // Try to detect XML/HTML from content
        if let Ok(text) = std::str::from_utf8(content) {
            let trimmed = text.trim_start();
            if trimmed.starts_with("<?xml") || trimmed.starts_with("<xml") {
                return Some(TemplateFormat::Xml);
            }
            if trimmed.starts_with("<!DOCTYPE html") || trimmed.starts_with("<html") {
                return Some(TemplateFormat::Html);
            }
            // Default to HTML for text content with HTML-like tags
            if trimmed.contains('<') && trimmed.contains('>') {
                return Some(TemplateFormat::Html);
            }
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_extension() {
        assert_eq!(TemplateFormat::from_extension("html"), Some(TemplateFormat::Html));
        assert_eq!(TemplateFormat::from_extension("HTML"), Some(TemplateFormat::Html));
        assert_eq!(TemplateFormat::from_extension("htm"), Some(TemplateFormat::Html));
        assert_eq!(TemplateFormat::from_extension("xml"), Some(TemplateFormat::Xml));
        assert_eq!(TemplateFormat::from_extension("docx"), Some(TemplateFormat::Docx));
        assert_eq!(TemplateFormat::from_extension("txt"), None);
    }

    #[test]
    fn test_from_content_docx() {
        let zip_header = [0x50, 0x4B, 0x03, 0x04, 0x00, 0x00];
        assert_eq!(TemplateFormat::from_content(&zip_header), Some(TemplateFormat::Docx));
    }

    #[test]
    fn test_from_content_xml() {
        let xml = b"<?xml version=\"1.0\"?><root/>";
        assert_eq!(TemplateFormat::from_content(xml), Some(TemplateFormat::Xml));
    }

    #[test]
    fn test_from_content_html() {
        let html = b"<!DOCTYPE html><html><body></body></html>";
        assert_eq!(TemplateFormat::from_content(html), Some(TemplateFormat::Html));
    }
}
