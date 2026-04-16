//! Integration tests for the template engine.

use serde_json::json;
use template_engine::{
    config::MissingVariableBehavior, format::detect_format, render, EngineConfig, Format,
    TemplateEngine,
};

mod html_tests {
    use super::*;

    #[test]
    fn test_simple_variable() {
        let template = b"Hello {{ name }}!";
        let data = json!({"name": "World"});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "Hello World!");
    }

    #[test]
    fn test_nested_variable() {
        let template = b"{{ user.profile.name }}";
        let data = json!({
            "user": {
                "profile": {
                    "name": "Alice"
                }
            }
        });
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "Alice");
    }

    #[test]
    fn test_array_index() {
        let template = b"{{ items[0] }} and {{ items[2] }}";
        let data = json!({"items": ["first", "second", "third"]});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "first and third");
    }

    #[test]
    fn test_for_loop() {
        let template = b"{% for item in items %}[{{ item }}]{% endfor %}";
        let data = json!({"items": ["a", "b", "c"]});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "[a][b][c]");
    }

    #[test]
    fn test_for_loop_with_objects() {
        let template = b"{% for p in people %}{{ p.name }}: {{ p.age }}; {% endfor %}";
        let data = json!({
            "people": [
                {"name": "Alice", "age": 30},
                {"name": "Bob", "age": 25}
            ]
        });
        let result = render(template, &data).unwrap();
        assert_eq!(
            String::from_utf8(result).unwrap(),
            "Alice: 30; Bob: 25; "
        );
    }

    #[test]
    fn test_loop_variables() {
        let template =
            b"{% for x in items %}{{ loop.index }}/{{ loop.length }}:{{ x }}{% if not loop.last %},{% endif %}{% endfor %}";
        let data = json!({"items": ["a", "b", "c"]});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "1/3:a,2/3:b,3/3:c");
    }

    #[test]
    fn test_if_conditional() {
        let template = b"{% if active %}ON{% else %}OFF{% endif %}";

        let data = json!({"active": true});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "ON");

        let data = json!({"active": false});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "OFF");
    }

    #[test]
    fn test_elif() {
        let template =
            b"{% if level == 1 %}low{% elif level == 2 %}medium{% else %}high{% endif %}";

        let data = json!({"level": 1});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "low");

        let data = json!({"level": 2});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "medium");

        let data = json!({"level": 3});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "high");
    }

    #[test]
    fn test_ternary_expression() {
        let template = b"{{ 'yes' if active else 'no' }}";
        let data = json!({"active": true});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "yes");
    }

    #[test]
    fn test_arithmetic() {
        let template = b"{{ a + b * c }}";
        let data = json!({"a": 1, "b": 2, "c": 3});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "7");
    }

    #[test]
    fn test_filter_upper() {
        let template = b"{{ name | upper }}";
        let data = json!({"name": "hello"});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "HELLO");
    }

    #[test]
    fn test_filter_lower() {
        let template = b"{{ name | lower }}";
        let data = json!({"name": "HELLO"});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "hello");
    }

    #[test]
    fn test_filter_length() {
        let template = b"{{ items | length }}";
        let data = json!({"items": [1, 2, 3, 4, 5]});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "5");
    }

    #[test]
    fn test_filter_default() {
        let template = b"{{ missing | default('fallback') }}";
        let config = EngineConfig::new().with_missing_variable_behavior(MissingVariableBehavior::Empty);
        let engine = TemplateEngine::new(config);
        let data = json!({});
        let result = engine.render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "fallback");
    }

    #[test]
    fn test_filter_round() {
        let template = b"{{ value | round(2) }}";
        let data = json!({"value": 3.14159});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "3.14");
    }

    #[test]
    fn test_comment() {
        let template = b"before{# this is a comment #}after";
        let data = json!({});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "beforeafter");
    }
}

mod custom_filter_tests {
    use super::*;

    #[test]
    fn test_format_date() {
        let template = b"{{ date | format_date('%B %d, %Y') }}";
        let data = json!({"date": "2024-01-15"});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "January 15, 2024");
    }

    #[test]
    fn test_format_number() {
        let template = b"{{ value | format_number(2) }}";
        let data = json!({"value": 1234567.89});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "1,234,567.89");
    }

    #[test]
    fn test_format_currency() {
        let template = b"{{ amount | format_currency('$') }}";
        let data = json!({"amount": 1234.56});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "$1,234.56");
    }

    #[test]
    fn test_pad_start() {
        let template = b"{{ num | pad_start(5, '0') }}";
        let data = json!({"num": "42"});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "00042");
    }

    #[test]
    fn test_pad_end() {
        let template = b"{{ text | pad_end(10, '.') }}";
        let data = json!({"text": "Hello"});
        let result = render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "Hello.....");
    }
}

mod format_detection_tests {
    use super::*;

    #[test]
    fn test_detect_html() {
        let html = b"<!DOCTYPE html><html><body>Hello</body></html>";
        assert_eq!(detect_format(html).unwrap(), Format::Html);
    }

    #[test]
    fn test_detect_xml() {
        let xml = b"<?xml version=\"1.0\"?><root><child/></root>";
        assert_eq!(detect_format(xml).unwrap(), Format::Xml);
    }

    #[test]
    fn test_detect_docx() {
        let docx = b"PK\x03\x04...some content";
        assert_eq!(detect_format(docx).unwrap(), Format::Docx);
    }

    #[test]
    fn test_detect_plain_as_html() {
        let plain = b"Hello {{ name }}!";
        assert_eq!(detect_format(plain).unwrap(), Format::Html);
    }
}

mod error_handling_tests {
    use super::*;

    #[test]
    fn test_strict_mode_missing_variable() {
        let config =
            EngineConfig::new().with_missing_variable_behavior(MissingVariableBehavior::Strict);
        let engine = TemplateEngine::new(config);
        let template = b"Hello {{ name }}!";
        let data = json!({});
        let result = engine.render(template, &data);
        assert!(result.is_err());
    }

    #[test]
    fn test_empty_mode_missing_variable() {
        let config =
            EngineConfig::new().with_missing_variable_behavior(MissingVariableBehavior::Empty);
        let engine = TemplateEngine::new(config);
        let template = b"Hello {{ name }}!";
        let data = json!({});
        let result = engine.render(template, &data).unwrap();
        assert_eq!(String::from_utf8(result).unwrap(), "Hello !");
    }

    #[test]
    fn test_syntax_error() {
        let template = b"{{ unclosed";
        let data = json!({});
        let result = render(template, &data);
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_filter() {
        let template = b"{{ name | nonexistent_filter }}";
        let data = json!({"name": "test"});
        let result = render(template, &data);
        assert!(result.is_err());
    }
}

mod xml_template_tests {
    use super::*;

    #[test]
    fn test_xml_template() {
        let template = br#"<?xml version="1.0"?>
<root>
    <greeting>Hello {{ name }}!</greeting>
    <items>
        {% for item in items %}
        <item>{{ item }}</item>
        {% endfor %}
    </items>
</root>"#;

        let data = json!({
            "name": "World",
            "items": ["one", "two", "three"]
        });

        let result = render(template, &data).unwrap();
        let result_str = String::from_utf8(result).unwrap();

        assert!(result_str.contains("<greeting>Hello World!</greeting>"));
        assert!(result_str.contains("<item>one</item>"));
        assert!(result_str.contains("<item>two</item>"));
        assert!(result_str.contains("<item>three</item>"));
    }
}
