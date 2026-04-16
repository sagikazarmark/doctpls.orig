//! HTML file format handling.
//!
//! HTML templates are processed using MiniJinja directly since they don't
//! require XML-specific handling like control-only element removal.

use crate::error::Result;
use minijinja::Environment;
use serde::Serialize;

/// Process an HTML template with data.
///
/// # Arguments
///
/// * `html` - The HTML template content
/// * `data` - The JSON data to render into the template
///
/// # Returns
///
/// The rendered HTML as a string.
pub fn process_html<S: Serialize>(html: &str, data: &S) -> Result<String> {
    let mut env = Environment::new();
    env.set_auto_escape_callback(|_| minijinja::AutoEscape::Html);

    let value = minijinja::Value::from_serialize(data);
    let result = env.render_str(html, value)?;

    Ok(result)
}

/// Process an HTML template without auto-escaping.
pub fn process_html_raw<S: Serialize>(html: &str, data: &S) -> Result<String> {
    let mut env = Environment::new();
    env.set_auto_escape_callback(|_| minijinja::AutoEscape::None);

    let value = minijinja::Value::from_serialize(data);
    let result = env.render_str(html, value)?;

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_simple_variable() {
        let html = r#"<html><body><h1>{{ title }}</h1></body></html>"#;
        let data = json!({"title": "Hello World"});

        let result = process_html(html, &data).unwrap();
        assert!(result.contains("<h1>Hello World</h1>"));
    }

    #[test]
    fn test_nested_properties() {
        let html = r#"<p>{{ user.name }}</p>"#;
        let data = json!({"user": {"name": "Alice"}});

        let result = process_html(html, &data).unwrap();
        assert!(result.contains("<p>Alice</p>"));
    }

    #[test]
    fn test_loop() {
        let html = r#"<ul>{% for item in items %}<li>{{ item }}</li>{% endfor %}</ul>"#;
        let data = json!({"items": ["a", "b", "c"]});

        let result = process_html(html, &data).unwrap();
        assert!(result.contains("<li>a</li>"));
        assert!(result.contains("<li>b</li>"));
        assert!(result.contains("<li>c</li>"));
    }

    #[test]
    fn test_conditional() {
        let html = r#"{% if show %}<p>Visible</p>{% endif %}"#;

        let result_true = process_html(html, &json!({"show": true})).unwrap();
        assert!(result_true.contains("<p>Visible</p>"));

        let result_false = process_html(html, &json!({"show": false})).unwrap();
        assert!(!result_false.contains("<p>"));
    }

    #[test]
    fn test_html_escaping() {
        let html = r#"<p>{{ content }}</p>"#;
        let data = json!({"content": "<script>alert('xss')</script>"});

        let result = process_html(html, &data).unwrap();
        // Should escape HTML special characters
        assert!(result.contains("&lt;script&gt;"));
        assert!(!result.contains("<script>"));
    }

    #[test]
    fn test_raw_no_escaping() {
        let html = r#"<p>{{ content }}</p>"#;
        let data = json!({"content": "<strong>bold</strong>"});

        let result = process_html_raw(html, &data).unwrap();
        assert!(result.contains("<strong>bold</strong>"));
    }

    #[test]
    fn test_filter() {
        let html = r#"<p>{{ name | upper }}</p>"#;
        let data = json!({"name": "hello"});

        let result = process_html(html, &data).unwrap();
        assert!(result.contains("HELLO"));
    }

    #[test]
    fn test_loop_with_index() {
        let html = r#"{% for item in items %}<li>{{ loop.index }}: {{ item }}</li>{% endfor %}"#;
        let data = json!({"items": ["a", "b"]});

        let result = process_html(html, &data).unwrap();
        assert!(result.contains("1: a"));
        assert!(result.contains("2: b"));
    }

    #[test]
    fn test_if_elif_else() {
        let html = r#"{% if score >= 90 %}A{% elif score >= 80 %}B{% else %}C{% endif %}"#;

        assert!(process_html(html, &json!({"score": 95}))
            .unwrap()
            .contains("A"));
        assert!(process_html(html, &json!({"score": 85}))
            .unwrap()
            .contains("B"));
        assert!(process_html(html, &json!({"score": 70}))
            .unwrap()
            .contains("C"));
    }
}
