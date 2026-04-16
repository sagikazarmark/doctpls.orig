//! # Template Engine
//!
//! A Rust library for rendering document templates with JSON data.
//! Supports HTML, XML, and DOCX formats with Jinja-style template syntax.
//!
//! ## Features
//!
//! - **Jinja2-compatible syntax** via MiniJinja
//! - **DOCX support** with automatic XML normalization
//! - **Table row loops** for dynamic table generation in DOCX
//! - **Custom filters** for date, number, and currency formatting
//!
//! ## Quick Start
//!
//! ```rust,ignore
//! use template_engine::{TemplateEngine, EngineConfig};
//! use serde_json::json;
//!
//! let engine = TemplateEngine::new(EngineConfig::default());
//!
//! // Render an HTML template
//! let template = b"Hello {{ name }}!";
//! let data = json!({"name": "World"});
//! let result = engine.render(template, &data).unwrap();
//! assert_eq!(result, b"Hello World!");
//! ```
//!
//! ## DOCX Templates
//!
//! DOCX templates are created in Microsoft Word or similar editors.
//! Simply type template syntax directly in the document:
//!
//! - `{{ customer.name }}` for variables
//! - `{% for item in items %}...{% endfor %}` for loops
//! - `{% if condition %}...{% endif %}` for conditionals
//!
//! The engine handles all XML complexity invisibly, including:
//! - Merging fragmented template expressions
//! - Duplicating table rows for loops
//!
//! ## Template Syntax
//!
//! | Delimiter | Purpose | Example |
//! |-----------|---------|---------|
//! | `{{ ... }}` | Expression/variable output | `{{ user.name }}` |
//! | `{% ... %}` | Control statements | `{% for item in items %}` |
//! | `{# ... #}` | Comments | `{# TODO: fix this #}` |
//!
//! ## Built-in Filters
//!
//! MiniJinja provides many built-in filters including:
//! - String: `lower`, `upper`, `title`, `trim`, `replace`
//! - Number: `abs`, `round`, `int`, `float`
//! - Collection: `length`, `first`, `last`, `sort`, `reverse`
//!
//! This library adds custom filters:
//! - `format_date(format)` - Format a date string
//! - `format_datetime(format)` - Format a datetime string
//! - `format_number(decimals)` - Format with thousands separators
//! - `format_currency(symbol)` - Format as currency
//! - `pad_start(length, char)` - Pad string at start
//! - `pad_end(length, char)` - Pad string at end

pub mod config;
pub mod docx;
pub mod engine;
pub mod error;
pub mod filters;
pub mod format;

// Re-export main types for convenience
pub use config::{EngineConfig, MissingVariableBehavior};
pub use engine::TemplateEngine;
pub use error::{DocxError, FormatError, NormalizeError, RenderError};
pub use format::Format;

use serde_json::Value;
use std::path::Path;

/// Render a template with data (convenience function).
///
/// Uses default configuration. For more control, use `TemplateEngine` directly.
///
/// # Example
///
/// ```rust,ignore
/// use template_engine::render;
/// use serde_json::json;
///
/// let template = b"Hello {{ name }}!";
/// let data = json!({"name": "World"});
/// let result = render(template, &data).unwrap();
/// assert_eq!(result, b"Hello World!");
/// ```
pub fn render(template: &[u8], data: &Value) -> Result<Vec<u8>, RenderError> {
    let engine = TemplateEngine::new(EngineConfig::default());
    engine.render(template, data)
}

/// Render a template file to an output file.
///
/// # Example
///
/// ```rust,ignore
/// use template_engine::render_file;
/// use serde_json::json;
/// use std::path::Path;
///
/// let data = json!({"name": "World"});
/// render_file(
///     Path::new("template.html"),
///     &data,
///     Path::new("output.html"),
/// ).unwrap();
/// ```
pub fn render_file(
    template_path: &Path,
    data: &Value,
    output_path: &Path,
) -> Result<(), RenderError> {
    let template = std::fs::read(template_path)?;
    let engine = TemplateEngine::new(EngineConfig::default());
    let output = engine.render(&template, data)?;
    std::fs::write(output_path, output)?;
    Ok(())
}

/// Render a template file and return the result.
///
/// # Example
///
/// ```rust,ignore
/// use template_engine::render_file_to_vec;
/// use serde_json::json;
/// use std::path::Path;
///
/// let data = json!({"name": "World"});
/// let result = render_file_to_vec(
///     Path::new("template.html"),
///     &data,
/// ).unwrap();
/// ```
pub fn render_file_to_vec(template_path: &Path, data: &Value) -> Result<Vec<u8>, RenderError> {
    let template = std::fs::read(template_path)?;
    let engine = TemplateEngine::new(EngineConfig::default());
    engine.render(&template, data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_render_convenience_function() {
        let template = b"Hello {{ name }}!";
        let data = json!({"name": "World"});
        let result = render(template, &data).unwrap();
        assert_eq!(result, b"Hello World!");
    }

    #[test]
    fn test_format_detection() {
        use crate::format::detect_format;

        // DOCX (ZIP magic bytes)
        assert_eq!(detect_format(b"PK\x03\x04...").unwrap(), Format::Docx);

        // HTML
        assert_eq!(
            detect_format(b"<!DOCTYPE html><html></html>").unwrap(),
            Format::Html
        );

        // XML
        assert_eq!(
            detect_format(b"<?xml version=\"1.0\"?><root/>").unwrap(),
            Format::Xml
        );
    }
}
