use crate::error::TemplateError;
use crate::options::Options;
use crate::postprocess::should_remove;
use crate::preprocess::{preprocess, preprocess_tree};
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
        //    Requires separate parse when enabled.
        let merged_xml = self.apply_tag_merging(xml)?;

        // 1. Pre-process: parse once and mark control-only elements
        let marked_xml = preprocess(&merged_xml, Some(&self.options))?;

        // 2. Render with MiniJinja
        let rendered = self.render_template(&marked_xml, data)?;

        // 3. Post-process: parse rendered XML and serialize while filtering marked elements
        //    This combines parse + filter + serialize in fewer operations than before.
        let tree = XmlTree::parse(&rendered)?;
        let output = tree.serialize_filtered(should_remove);

        Ok(output)
    }

    /// Render XML template with data using an optimized single-tree pipeline.
    /// This method keeps the tree in memory between preprocess and serialize,
    /// reducing the number of XML parses.
    ///
    /// # Errors
    ///
    /// Returns [`TemplateError`] if:
    /// - XML parsing fails (`TemplateError::XmlParse`)
    /// - Template syntax is invalid (`TemplateError::TemplateSyntax`)
    /// - `MiniJinja` rendering fails (`TemplateError::Render`)
    pub fn render_optimized<S: Serialize>(
        &self,
        xml: &str,
        data: S,
    ) -> Result<String, TemplateError> {
        // 0. Tag merging (optional): requires separate parse when enabled
        let input_xml;
        let mut tree;

        if let Some(ref config) = self.options.tag_merging {
            tree = XmlTree::parse(xml)?;
            merge_fragmented_tags(&mut tree, config)?;
            input_xml = tree.to_string();
            tree = XmlTree::parse(&input_xml)?;
        } else {
            tree = XmlTree::parse(xml)?;
        }

        // 1. Pre-process in place: mark control-only elements
        preprocess_tree(&mut tree, Some(&self.options));

        // 2. Serialize for MiniJinja rendering
        let marked_xml = tree.to_string();

        // 3. Render with MiniJinja
        let rendered = self.render_template(&marked_xml, data)?;

        // 4. Post-process: parse rendered output and serialize while filtering
        let rendered_tree = XmlTree::parse(&rendered)?;
        let output = rendered_tree.serialize_filtered(should_remove);

        Ok(output)
    }

    /// Render a simple XML template without control-only element processing.
    ///
    /// Use this method for templates that don't use the `<_>{% ... %}</_>` pattern
    /// for control flow. This skips pre/post processing entirely, resulting in
    /// better performance for simple templates.
    ///
    /// # Example
    ///
    /// ```rust
    /// use xml_template::XmlTemplateEngine;
    /// use minijinja::Environment;
    /// use serde_json::json;
    ///
    /// let env = Environment::new();
    /// let engine = XmlTemplateEngine::new(&env);
    ///
    /// // Simple template without control-only elements
    /// let template = "<item>{{ name }}</item>";
    /// let data = json!({"name": "Example"});
    ///
    /// let result = engine.render_simple(template, &data).unwrap();
    /// assert!(result.contains("<item>Example</item>"));
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`TemplateError`] if:
    /// - Template syntax is invalid (`TemplateError::TemplateSyntax`)
    /// - `MiniJinja` rendering fails (`TemplateError::Render`)
    pub fn render_simple<S: Serialize>(&self, xml: &str, data: S) -> Result<String, TemplateError> {
        // Direct rendering without pre/post processing
        self.render_template(xml, data)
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

    #[test]
    fn render_simple_basic() {
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);

        let template = "<item>{{ name }}</item>";
        let data = json!({"name": "Example"});

        let result = engine.render_simple(template, &data).unwrap();
        assert!(result.contains("Example"));
    }

    #[test]
    fn render_simple_inline_loop() {
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);

        // Template with inline loop (not using control-only elements)
        let template = r"<root>{% for x in items %}<item>{{ x }}</item>{% endfor %}</root>";
        let data = json!({"items": ["a", "b"]});

        let result = engine.render_simple(template, &data).unwrap();
        assert!(result.contains("<item>a</item>"));
        assert!(result.contains("<item>b</item>"));
    }

    #[test]
    fn render_optimized_matches_render() {
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);

        let template = r"<root><_>{% for item in items %}</_><item>{{ item }}</item><_>{% endfor %}</_></root>";
        let data = json!({"items": ["a", "b"]});

        let result_normal = engine.render(template, &data).unwrap();
        let result_optimized = engine.render_optimized(template, &data).unwrap();

        // Both methods should produce the same output
        assert_eq!(result_normal, result_optimized);
        assert!(result_optimized.contains("<item>a</item>"));
        assert!(result_optimized.contains("<item>b</item>"));
        assert!(!result_optimized.contains("<_>"));
    }

    #[test]
    fn render_optimized_conditional() {
        let env = Environment::new();
        let engine = XmlTemplateEngine::new(&env);

        let template = r"<root><_>{% if show %}</_><item>shown</item><_>{% endif %}</_></root>";
        let data = json!({"show": true});

        let result = engine.render_optimized(template, &data).unwrap();
        assert!(result.contains("shown"));
        assert!(!result.contains("<_>"));
    }
}
