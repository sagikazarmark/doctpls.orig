//! # Template Engine
//!
//! A Rust library for rendering document templates with JSON data.
//! Supports HTML, XML, and DOCX formats with Jinja-style template syntax.
//!
//! ## Features
//!
//! - **WYSIWYG Template Authoring**: Templates are created in Microsoft Word (or similar editors),
//!   not by editing XML. Users type `{{ name }}` and `{% for item in items %}` directly as
//!   document text.
//! - **Multiple Formats**: HTML, XML, and DOCX support
//! - **Jinja-Compatible Syntax**: Familiar template syntax for Jinja2 users
//! - **Rich Filter System**: String, number, date, and array filters
//! - **DOCX XML Handling**: Automatic normalization of fragmented template expressions
//!
//! ## Quick Start
//!
//! ```rust
//! use template_engine::{Engine, EngineConfig, MissingVariableBehavior};
//! use serde_json::json;
//!
//! fn main() -> template_engine::Result<()> {
//!     // Simple usage
//!     let engine = Engine::new();
//!
//!     let template = r#"
//!         <html>
//!         <body>
//!             <h1>Hello, {{ name | capitalize }}!</h1>
//!             {% for item in items %}
//!             <p>{{ item }}</p>
//!             {% endfor %}
//!         </body>
//!         </html>
//!     "#;
//!
//!     let data = json!({
//!         "name": "world",
//!         "items": ["one", "two", "three"]
//!     });
//!
//!     let result = engine.render_str(template, &data)?;
//!     println!("{}", result);
//!
//!     Ok(())
//! }
//! ```
//!
//! ## Template Syntax
//!
//! ### Variables
//!
//! ```text
//! {{ name }}                    Simple variable
//! {{ user.profile.name }}       Nested access
//! {{ items[0] }}                Array index
//! {{ items[-1] }}               Negative index (last item)
//! ```
//!
//! ### Filters
//!
//! ```text
//! {{ name | lower }}            Single filter
//! {{ name | trim | capitalize }} Filter chain
//! {{ price | round(2) }}        Filter with arguments
//! ```
//!
//! ### Control Structures
//!
//! ```text
//! {% for item in items %}
//!   {{ item }}
//! {% endfor %}
//!
//! {% if condition %}
//!   Yes
//! {% elif other %}
//!   Maybe
//! {% else %}
//!   No
//! {% endif %}
//! ```
//!
//! ### Comments
//!
//! ```text
//! {# This is a comment #}
//! ```

pub mod ast;
pub mod engine;
pub mod error;
pub mod filters;
pub mod formats;
pub mod lexer;
pub mod parser;
pub mod renderer;
pub mod value;

// Re-export main types
pub use engine::{Engine, EngineConfig, Template};
pub use error::{Result, TemplateError};
pub use formats::TemplateFormat;
pub use renderer::MissingVariableBehavior;
pub use value::{Number, Value};

#[cfg(test)]
mod integration_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_full_html_template() {
        let engine = Engine::new();

        let template = r#"<!DOCTYPE html>
<html>
<head><title>{{ title }}</title></head>
<body>
<h1>{{ heading }}</h1>
<ul>
{% for item in items %}
<li>{{ item.name }}: {{ item.price | format_number(2) }}</li>
{% endfor %}
</ul>
<p>Total: {{ total | format_number(2) }}</p>
</body>
</html>"#;

        let data = json!({
            "title": "Price List",
            "heading": "Our Products",
            "items": [
                {"name": "Widget", "price": 9.99},
                {"name": "Gadget", "price": 24.99}
            ],
            "total": 34.98
        });

        let result = engine.render_str(template, &data).unwrap();

        assert!(result.contains("<title>Price List</title>"));
        assert!(result.contains("Widget: 9.99"));
        assert!(result.contains("Gadget: 24.99"));
        assert!(result.contains("Total: 34.98"));
    }

    #[test]
    fn test_complex_conditionals() {
        let engine = Engine::with_config(
            EngineConfig::new().auto_escape(false),
        );

        let template = r#"{% if user.role == "admin" %}
Admin: {{ user.name }}
{% elif user.role == "moderator" %}
Mod: {{ user.name }}
{% else %}
User: {{ user.name }}
{% endif %}"#;

        let admin_data = json!({"user": {"name": "Alice", "role": "admin"}});
        let mod_data = json!({"user": {"name": "Bob", "role": "moderator"}});
        let user_data = json!({"user": {"name": "Carol", "role": "user"}});

        assert!(engine.render_str(template, &admin_data).unwrap().contains("Admin: Alice"));
        assert!(engine.render_str(template, &mod_data).unwrap().contains("Mod: Bob"));
        assert!(engine.render_str(template, &user_data).unwrap().contains("User: Carol"));
    }

    #[test]
    fn test_nested_loops() {
        let engine = Engine::with_config(
            EngineConfig::new().auto_escape(false),
        );

        let template = r#"{% for category in categories %}
== {{ category.name }} ==
{% for product in category.products %}
- {{ product }}
{% endfor %}
{% endfor %}"#;

        let data = json!({
            "categories": [
                {"name": "Fruits", "products": ["Apple", "Banana"]},
                {"name": "Vegetables", "products": ["Carrot"]}
            ]
        });

        let result = engine.render_str(template, &data).unwrap();

        assert!(result.contains("== Fruits =="));
        assert!(result.contains("- Apple"));
        assert!(result.contains("- Banana"));
        assert!(result.contains("== Vegetables =="));
        assert!(result.contains("- Carrot"));
    }

    #[test]
    fn test_filter_chaining() {
        let engine = Engine::with_config(
            EngineConfig::new().auto_escape(false),
        );

        let template = "{{ name | trim | lower | capitalize }}";
        let data = json!({"name": "  HELLO WORLD  "});
        let result = engine.render_str(template, &data).unwrap();

        assert_eq!(result, "Hello world");
    }

    #[test]
    fn test_arithmetic() {
        let engine = Engine::with_config(
            EngineConfig::new().auto_escape(false),
        );

        let template = "{{ (price * quantity) + tax }}";
        let data = json!({"price": 10, "quantity": 3, "tax": 2.5});
        let result = engine.render_str(template, &data).unwrap();

        assert_eq!(result, "32.5");
    }

    #[test]
    fn test_loop_variables() {
        let engine = Engine::with_config(
            EngineConfig::new().auto_escape(false),
        );

        let template = "{% for item in items %}{{ loop.index }}.{{ item }}{% if not loop.last %},{% endif %}{% endfor %}";
        let data = json!({"items": ["a", "b", "c"]});
        let result = engine.render_str(template, &data).unwrap();

        assert_eq!(result, "1.a,2.b,3.c");
    }
}
