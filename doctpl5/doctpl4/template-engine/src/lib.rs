//! # Template Engine
//!
//! A Rust library for rendering DOCX document templates with JSON data.
//!
//! Templates are authored in Microsoft Word using Jinja-style syntax,
//! with all template expressions visible and editable in the Word interface.
//!
//! ## Quick Start
//!
//! ```no_run
//! use template_engine::{TemplateEngine, Config};
//! use serde_json::json;
//! use std::path::Path;
//!
//! // Create engine with default settings
//! let engine = TemplateEngine::with_defaults();
//!
//! // Prepare your data
//! let data = json!({
//!     "name": "John Doe",
//!     "items": [
//!         {"description": "Widget", "price": 9.99},
//!         {"description": "Gadget", "price": 24.99}
//!     ]
//! });
//!
//! // Render template from bytes
//! let template_bytes = std::fs::read("template.docx").unwrap();
//! let output_bytes = engine.render(&template_bytes, &data).unwrap();
//! std::fs::write("output.docx", output_bytes).unwrap();
//!
//! // Or render directly from files
//! engine.render_file(
//!     Path::new("template.docx"),
//!     &data,
//!     Path::new("output.docx")
//! ).unwrap();
//! ```
//!
//! ## Template Syntax
//!
//! ### Expressions
//!
//! Use `{{ ... }}` for output expressions:
//!
//! ```text
//! Hello {{ name }}!
//! Customer: {{ customer.name }}
//! Price: {{ price | format_currency("$", 2) }}
//! ```
//!
//! ### Control Flow
//!
//! Use `{% ... %}` for control flow. These should be on dedicated rows/paragraphs:
//!
//! ```text
//! {% for item in items %}
//! {{ item.name }} - {{ item.price }}
//! {% endfor %}
//!
//! {% if premium_member %}
//! Discount: 20%
//! {% endif %}
//! ```
//!
//! ## Built-in Filters
//!
//! - `format_date(format)` - Format dates: `{{ date | format_date("%B %d, %Y") }}`
//! - `format_number(decimals)` - Format numbers: `{{ amount | format_number(2) }}`
//! - `format_currency(symbol, decimals)` - Format currency: `{{ price | format_currency("$", 2) }}`
//! - `pluralize(singular, plural)` - Pluralize words: `{{ count | pluralize("item", "items") }}`
//! - `titlecase` - Title case: `{{ name | titlecase }}`
//! - `nl2br` - Convert newlines to breaks: `{{ notes | nl2br }}`
//! - `yesno(yes, no)` - Boolean display: `{{ active | yesno("Active", "Inactive") }}`

pub mod config;
pub mod docx;
pub mod engine;
pub mod error;
pub mod filters;

pub use config::Config;
pub use engine::{TemplateEngine, ValidationResult};
pub use error::{Result, TemplateError};

/// Renders a DOCX template with JSON data using default settings.
///
/// This is a convenience function for simple use cases.
///
/// # Example
///
/// ```no_run
/// use serde_json::json;
///
/// let template = std::fs::read("template.docx").unwrap();
/// let data = json!({"name": "World"});
/// let output = template_engine::render(&template, &data).unwrap();
/// std::fs::write("output.docx", output).unwrap();
/// ```
pub fn render(template: &[u8], data: &serde_json::Value) -> Result<Vec<u8>> {
    let engine = TemplateEngine::with_defaults();
    engine.render(template, data)
}

/// Renders a DOCX template file with JSON data to an output file.
///
/// This is a convenience function for simple use cases.
///
/// # Example
///
/// ```no_run
/// use std::path::Path;
/// use serde_json::json;
///
/// let data = json!({"name": "World"});
/// template_engine::render_file(
///     Path::new("template.docx"),
///     &data,
///     Path::new("output.docx")
/// ).unwrap();
/// ```
pub fn render_file(
    template_path: &std::path::Path,
    data: &serde_json::Value,
    output_path: &std::path::Path,
) -> Result<()> {
    let engine = TemplateEngine::with_defaults();
    engine.render_file(template_path, data, output_path)
}

/// Validates a DOCX template without rendering.
///
/// Returns validation results including any errors found.
///
/// # Example
///
/// ```no_run
/// let template = std::fs::read("template.docx").unwrap();
/// let result = template_engine::validate(&template).unwrap();
/// if result.is_valid() {
///     println!("Template is valid with {} expressions", result.expression_count);
/// } else {
///     for error in &result.errors {
///         eprintln!("Error: {}", error);
///     }
/// }
/// ```
pub fn validate(template: &[u8]) -> Result<ValidationResult> {
    let engine = TemplateEngine::with_defaults();
    engine.validate(template)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_library_exports() {
        // Verify that all public types are accessible
        let _config = Config::default();
        let _engine = TemplateEngine::with_defaults();
    }
}
