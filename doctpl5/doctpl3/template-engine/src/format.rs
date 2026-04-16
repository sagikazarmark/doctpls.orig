//! Format detection for template files.

use crate::error::FormatError;

/// Supported document formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// HTML document
    Html,
    /// XML document
    Xml,
    /// Microsoft Word DOCX document
    Docx,
}

impl Format {
    /// Returns the typical file extension for this format.
    pub fn extension(&self) -> &'static str {
        match self {
            Format::Html => "html",
            Format::Xml => "xml",
            Format::Docx => "docx",
        }
    }

    /// Returns whether this format requires special processing (ZIP handling).
    pub fn requires_preprocessing(&self) -> bool {
        matches!(self, Format::Docx)
    }
}

/// ZIP magic bytes for DOCX detection.
const ZIP_MAGIC: &[u8] = b"PK\x03\x04";

/// Detect the format of the input data.
///
/// Detection is based on:
/// 1. ZIP magic bytes (indicates DOCX)
/// 2. Content analysis for HTML vs XML
pub fn detect_format(input: &[u8]) -> Result<Format, FormatError> {
    // Check for ZIP magic bytes (DOCX)
    if input.len() >= 4 && &input[0..4] == ZIP_MAGIC {
        return Ok(Format::Docx);
    }

    // Try to parse as text
    let text = std::str::from_utf8(input)?;
    let trimmed = text.trim_start();

    // Check for HTML indicators
    if is_html(trimmed) {
        return Ok(Format::Html);
    }

    // Check for XML indicators
    if is_xml(trimmed) {
        return Ok(Format::Xml);
    }

    // Default to HTML for plain text with template syntax
    Ok(Format::Html)
}

/// Check if the content appears to be HTML.
fn is_html(content: &str) -> bool {
    let lower = content.to_lowercase();
    lower.starts_with("<!doctype html")
        || lower.starts_with("<html")
        || lower.contains("<html")
        || lower.contains("<head")
        || lower.contains("<body")
}

/// Check if the content appears to be XML.
fn is_xml(content: &str) -> bool {
    content.starts_with("<?xml") || content.starts_with('<')
}

/// Detect format from a file path based on extension.
pub fn detect_format_from_path(path: &std::path::Path) -> Option<Format> {
    path.extension().and_then(|ext| {
        let ext_lower = ext.to_string_lossy().to_lowercase();
        match ext_lower.as_str() {
            "html" | "htm" => Some(Format::Html),
            "xml" => Some(Format::Xml),
            "docx" => Some(Format::Docx),
            _ => None,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_docx() {
        let input = b"PK\x03\x04some content";
        assert_eq!(detect_format(input).unwrap(), Format::Docx);
    }

    #[test]
    fn test_detect_html_doctype() {
        let input = b"<!DOCTYPE html><html></html>";
        assert_eq!(detect_format(input).unwrap(), Format::Html);
    }

    #[test]
    fn test_detect_html_tag() {
        let input = b"<html><body>Hello</body></html>";
        assert_eq!(detect_format(input).unwrap(), Format::Html);
    }

    #[test]
    fn test_detect_xml() {
        let input = b"<?xml version=\"1.0\"?><root></root>";
        assert_eq!(detect_format(input).unwrap(), Format::Xml);
    }

    #[test]
    fn test_detect_xml_tag() {
        let input = b"<root><child/></root>";
        assert_eq!(detect_format(input).unwrap(), Format::Xml);
    }

    #[test]
    fn test_detect_plain_text_as_html() {
        let input = b"Hello {{ name }}!";
        assert_eq!(detect_format(input).unwrap(), Format::Html);
    }

    #[test]
    fn test_format_extension() {
        assert_eq!(Format::Html.extension(), "html");
        assert_eq!(Format::Xml.extension(), "xml");
        assert_eq!(Format::Docx.extension(), "docx");
    }

    #[test]
    fn test_requires_preprocessing() {
        assert!(!Format::Html.requires_preprocessing());
        assert!(!Format::Xml.requires_preprocessing());
        assert!(Format::Docx.requires_preprocessing());
    }

    #[test]
    fn test_detect_format_from_path() {
        use std::path::Path;

        assert_eq!(
            detect_format_from_path(Path::new("test.html")),
            Some(Format::Html)
        );
        assert_eq!(
            detect_format_from_path(Path::new("test.htm")),
            Some(Format::Html)
        );
        assert_eq!(
            detect_format_from_path(Path::new("test.xml")),
            Some(Format::Xml)
        );
        assert_eq!(
            detect_format_from_path(Path::new("test.docx")),
            Some(Format::Docx)
        );
        assert_eq!(detect_format_from_path(Path::new("test.txt")), None);
    }
}
