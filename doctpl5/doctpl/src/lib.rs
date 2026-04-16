//! # doctpl - Document Template Engine
//!
//! A Rust library and CLI for rendering document templates with JSON data.
//! Supports DOCX, XML, and HTML formats with Jinja-style template syntax.
//!
//! ## Features
//!
//! - **DOCX Support**: Full Microsoft Word document processing with automatic
//!   handling of fragmented template expressions (due to Word's internal XML structure)
//! - **XML/HTML Support**: Direct template processing for plain XML and HTML files
//! - **Jinja Syntax**: Familiar template syntax compatible with Jinja2/MiniJinja
//! - **Auto-escaping**: Automatic escaping of special characters for output format
//!
//! ## Usage
//!
//! ### Library Usage
//!
//! ```rust,no_run
//! use doctpl::DocTemplateEngine;
//! use serde_json::json;
//! use std::path::Path;
//!
//! let engine = DocTemplateEngine::new();
//!
//! // Render XML directly
//! let xml = r#"<root><name>{{ name }}</name></root>"#;
//! let data = json!({"name": "World"});
//! let result = engine.render_xml(xml, &data).unwrap();
//!
//! // Render from file (format detected from extension)
//! let result = engine.render_file(Path::new("template.docx"), &data).unwrap();
//! ```
//!
//! ### CLI Usage
//!
//! ```bash
//! # Render a template
//! doctpl render template.docx data.json -o output.docx
//!
//! # Render with inline JSON
//! doctpl render template.html '{"name": "World"}' -o output.html
//!
//! # Validate a DOCX file
//! doctpl validate template.docx
//! ```
//!
//! ## Template Syntax
//!
//! The engine uses Jinja-style template syntax:
//!
//! ```text
//! {{ variable }}           - Output a variable
//! {{ user.name }}          - Nested property access
//! {{ items[0] }}           - Array index access
//! {{ value | upper }}      - Filter application
//!
//! {% for item in items %}  - Loop start
//! {% endfor %}             - Loop end
//!
//! {% if condition %}       - Conditional start
//! {% elif other %}         - Else-if
//! {% else %}               - Else
//! {% endif %}              - Conditional end
//!
//! {# comment #}            - Comment (removed from output)
//! ```
//!
//! ## DOCX Template Authoring
//!
//! Templates are authored in Microsoft Word as normal documents. Simply type
//! template syntax like `{{ customer.name }}` or `{% for item in items %}`
//! directly in the document. The engine handles Word's internal XML fragmentation
//! automatically.
//!
//! For loops and conditionals in tables, place control tags on dedicated rows:
//!
//! ```text
//! | {% for item in items %}      |
//! | {{ item.name }} | {{ item.price }} |
//! | {% endfor %}                 |
//! ```
//!
//! The control rows are automatically removed after rendering.

mod engine;
mod error;
mod formats;

pub use engine::{DocTemplateEngine, Format};
pub use error::{DocTemplateError, Result};
pub use formats::{
    process_docx, process_html, process_html_raw, process_xml, process_xml_with_options,
    validate_docx,
};

// Re-export xmljinja types that users might need
pub use xmljinja::{ErrorLocation, Options, TagMergingConfig, TemplateError};
