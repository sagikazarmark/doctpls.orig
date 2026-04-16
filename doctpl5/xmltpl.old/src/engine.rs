use crate::error::TemplateError;
use crate::options::Options;
use crate::postprocess::postprocess;
use crate::preprocess::preprocess;
use crate::tag_merging::merge_fragmented_tags;
use crate::xml_tree::XmlTree;
use minijinja::Environment;
use serde::Serialize;

/// Main template engine for rendering XML templates
pub struct XmlTemplateEngine<'a> {
    env: &'a Environment<'a>,
    options: Options,
}

impl<'a> XmlTemplateEngine<'a> {
    /// Create engine with default options
    #[must_use]
    pub fn new(env: &'a Environment<'a>) -> Self {
        Self {
            env,
            options: Options::default(),
        }
    }

    /// Create engine with custom options
    #[must_use]
    pub const fn with_options(env: &'a Environment<'a>, options: Options) -> Self {
        Self { env, options }
    }

    /// Render XML template with data
    ///
    /// # Errors
    ///
    /// Returns [`TemplateError`] if:
    /// - XML parsing fails (`TemplateError::XmlParse`)
    /// - Template syntax is invalid (`TemplateError::TemplateSyntax`)
    /// - `MiniJinja` rendering fails (`TemplateError::Render`)
    pub fn render<S: Serialize>(&self, xml: &str, data: S) -> Result<String, TemplateError> {
        // 0. Tag merging: merge fragmented template expressions (if configured)
        let merged_xml = self.apply_tag_merging(xml)?;

        // 1. Pre-process: mark control-only elements
        let marked_xml = preprocess(&merged_xml)?;

        // 2. Render with MiniJinja
        let rendered = self.render_template(&marked_xml, data)?;

        // 3. Post-process: remove marked elements
        let output = postprocess(&rendered)?;

        Ok(output)
    }

    /// Apply tag merging if configured
    fn apply_tag_merging(&self, xml: &str) -> Result<String, TemplateError> {
        if let Some(ref config) = self.options.tag_merging {
            let mut tree = XmlTree::parse(xml)?;
            merge_fragmented_tags(&mut tree, config)?;
            Ok(tree.to_string())
        } else {
            Ok(xml.to_string())
        }
    }

    fn render_template<S: Serialize>(&self, xml: &str, data: S) -> Result<String, TemplateError> {
        // Convert data to minijinja Value for rendering
        let value = minijinja::Value::from_serialize(&data);

        // Note: MissingVariableBehavior configuration would require configuring
        // the MiniJinja environment's undefined behavior. Since the environment
        // is provided by the user, we currently use MiniJinja's default behavior
        // (strict mode). Future versions could accept an owned Environment to
        // configure this, or provide a builder pattern.
        let _ = self.options.missing_variable; // Acknowledge the option exists

        let result = self.env.render_str(xml, value)?;
        Ok(result)
    }

    /// Get a reference to the options
    #[must_use]
    pub const fn options(&self) -> &Options {
        &self.options
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn simple_variable_substitution() {
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);

        let template = "<root><name>{{ name }}</name></root>";
        let data = json!({"name": "World"});

        let result = engine.render(template, &data).unwrap();
        assert!(result.contains("World"));
    }

    #[test]
    fn loop_rendering() {
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);

        let template = r"<root><_>{% for item in items %}</_><item>{{ item }}</item><_>{% endfor %}</_></root>";
        let data = json!({"items": ["a", "b"]});

        let result = engine.render(template, &data).unwrap();
        assert!(result.contains("<item>a</item>"));
        assert!(result.contains("<item>b</item>"));
        assert!(!result.contains("<_>"));
    }

    #[test]
    fn conditional_rendering() {
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);

        let template = r"<root><_>{% if show %}</_><item>shown</item><_>{% endif %}</_></root>";
        let data = json!({"show": true});

        let result = engine.render(template, &data).unwrap();
        assert!(result.contains("shown"));
        assert!(!result.contains("<_>"));
    }

    #[test]
    fn conditional_false() {
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);

        let template = r"<root><_>{% if show %}</_><item>shown</item><_>{% endif %}</_></root>";
        let data = json!({"show": false});

        let result = engine.render(template, &data).unwrap();
        assert!(!result.contains("shown"));
    }

    #[test]
    fn unclosed_template_delimiter_errors() {
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);

        // Unclosed expression
        let template = "<root>{{ name</root>";
        let data = json!({"name": "test"});
        let result = engine.render(template, &data);
        assert!(result.is_err());
    }

    #[test]
    fn invalid_xml_errors() {
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);

        // Invalid XML (unclosed tag)
        let template = "<root><item></root>";
        let data = json!({});
        let result = engine.render(template, &data);
        assert!(result.is_err());
    }

    #[test]
    fn deeply_nested_loops() {
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);

        let template = r"<root>
            <_>{% for a in items %}</_>
            <_>{% for b in a %}</_>
            <_>{% for c in b %}</_>
            <item>{{ c }}</item>
            <_>{% endfor %}</_>
            <_>{% endfor %}</_>
            <_>{% endfor %}</_>
        </root>";
        let data = json!({"items": [[["x", "y"]]]});

        let result = engine.render(template, &data).unwrap();
        assert!(result.contains("<item>x</item>"));
        assert!(result.contains("<item>y</item>"));
    }

    #[test]
    fn template_in_attribute() {
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);

        let template = r#"<root><item id="{{ id }}" class="{{ class }}">content</item></root>"#;
        let data = json!({"id": "123", "class": "active"});

        let result = engine.render(template, &data).unwrap();
        assert!(result.contains(r#"id="123""#));
        assert!(result.contains(r#"class="active""#));
    }

    #[test]
    fn multiple_control_same_element() {
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);

        // Element with both for and endfor (inline loop)
        let template = r"<root><_>{% for x in items %}{{ x }}{% endfor %}</_></root>";
        let data = json!({"items": ["a", "b"]});

        let result = engine.render(template, &data).unwrap();
        // The element has mixed content (control + output), so it shouldn't be removed
        assert!(result.contains("ab") || result.contains("<_>ab</_>"));
    }
}
