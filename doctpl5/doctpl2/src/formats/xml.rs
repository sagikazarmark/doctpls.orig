//! XML format processor.

use crate::ast::TemplateAst;
use crate::error::Result;
use crate::parser::parse;
use crate::renderer::{render, MissingVariableBehavior, RenderContext};
use crate::value::Value;

/// XML template processor
pub struct XmlProcessor {
    pub auto_escape: bool,
    pub missing_behavior: MissingVariableBehavior,
}

impl Default for XmlProcessor {
    fn default() -> Self {
        Self {
            auto_escape: true,
            missing_behavior: MissingVariableBehavior::Strict,
        }
    }
}

impl XmlProcessor {
    /// Create a new XML processor
    pub fn new() -> Self {
        Self::default()
    }

    /// Compile a template from string
    pub fn compile(&self, template: &str) -> Result<TemplateAst> {
        parse(template)
    }

    /// Render a compiled template with data
    pub fn render(&self, ast: &TemplateAst, data: Value) -> Result<String> {
        let mut context = RenderContext::new(data);
        context.auto_escape = self.auto_escape;
        context.missing_behavior = self.missing_behavior;
        render(ast, &mut context)
    }

    /// Compile and render in one step
    pub fn render_str(&self, template: &str, data: Value) -> Result<String> {
        let ast = self.compile(template)?;
        self.render(&ast, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_xml_simple() {
        let processor = XmlProcessor::new();
        let result = processor
            .render_str("<item>{{ name }}</item>", json!({"name": "Test"}).into())
            .unwrap();
        assert_eq!(result, "<item>Test</item>");
    }

    #[test]
    fn test_xml_auto_escape() {
        let processor = XmlProcessor::new();
        let result = processor
            .render_str(
                "<item>{{ content }}</item>",
                json!({"content": "<value>&test</value>"}).into(),
            )
            .unwrap();
        assert!(result.contains("&lt;value&gt;"));
        assert!(result.contains("&amp;"));
    }
}
