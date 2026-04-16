//! # xml-template
//!
//! A Rust library for rendering XML templates with JSON data using [`MiniJinja`](minijinja).
//! Supports Jinja-style syntax with automatic removal of control-flow-only elements.
//!
//! ## Features
//!
//! - **Generic XML**: Works with any XML structure
//! - **Visible Control Flow**: Control tags (`{% for %}`, `{% if %}`) can be placed on dedicated elements
//! - **Automatic Cleanup**: Elements containing only control flow are removed after rendering
//! - **`MiniJinja` Integration**: User provides configured `MiniJinja` environment
//!
//! ## Example
//!
//! ```rust,no_run
//! use xml_template::XmlTemplateEngine;
//! use minijinja::Environment;
//! use serde_json::json;
//!
//! let env = Environment::new();
//! let engine = XmlTemplateEngine::new(&env);
//!
//! let template = r#"
//!     <items>
//!         <_>{% for item in items %}</_>
//!         <item>{{ item.name }}</item>
//!         <_>{% endfor %}</_>
//!     </items>
//! "#;
//!
//! let data = json!({
//!     "items": [
//!         {"name": "Apple"},
//!         {"name": "Banana"}
//!     ]
//! });
//!
//! let result = engine.render(template, &data).unwrap();
//! // Result contains <item>Apple</item> and <item>Banana</item>
//! // The <_> control elements are automatically removed
//! ```

mod engine;
mod error;
mod options;
mod postprocess;
mod preprocess;
mod tag_merging;
mod xml_tree;

pub use engine::XmlTemplateEngine;
pub use error::{ErrorLocation, TemplateError};
pub use options::{MissingVariableBehavior, Options};
pub use tag_merging::{
    EmptyElementHandling, FormattingStrategy, MalformedExpressionBehavior, TagMergingConfig,
};
