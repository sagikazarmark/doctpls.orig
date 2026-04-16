//! Integration tests for the doctpl template engine.

use doctpl::{DocTemplateEngine, Format};
use serde_json::json;
use std::io::{Cursor, Read, Write};
use tempfile::NamedTempFile;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

/// Test helper to create a minimal DOCX file with custom document.xml content.
fn create_test_docx(document_content: &str) -> Vec<u8> {
    let mut buffer = Vec::new();
    {
        let cursor = Cursor::new(&mut buffer);
        let mut writer = ZipWriter::new(cursor);

        // [Content_Types].xml
        writer
            .start_file("[Content_Types].xml", SimpleFileOptions::default())
            .unwrap();
        writer
            .write_all(
                br#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
    <Default Extension="xml" ContentType="application/xml"/>
    <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
    <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#,
            )
            .unwrap();

        // _rels/.rels
        writer
            .start_file("_rels/.rels", SimpleFileOptions::default())
            .unwrap();
        writer
            .write_all(
                br#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
    <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#,
            )
            .unwrap();

        // word/document.xml
        writer
            .start_file("word/document.xml", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(document_content.as_bytes()).unwrap();

        writer.finish().unwrap();
    }
    buffer
}

/// Extract document.xml content from a DOCX.
fn extract_document_xml(docx_data: &[u8]) -> String {
    let cursor = Cursor::new(docx_data);
    let mut archive = ZipArchive::new(cursor).unwrap();
    let mut document = archive.by_name("word/document.xml").unwrap();
    let mut content = String::new();
    document.read_to_string(&mut content).unwrap();
    content
}

// ============================================================================
// XML Integration Tests
// ============================================================================

mod xml_tests {
    use super::*;

    #[test]
    fn simple_variable_substitution() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root><greeting>Hello {{ name }}!</greeting></root>"#;
        let data = json!({"name": "World"});

        let result = engine.render_xml(xml, &data).unwrap();
        assert!(result.contains("Hello World!"));
    }

    #[test]
    fn nested_property_access() {
        let engine = DocTemplateEngine::new();
        let xml =
            r#"<user><name>{{ user.profile.name }}</name><email>{{ user.email }}</email></user>"#;
        let data = json!({
            "user": {
                "profile": {"name": "Alice"},
                "email": "alice@example.com"
            }
        });

        let result = engine.render_xml(xml, &data).unwrap();
        assert!(result.contains("<name>Alice</name>"));
        assert!(result.contains("<email>alice@example.com</email>"));
    }

    #[test]
    fn array_access() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root><first>{{ items[0] }}</first><last>{{ items[-1] }}</last></root>"#;
        let data = json!({"items": ["a", "b", "c", "d"]});

        let result = engine.render_xml(xml, &data).unwrap();
        assert!(result.contains("<first>a</first>"));
        assert!(result.contains("<last>d</last>"));
    }

    #[test]
    fn loop_with_index() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<list><_>{% for item in items %}</_><item index="{{ loop.index }}">{{ item }}</item><_>{% endfor %}</_></list>"#;
        let data = json!({"items": ["a", "b", "c"]});

        let result = engine.render_xml(xml, &data).unwrap();
        assert!(result.contains(r#"<item index="1">a</item>"#));
        assert!(result.contains(r#"<item index="2">b</item>"#));
        assert!(result.contains(r#"<item index="3">c</item>"#));
        assert!(!result.contains("<_>"));
    }

    #[test]
    fn nested_loops() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root>
            <_>{% for category in categories %}</_>
            <category name="{{ category.name }}">
                <_>{% for item in category.items %}</_>
                <item>{{ item }}</item>
                <_>{% endfor %}</_>
            </category>
            <_>{% endfor %}</_>
        </root>"#;

        let data = json!({
            "categories": [
                {"name": "Fruits", "items": ["Apple", "Banana"]},
                {"name": "Vegetables", "items": ["Carrot"]}
            ]
        });

        let result = engine.render_xml(xml, &data).unwrap();
        assert!(result.contains(r#"<category name="Fruits">"#));
        assert!(result.contains("<item>Apple</item>"));
        assert!(result.contains("<item>Banana</item>"));
        assert!(result.contains(r#"<category name="Vegetables">"#));
        assert!(result.contains("<item>Carrot</item>"));
    }

    #[test]
    fn conditionals_if_else() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root><_>{% if premium %}</_><status>Premium</status><_>{% else %}</_><status>Basic</status><_>{% endif %}</_></root>"#;

        let premium_result = engine.render_xml(xml, &json!({"premium": true})).unwrap();
        assert!(premium_result.contains("<status>Premium</status>"));
        assert!(!premium_result.contains("<status>Basic</status>"));

        let basic_result = engine.render_xml(xml, &json!({"premium": false})).unwrap();
        assert!(basic_result.contains("<status>Basic</status>"));
        assert!(!basic_result.contains("<status>Premium</status>"));
    }

    #[test]
    fn conditionals_elif() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root><_>{% if score >= 90 %}</_><grade>A</grade><_>{% elif score >= 80 %}</_><grade>B</grade><_>{% elif score >= 70 %}</_><grade>C</grade><_>{% else %}</_><grade>F</grade><_>{% endif %}</_></root>"#;

        let a_result = engine.render_xml(xml, &json!({"score": 95})).unwrap();
        assert!(a_result.contains("<grade>A</grade>"));

        let b_result = engine.render_xml(xml, &json!({"score": 85})).unwrap();
        assert!(b_result.contains("<grade>B</grade>"));

        let c_result = engine.render_xml(xml, &json!({"score": 75})).unwrap();
        assert!(c_result.contains("<grade>C</grade>"));

        let f_result = engine.render_xml(xml, &json!({"score": 50})).unwrap();
        assert!(f_result.contains("<grade>F</grade>"));
    }

    #[test]
    fn filters() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root>
            <upper>{{ name | upper }}</upper>
            <lower>{{ name | lower }}</lower>
            <length>{{ items | length }}</length>
            <first>{{ items | first }}</first>
            <last>{{ items | last }}</last>
            <joined>{{ items | join(", ") }}</joined>
        </root>"#;

        let data = json!({
            "name": "Hello World",
            "items": ["a", "b", "c"]
        });

        let result = engine.render_xml(xml, &data).unwrap();
        assert!(result.contains("<upper>HELLO WORLD</upper>"));
        assert!(result.contains("<lower>hello world</lower>"));
        assert!(result.contains("<length>3</length>"));
        assert!(result.contains("<first>a</first>"));
        assert!(result.contains("<last>c</last>"));
        assert!(result.contains("<joined>a, b, c</joined>"));
    }

    #[test]
    fn xml_escaping() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root><content>{{ text }}</content></root>"#;
        let data = json!({"text": "< & > \" '"});

        let result = engine.render_xml(xml, &data).unwrap();
        assert!(result.contains("&lt;"));
        assert!(result.contains("&amp;"));
        assert!(result.contains("&gt;"));
    }

    #[test]
    fn empty_loop() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root><_>{% for item in items %}</_><item>{{ item }}</item><_>{% endfor %}</_></root>"#;
        let data = json!({"items": []});

        let result = engine.render_xml(xml, &data).unwrap();
        assert!(!result.contains("<item>"));
        assert!(!result.contains("<_>"));
    }

    #[test]
    fn loop_variables() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root><_>{% for item in items %}</_><item first="{{ loop.first }}" last="{{ loop.last }}" length="{{ loop.length }}">{{ item }}</item><_>{% endfor %}</_></root>"#;
        let data = json!({"items": ["a", "b", "c"]});

        let result = engine.render_xml(xml, &data).unwrap();
        assert!(result.contains(r#"first="true""#));
        assert!(result.contains(r#"last="true""#));
        assert!(result.contains(r#"length="3""#));
    }
}

// ============================================================================
// HTML Integration Tests
// ============================================================================

mod html_tests {
    use super::*;

    #[test]
    fn simple_template() {
        let engine = DocTemplateEngine::new();
        let html =
            r#"<!DOCTYPE html><html><body><h1>{{ title }}</h1><p>{{ content }}</p></body></html>"#;
        let data = json!({
            "title": "Welcome",
            "content": "Hello, world!"
        });

        let result = engine.render_html(html, &data).unwrap();
        assert!(result.contains("<h1>Welcome</h1>"));
        assert!(result.contains("<p>Hello, world!</p>"));
    }

    #[test]
    fn loop_rendering() {
        let engine = DocTemplateEngine::new();
        let html = r#"<ul>{% for item in items %}<li>{{ item.name }}: ${{ item.price }}</li>{% endfor %}</ul>"#;
        let data = json!({
            "items": [
                {"name": "Apple", "price": 1.50},
                {"name": "Banana", "price": 0.75}
            ]
        });

        let result = engine.render_html(html, &data).unwrap();
        assert!(result.contains("<li>Apple: $1.5</li>"));
        assert!(result.contains("<li>Banana: $0.75</li>"));
    }

    #[test]
    fn html_escaping_prevents_xss() {
        let engine = DocTemplateEngine::new();
        let html = r#"<div>{{ user_input }}</div>"#;
        let data = json!({"user_input": "<script>alert('xss')</script>"});

        let result = engine.render_html(html, &data).unwrap();
        assert!(!result.contains("<script>"));
        assert!(result.contains("&lt;script&gt;"));
    }

    #[test]
    fn conditional_content() {
        let engine = DocTemplateEngine::new();
        let html = r#"{% if logged_in %}<nav>Welcome, {{ user.name }}</nav>{% else %}<nav><a href="/login">Login</a></nav>{% endif %}"#;

        let logged_in = engine
            .render_html(html, &json!({"logged_in": true, "user": {"name": "Alice"}}))
            .unwrap();
        assert!(logged_in.contains("Welcome, Alice"));

        let logged_out = engine
            .render_html(html, &json!({"logged_in": false}))
            .unwrap();
        assert!(logged_out.contains("/login"));
    }
}

// ============================================================================
// DOCX Integration Tests
// ============================================================================

mod docx_tests {
    use super::*;

    #[test]
    fn simple_variable_substitution() {
        let doc = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
    <w:body>
        <w:p><w:r><w:t>Dear {{ customer.name }},</w:t></w:r></w:p>
        <w:p><w:r><w:t>Thank you for order #{{ order.id }}.</w:t></w:r></w:p>
    </w:body>
</w:document>"#;

        let docx = create_test_docx(doc);
        let data = json!({
            "customer": {"name": "John Doe"},
            "order": {"id": "12345"}
        });

        let result = doctpl::process_docx(&docx, &data).unwrap();
        let content = extract_document_xml(&result);

        assert!(content.contains("Dear John Doe,"));
        assert!(content.contains("Thank you for order #12345."));
    }

    #[test]
    fn table_loop() {
        let doc = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
    <w:body>
        <w:tbl>
            <w:tr><w:tc><w:p><w:r><w:t>Name</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Price</w:t></w:r></w:p></w:tc></w:tr>
            <w:tr><w:tc><w:p><w:r><w:t>{% for item in items %}</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc></w:tr>
            <w:tr><w:tc><w:p><w:r><w:t>{{ item.name }}</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>{{ item.price }}</w:t></w:r></w:p></w:tc></w:tr>
            <w:tr><w:tc><w:p><w:r><w:t>{% endfor %}</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t></w:t></w:r></w:p></w:tc></w:tr>
        </w:tbl>
    </w:body>
</w:document>"#;

        let docx = create_test_docx(doc);
        let data = json!({
            "items": [
                {"name": "Widget", "price": "9.99"},
                {"name": "Gadget", "price": "24.99"}
            ]
        });

        let result = doctpl::process_docx(&docx, &data).unwrap();
        let content = extract_document_xml(&result);

        assert!(content.contains("Widget"));
        assert!(content.contains("9.99"));
        assert!(content.contains("Gadget"));
        assert!(content.contains("24.99"));
        // Control rows should be removed
        assert!(!content.contains("{% for"));
        assert!(!content.contains("{% endfor"));
    }

    #[test]
    fn fragmented_expression_handling() {
        // Simulates Word fragmenting {{ customer.name }} across multiple runs
        let doc = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
    <w:body>
        <w:p>
            <w:r><w:t>Hello </w:t></w:r>
            <w:r><w:t>{{</w:t></w:r>
            <w:r><w:rPr><w:b/></w:rPr><w:t> custo</w:t></w:r>
            <w:r><w:t>mer.name }}</w:t></w:r>
            <w:r><w:t>!</w:t></w:r>
        </w:p>
    </w:body>
</w:document>"#;

        let docx = create_test_docx(doc);
        let data = json!({"customer": {"name": "Alice"}});

        let result = doctpl::process_docx(&docx, &data).unwrap();
        let content = extract_document_xml(&result);

        assert!(content.contains("Alice"));
    }

    #[test]
    fn conditional_paragraph() {
        let doc = r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
    <w:body>
        <w:p><w:r><w:t>{% if show_notes %}</w:t></w:r></w:p>
        <w:p><w:r><w:t>Notes: {{ notes }}</w:t></w:r></w:p>
        <w:p><w:r><w:t>{% endif %}</w:t></w:r></w:p>
    </w:body>
</w:document>"#;

        let docx = create_test_docx(doc);

        // Test with condition true
        let data_true = json!({"show_notes": true, "notes": "Important info"});
        let result_true = doctpl::process_docx(&docx, &data_true).unwrap();
        let content_true = extract_document_xml(&result_true);
        assert!(content_true.contains("Notes: Important info"));

        // Test with condition false
        let data_false = json!({"show_notes": false, "notes": "Should not appear"});
        let result_false = doctpl::process_docx(&docx, &data_false).unwrap();
        let content_false = extract_document_xml(&result_false);
        assert!(!content_false.contains("Notes:"));
    }

    #[test]
    fn preserves_other_files() {
        let doc = r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>{{ name }}</w:t></w:r></w:p></w:body></w:document>"#;
        let docx = create_test_docx(doc);
        let data = json!({"name": "Test"});

        let result = doctpl::process_docx(&docx, &data).unwrap();

        // Verify other files are preserved
        let cursor = Cursor::new(&result);
        let archive = ZipArchive::new(cursor).unwrap();

        let file_names: Vec<_> = archive.file_names().map(|s| s.to_string()).collect();

        assert!(file_names.contains(&"[Content_Types].xml".to_string()));
        assert!(file_names.contains(&"_rels/.rels".to_string()));
        assert!(file_names.contains(&"word/document.xml".to_string()));
    }

    #[test]
    fn validate_valid_docx() {
        let doc = r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"/>"#;
        let docx = create_test_docx(doc);

        assert!(doctpl::validate_docx(&docx).is_ok());
    }

    #[test]
    fn validate_invalid_data() {
        assert!(doctpl::validate_docx(b"not a zip file").is_err());
    }
}

// ============================================================================
// File-based Tests
// ============================================================================

mod file_tests {
    use super::*;

    #[test]
    fn render_xml_file() {
        let engine = DocTemplateEngine::new();

        let mut file = NamedTempFile::with_suffix(".xml").unwrap();
        file.write_all(b"<root><value>{{ x }}</value></root>")
            .unwrap();

        let data = json!({"x": 42});
        let result = engine.render_file(file.path(), &data).unwrap();
        let result_str = String::from_utf8(result).unwrap();

        assert!(result_str.contains("<value>42</value>"));
    }

    #[test]
    fn render_html_file() {
        let engine = DocTemplateEngine::new();

        let mut file = NamedTempFile::with_suffix(".html").unwrap();
        file.write_all(b"<p>{{ msg }}</p>").unwrap();

        let data = json!({"msg": "Hello"});
        let result = engine.render_file(file.path(), &data).unwrap();
        let result_str = String::from_utf8(result).unwrap();

        assert!(result_str.contains("<p>Hello</p>"));
    }

    #[test]
    fn render_docx_file() {
        let engine = DocTemplateEngine::new();

        // Create a temp DOCX file
        let doc = r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>{{ text }}</w:t></w:r></w:p></w:body></w:document>"#;
        let docx_data = create_test_docx(doc);

        let mut file = NamedTempFile::with_suffix(".docx").unwrap();
        file.write_all(&docx_data).unwrap();

        let data = json!({"text": "File Test"});
        let result = engine.render_file(file.path(), &data).unwrap();

        let content = extract_document_xml(&result);
        assert!(content.contains("File Test"));
    }

    #[test]
    fn format_from_extension() {
        assert_eq!(Format::from_extension("docx"), Some(Format::Docx));
        assert_eq!(Format::from_extension("xml"), Some(Format::Xml));
        assert_eq!(Format::from_extension("html"), Some(Format::Html));
        assert_eq!(Format::from_extension("htm"), Some(Format::Html));
        assert_eq!(Format::from_extension("pdf"), None);
    }
}

// ============================================================================
// Edge Cases and Error Handling
// ============================================================================

mod edge_cases {
    use super::*;

    #[test]
    fn unicode_content() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root><text>{{ message }}</text></root>"#;
        let data = json!({"message": "Hello 世界! 🌍"});

        let result = engine.render_xml(xml, &data).unwrap();
        assert!(result.contains("Hello 世界! 🌍"));
    }

    #[test]
    fn empty_string_values() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root><name>{{ name }}</name></root>"#;
        let data = json!({"name": ""});

        let result = engine.render_xml(xml, &data).unwrap();
        assert!(result.contains("<name></name>") || result.contains("<name/>"));
    }

    #[test]
    fn null_values_with_default() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root><name>{{ name | default("Unknown") }}</name></root>"#;
        let data = json!({});

        let result = engine.render_xml(xml, &data).unwrap();
        assert!(result.contains("<name>Unknown</name>"));
    }

    #[test]
    fn deeply_nested_data() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root><value>{{ a.b.c.d.e }}</value></root>"#;
        let data = json!({"a": {"b": {"c": {"d": {"e": "deep"}}}}});

        let result = engine.render_xml(xml, &data).unwrap();
        assert!(result.contains("<value>deep</value>"));
    }

    #[test]
    fn boolean_values() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root><flag>{{ flag }}</flag></root>"#;

        let true_result = engine.render_xml(xml, &json!({"flag": true})).unwrap();
        assert!(true_result.contains("<flag>true</flag>"));

        let false_result = engine.render_xml(xml, &json!({"flag": false})).unwrap();
        assert!(false_result.contains("<flag>false</flag>"));
    }

    #[test]
    fn numeric_values() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root><int>{{ i }}</int><float>{{ f }}</float></root>"#;
        let data = json!({"i": 42, "f": std::f64::consts::PI});

        let result = engine.render_xml(xml, &data).unwrap();
        assert!(result.contains("<int>42</int>"));
        assert!(result.contains(&std::f64::consts::PI.to_string()));
    }

    #[test]
    fn preserves_siblings_of_removed_elements() {
        let engine = DocTemplateEngine::new();
        let xml = r#"<root>
            <before>stay</before>
            <_>{% if false %}</_>
            <conditional>remove</conditional>
            <_>{% endif %}</_>
            <after>stay</after>
        </root>"#;
        let data = json!({});

        let result = engine.render_xml(xml, &data).unwrap();
        assert!(result.contains("<before>stay</before>"));
        assert!(result.contains("<after>stay</after>"));
        assert!(!result.contains("<conditional>"));
    }
}
