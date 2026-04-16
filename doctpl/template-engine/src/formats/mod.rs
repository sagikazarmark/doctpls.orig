//! Format-specific processors

mod docx;
mod html;
mod xml;

pub use docx::DocxProcessor;
pub use html::HtmlProcessor;
pub use xml::XmlProcessor;

use std::path::Path;

use crate::engine::TemplateFormat;

/// Detect format from file extension
pub fn detect_format(path: &Path) -> TemplateFormat {
    match path.extension().and_then(|e| e.to_str()) {
        Some("html") | Some("htm") => TemplateFormat::Html,
        Some("xml") => TemplateFormat::Xml,
        Some("docx") => TemplateFormat::Docx,
        _ => TemplateFormat::Html, // Default to HTML
    }
}
