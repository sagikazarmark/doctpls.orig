//! XML file format handling.
//!
//! XML files are processed directly using the xmljinja library.

use crate::error::Result;
use minijinja::Environment;
use serde::Serialize;
use xmljinja::{Options, TemplateEngine};

/// Process an XML template with data.
///
/// # Arguments
///
/// * `xml` - The XML template content
/// * `data` - The JSON data to render into the template
///
/// # Returns
///
/// The rendered XML as a string.
pub fn process_xml<S: Serialize>(xml: &str, data: &S) -> Result<String> {
    let mut env = Environment::new();
    env.set_auto_escape_callback(|_| minijinja::AutoEscape::Html);

    let engine = TemplateEngine::with_owned_environment(env, Options::default());

    let result = engine.render(xml, data)?;
    Ok(result)
}

/// Process an XML template with custom options.
pub fn process_xml_with_options<S: Serialize>(
    xml: &str,
    data: &S,
    options: Options,
) -> Result<String> {
    let mut env = Environment::new();
    env.set_auto_escape_callback(|_| minijinja::AutoEscape::Html);

    let engine = TemplateEngine::with_owned_environment(env, options);

    let result = engine.render(xml, data)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_simple_variable() {
        let xml = r#"<root><name>{{ name }}</name></root>"#;
        let data = json!({"name": "Test"});

        let result = process_xml(xml, &data).unwrap();
        assert!(result.contains("<name>Test</name>"));
    }

    #[test]
    fn test_nested_properties() {
        let xml = r#"<root><city>{{ address.city }}</city></root>"#;
        let data = json!({"address": {"city": "New York"}});

        let result = process_xml(xml, &data).unwrap();
        assert!(result.contains("<city>New York</city>"));
    }

    #[test]
    fn test_loop() {
        let xml = r#"<root><_>{% for item in items %}</_><item>{{ item }}</item><_>{% endfor %}</_></root>"#;
        let data = json!({"items": ["a", "b", "c"]});

        let result = process_xml(xml, &data).unwrap();
        assert!(result.contains("<item>a</item>"));
        assert!(result.contains("<item>b</item>"));
        assert!(result.contains("<item>c</item>"));
        assert!(!result.contains("<_>"));
    }

    #[test]
    fn test_conditional() {
        let xml = r#"<root><_>{% if show %}</_><shown>yes</shown><_>{% endif %}</_></root>"#;

        let result_true = process_xml(xml, &json!({"show": true})).unwrap();
        assert!(result_true.contains("<shown>yes</shown>"));

        let result_false = process_xml(xml, &json!({"show": false})).unwrap();
        assert!(!result_false.contains("<shown>"));
    }

    #[test]
    fn test_xml_escaping() {
        let xml = r#"<root><value>{{ text }}</value></root>"#;
        let data = json!({"text": "< & > \" '"});

        let result = process_xml(xml, &data).unwrap();
        // Should contain escaped entities
        assert!(result.contains("&lt;"));
        assert!(result.contains("&amp;"));
        assert!(result.contains("&gt;"));
    }

    #[test]
    fn test_filter() {
        let xml = r#"<root><name>{{ name | upper }}</name></root>"#;
        let data = json!({"name": "hello"});

        let result = process_xml(xml, &data).unwrap();
        assert!(result.contains("HELLO"));
    }
}
