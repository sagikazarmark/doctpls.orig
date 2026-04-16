//! Document Template Engine
//!
//! A Rust library for rendering document templates with JSON data.
//! Supports HTML, XML, and DOCX formats with Jinja-style template syntax.

pub mod ast;
pub mod engine;
pub mod error;
pub mod filters;
pub mod formats;
pub mod lexer;
pub mod parser;
pub mod renderer;
pub mod value;

pub use engine::{Engine, EngineConfig, MissingVariableBehavior, TemplateFormat};
pub use error::TemplateError;
pub use value::Value;

/// Result type for template operations
pub type Result<T> = std::result::Result<T, TemplateError>;
