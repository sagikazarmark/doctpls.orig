//! HTML format processor.

use crate::ast::TemplateAst;
use crate::error::Result;
use crate::parser::parse;
use crate::renderer::{render, MissingVariableBehavior, RenderContext};
use crate::value::Value;

/// HTML template processor
pub struct HtmlProcessor {
    pub auto_escape: bool,
    pub missing_behavior: MissingVariableBehavior,
}

impl Default for HtmlProcessor {
    fn default() -> Self {
        Self {
            auto_escape: true,
            missing_behavior: MissingVariableBehavior::Strict,
        }
    }
}

impl HtmlProcessor {
    /// Create a new HTML processor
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
    fn test_html_simple() {
        let processor = HtmlProcessor::new();
        let result = processor
            .render_str("<p>Hello, {{ name }}!</p>", json!({"name": "World"}).into())
            .unwrap();
        assert_eq!(result, "<p>Hello, World!</p>");
    }

    #[test]
    fn test_html_auto_escape() {
        let processor = HtmlProcessor::new();
        let result = processor
            .render_str(
                "<p>{{ content }}</p>",
                json!({"content": "<script>alert('xss')</script>"}).into(),
            )
            .unwrap();
        assert!(result.contains("&lt;script&gt;"));
        assert!(!result.contains("<script>"));
    }

    #[test]
    fn test_html_no_auto_escape() {
        let mut processor = HtmlProcessor::new();
        processor.auto_escape = false;
        let result = processor
            .render_str(
                "<p>{{ content }}</p>",
                json!({"content": "<b>bold</b>"}).into(),
            )
            .unwrap();
        assert_eq!(result, "<p><b>bold</b></p>");
    }
}
