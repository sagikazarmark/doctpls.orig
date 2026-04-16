//! Renderer for evaluating AST and producing output

use crate::ast::*;
use crate::engine::MissingVariableBehavior;
use crate::error::TemplateError;
use crate::filters::apply_filter;
use crate::value::{Number, Value};
use indexmap::IndexMap;

/// Context for template rendering
pub struct RenderContext {
    /// Stack of variable scopes
    scopes: Vec<IndexMap<String, Value>>,
    /// Behavior for missing variables
    pub missing_behavior: MissingVariableBehavior,
    /// Whether to auto-escape output
    pub auto_escape: bool,
    /// Format being rendered (affects escaping)
    pub format: RenderFormat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderFormat {
    Html,
    Xml,
    Docx,
}

impl RenderContext {
    pub fn new(data: Value) -> Self {
        let mut scope = IndexMap::new();
        if let Value::Object(obj) = data {
            scope = obj;
        }
        Self {
            scopes: vec![scope],
            missing_behavior: MissingVariableBehavior::Strict,
            auto_escape: true,
            format: RenderFormat::Html,
        }
    }

    pub fn with_missing_behavior(mut self, behavior: MissingVariableBehavior) -> Self {
        self.missing_behavior = behavior;
        self
    }

    pub fn with_auto_escape(mut self, auto_escape: bool) -> Self {
        self.auto_escape = auto_escape;
        self
    }

    pub fn with_format(mut self, format: RenderFormat) -> Self {
        self.format = format;
        self
    }

    /// Push a new scope for loop variables
    pub fn push_scope(&mut self) {
        self.scopes.push(IndexMap::new());
    }

    /// Pop the current scope
    pub fn pop_scope(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }

    /// Set a variable in the current scope
    pub fn set(&mut self, name: &str, value: Value) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), value);
        }
    }

    /// Get a variable from the scope chain
    pub fn get(&self, name: &str) -> Option<&Value> {
        for scope in self.scopes.iter().rev() {
            if let Some(value) = scope.get(name) {
                return Some(value);
            }
        }
        None
    }
}

/// Renderer for template AST
pub struct Renderer;

impl Renderer {
    pub fn new() -> Self {
        Self
    }

    /// Render an AST to a string
    pub fn render(&self, ast: &TemplateAst, ctx: &mut RenderContext) -> Result<String, TemplateError> {
        let mut output = String::new();

        for node in &ast.nodes {
            let rendered = self.render_node(node, ctx)?;
            output.push_str(&rendered);
        }

        Ok(output)
    }

    fn render_node(&self, node: &Node, ctx: &mut RenderContext) -> Result<String, TemplateError> {
        match node {
            Node::Text(text) => Ok(text.clone()),
            Node::Comment(_) => Ok(String::new()),
            Node::Output {
                expr,
                strip_before: _,
                strip_after: _,
            } => {
                let value = self.evaluate_expression(expr, ctx)?;
                let mut text = value.to_output_string();

                // Apply auto-escaping if enabled
                if ctx.auto_escape {
                    text = self.escape_output(&text, ctx.format);
                }

                Ok(text)
            }
            Node::ForLoop {
                variable,
                key_variable,
                iterable,
                body,
                ..
            } => self.render_for_loop(variable, key_variable.as_deref(), iterable, body, ctx),
            Node::Conditional {
                condition,
                then_branch,
                elif_branches,
                else_branch,
                ..
            } => self.render_conditional(condition, then_branch, elif_branches, else_branch, ctx),
        }
    }

    fn render_for_loop(
        &self,
        variable: &str,
        key_variable: Option<&str>,
        iterable: &Expression,
        body: &[Node],
        ctx: &mut RenderContext,
    ) -> Result<String, TemplateError> {
        let iter_value = self.evaluate_expression(iterable, ctx)?;
        let mut output = String::new();

        match iter_value {
            Value::Array(items) => {
                let len = items.len();
                for (index, item) in items.into_iter().enumerate() {
                    ctx.push_scope();
                    ctx.set(variable, item);

                    // Set loop variables
                    let mut loop_obj = IndexMap::new();
                    loop_obj.insert("index".to_string(), Value::Number(Number::Integer((index + 1) as i64)));
                    loop_obj.insert("index0".to_string(), Value::Number(Number::Integer(index as i64)));
                    loop_obj.insert("first".to_string(), Value::Bool(index == 0));
                    loop_obj.insert("last".to_string(), Value::Bool(index == len - 1));
                    loop_obj.insert("length".to_string(), Value::Number(Number::Integer(len as i64)));
                    ctx.set("loop", Value::Object(loop_obj));

                    for node in body {
                        output.push_str(&self.render_node(node, ctx)?);
                    }

                    ctx.pop_scope();
                }
            }
            Value::Object(obj) => {
                let len = obj.len();
                for (index, (key, value)) in obj.into_iter().enumerate() {
                    ctx.push_scope();

                    if let Some(key_var) = key_variable {
                        ctx.set(key_var, Value::String(key));
                        ctx.set(variable, value);
                    } else {
                        ctx.set(variable, Value::String(key));
                    }

                    // Set loop variables
                    let mut loop_obj = IndexMap::new();
                    loop_obj.insert("index".to_string(), Value::Number(Number::Integer((index + 1) as i64)));
                    loop_obj.insert("index0".to_string(), Value::Number(Number::Integer(index as i64)));
                    loop_obj.insert("first".to_string(), Value::Bool(index == 0));
                    loop_obj.insert("last".to_string(), Value::Bool(index == len - 1));
                    loop_obj.insert("length".to_string(), Value::Number(Number::Integer(len as i64)));
                    ctx.set("loop", Value::Object(loop_obj));

                    for node in body {
                        output.push_str(&self.render_node(node, ctx)?);
                    }

                    ctx.pop_scope();
                }
            }
            _ => {
                return Err(TemplateError::TypeError {
                    expected: "array or object".to_string(),
                    found: format!("{:?}", iter_value),
                    context: "for loop iterable".to_string(),
                });
            }
        }

        Ok(output)
    }

    fn render_conditional(
        &self,
        condition: &Expression,
        then_branch: &[Node],
        elif_branches: &[(Expression, Vec<Node>)],
        else_branch: &Option<Vec<Node>>,
        ctx: &mut RenderContext,
    ) -> Result<String, TemplateError> {
        let cond_value = self.evaluate_expression(condition, ctx)?;

        if cond_value.is_truthy() {
            let mut output = String::new();
            for node in then_branch {
                output.push_str(&self.render_node(node, ctx)?);
            }
            return Ok(output);
        }

        for (elif_cond, elif_body) in elif_branches {
            let elif_value = self.evaluate_expression(elif_cond, ctx)?;
            if elif_value.is_truthy() {
                let mut output = String::new();
                for node in elif_body {
                    output.push_str(&self.render_node(node, ctx)?);
                }
                return Ok(output);
            }
        }

        if let Some(else_body) = else_branch {
            let mut output = String::new();
            for node in else_body {
                output.push_str(&self.render_node(node, ctx)?);
            }
            return Ok(output);
        }

        Ok(String::new())
    }

    fn evaluate_expression(&self, expr: &Expression, ctx: &mut RenderContext) -> Result<Value, TemplateError> {
        match expr {
            Expression::Literal(value) => Ok(value.clone()),
            Expression::Variable(path) => self.evaluate_variable(path, ctx),
            Expression::BinaryOp { left, op, right } => {
                let left_val = self.evaluate_expression(left, ctx)?;
                let right_val = self.evaluate_expression(right, ctx)?;
                self.evaluate_binary_op(&left_val, *op, &right_val)
            }
            Expression::UnaryOp { op, operand } => {
                let val = self.evaluate_expression(operand, ctx)?;
                self.evaluate_unary_op(*op, &val)
            }
            Expression::Ternary {
                condition,
                then_expr,
                else_expr,
            } => {
                let cond = self.evaluate_expression(condition, ctx)?;
                if cond.is_truthy() {
                    self.evaluate_expression(then_expr, ctx)
                } else {
                    self.evaluate_expression(else_expr, ctx)
                }
            }
            Expression::Filter { value, filter } => {
                let val = self.evaluate_expression(value, ctx)?;
                let args: Vec<Value> = filter
                    .args
                    .iter()
                    .map(|arg| self.evaluate_expression(arg, ctx))
                    .collect::<Result<Vec<_>, _>>()?;
                apply_filter(&filter.name, val, &args)
            }
        }
    }

    fn evaluate_variable(&self, path: &VariablePath, ctx: &mut RenderContext) -> Result<Value, TemplateError> {
        let mut current: Option<&Value> = None;
        let mut path_str = String::new();

        for (i, segment) in path.segments.iter().enumerate() {
            match segment {
                PathSegment::Field(name) => {
                    if i == 0 {
                        path_str = name.clone();
                        current = ctx.get(name);
                    } else {
                        path_str.push('.');
                        path_str.push_str(name);
                        current = current.and_then(|v| v.get(name));
                    }
                }
                PathSegment::Index(idx) => {
                    path_str.push_str(&format!("[{}]", idx));
                    current = current.and_then(|v| v.get_index(*idx));
                }
            }

            if current.is_none() {
                return match ctx.missing_behavior {
                    MissingVariableBehavior::Strict => Err(TemplateError::MissingVariable {
                        name: path_str.clone(),
                        path: path_str,
                    }),
                    MissingVariableBehavior::Preserve => {
                        // Return a placeholder that will render as the original expression
                        Ok(Value::String(format!("{{{{ {} }}}}", path_str)))
                    }
                    MissingVariableBehavior::Empty => Ok(Value::String(String::new())),
                };
            }
        }

        Ok(current.cloned().unwrap_or(Value::Null))
    }

    fn evaluate_binary_op(
        &self,
        left: &Value,
        op: BinaryOperator,
        right: &Value,
    ) -> Result<Value, TemplateError> {
        match op {
            BinaryOperator::Add => self.numeric_op(left, right, |a, b| a + b, |a, b| a + b),
            BinaryOperator::Sub => self.numeric_op(left, right, |a, b| a - b, |a, b| a - b),
            BinaryOperator::Mul => self.numeric_op(left, right, |a, b| a * b, |a, b| a * b),
            BinaryOperator::Div => {
                // Division always produces float
                let l = self.to_float(left)?;
                let r = self.to_float(right)?;
                Ok(Value::Number(Number::Float(l / r)))
            }
            BinaryOperator::Mod => self.numeric_op(left, right, |a, b| a % b, |a, b| a % b),
            BinaryOperator::Eq => Ok(Value::Bool(self.values_equal(left, right))),
            BinaryOperator::Ne => Ok(Value::Bool(!self.values_equal(left, right))),
            BinaryOperator::Lt => self.compare_values(left, right, |ord| ord.is_lt()),
            BinaryOperator::Le => self.compare_values(left, right, |ord| ord.is_le()),
            BinaryOperator::Gt => self.compare_values(left, right, |ord| ord.is_gt()),
            BinaryOperator::Ge => self.compare_values(left, right, |ord| ord.is_ge()),
            BinaryOperator::And => Ok(Value::Bool(left.is_truthy() && right.is_truthy())),
            BinaryOperator::Or => Ok(Value::Bool(left.is_truthy() || right.is_truthy())),
            BinaryOperator::Concat => {
                let l = left.to_output_string();
                let r = right.to_output_string();
                Ok(Value::String(l + &r))
            }
        }
    }

    fn evaluate_unary_op(&self, op: UnaryOperator, value: &Value) -> Result<Value, TemplateError> {
        match op {
            UnaryOperator::Not => Ok(Value::Bool(!value.is_truthy())),
            UnaryOperator::Neg => match value {
                Value::Number(Number::Integer(i)) => Ok(Value::Number(Number::Integer(-i))),
                Value::Number(Number::Float(f)) => Ok(Value::Number(Number::Float(-f))),
                _ => Err(TemplateError::TypeError {
                    expected: "number".to_string(),
                    found: format!("{:?}", value),
                    context: "negation".to_string(),
                }),
            },
        }
    }

    fn numeric_op<I, F>(
        &self,
        left: &Value,
        right: &Value,
        int_op: I,
        float_op: F,
    ) -> Result<Value, TemplateError>
    where
        I: Fn(i64, i64) -> i64,
        F: Fn(f64, f64) -> f64,
    {
        match (left, right) {
            (Value::Number(Number::Integer(a)), Value::Number(Number::Integer(b))) => {
                Ok(Value::Number(Number::Integer(int_op(*a, *b))))
            }
            (Value::Number(Number::Float(a)), Value::Number(Number::Float(b))) => {
                Ok(Value::Number(Number::Float(float_op(*a, *b))))
            }
            (Value::Number(Number::Integer(a)), Value::Number(Number::Float(b))) => {
                Ok(Value::Number(Number::Float(float_op(*a as f64, *b))))
            }
            (Value::Number(Number::Float(a)), Value::Number(Number::Integer(b))) => {
                Ok(Value::Number(Number::Float(float_op(*a, *b as f64))))
            }
            _ => Err(TemplateError::TypeError {
                expected: "numbers".to_string(),
                found: format!("{:?} and {:?}", left, right),
                context: "arithmetic operation".to_string(),
            }),
        }
    }

    fn to_float(&self, value: &Value) -> Result<f64, TemplateError> {
        match value {
            Value::Number(Number::Integer(i)) => Ok(*i as f64),
            Value::Number(Number::Float(f)) => Ok(*f),
            _ => Err(TemplateError::TypeError {
                expected: "number".to_string(),
                found: format!("{:?}", value),
                context: "numeric conversion".to_string(),
            }),
        }
    }

    fn values_equal(&self, left: &Value, right: &Value) -> bool {
        match (left, right) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Number(Number::Integer(a)), Value::Number(Number::Integer(b))) => a == b,
            (Value::Number(Number::Float(a)), Value::Number(Number::Float(b))) => (a - b).abs() < f64::EPSILON,
            (Value::Number(Number::Integer(a)), Value::Number(Number::Float(b))) => (*a as f64 - b).abs() < f64::EPSILON,
            (Value::Number(Number::Float(a)), Value::Number(Number::Integer(b))) => (a - *b as f64).abs() < f64::EPSILON,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Array(a), Value::Array(b)) => a == b,
            (Value::Object(a), Value::Object(b)) => a == b,
            _ => false,
        }
    }

    fn compare_values<F>(&self, left: &Value, right: &Value, cmp: F) -> Result<Value, TemplateError>
    where
        F: Fn(std::cmp::Ordering) -> bool,
    {
        let ordering = match (left, right) {
            (Value::Number(Number::Integer(a)), Value::Number(Number::Integer(b))) => a.cmp(b),
            (Value::Number(Number::Float(a)), Value::Number(Number::Float(b))) => {
                a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
            }
            (Value::Number(Number::Integer(a)), Value::Number(Number::Float(b))) => {
                (*a as f64).partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
            }
            (Value::Number(Number::Float(a)), Value::Number(Number::Integer(b))) => {
                a.partial_cmp(&(*b as f64)).unwrap_or(std::cmp::Ordering::Equal)
            }
            (Value::String(a), Value::String(b)) => a.cmp(b),
            _ => {
                return Err(TemplateError::TypeError {
                    expected: "comparable values".to_string(),
                    found: format!("{:?} and {:?}", left, right),
                    context: "comparison".to_string(),
                });
            }
        };

        Ok(Value::Bool(cmp(ordering)))
    }

    fn escape_output(&self, text: &str, format: RenderFormat) -> String {
        match format {
            RenderFormat::Html => escape_html(text),
            RenderFormat::Xml => escape_xml(text),
            RenderFormat::Docx => text.to_string(), // No auto-escaping for DOCX
        }
    }
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

/// Escape HTML entities
pub fn escape_html(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '&' => result.push_str("&amp;"),
            '"' => result.push_str("&quot;"),
            '\'' => result.push_str("&#39;"),
            _ => result.push(c),
        }
    }
    result
}

/// Escape XML entities
pub fn escape_xml(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '&' => result.push_str("&amp;"),
            '"' => result.push_str("&quot;"),
            '\'' => result.push_str("&apos;"),
            _ => result.push(c),
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::Parser;

    fn render(template: &str, data: serde_json::Value) -> Result<String, TemplateError> {
        let mut parser = Parser::new(template);
        let ast = parser.parse()?;
        let mut ctx = RenderContext::new(Value::from(data)).with_auto_escape(false);
        Renderer::new().render(&ast, &mut ctx)
    }

    #[test]
    fn render_text_only() {
        let result = render("Hello World", serde_json::json!({})).unwrap();
        assert_eq!(result, "Hello World");
    }

    #[test]
    fn render_simple_variable() {
        let result = render("{{ name }}", serde_json::json!({"name": "World"})).unwrap();
        assert_eq!(result, "World");
    }

    #[test]
    fn render_multiple_variables() {
        let result = render(
            "{{ greeting }}, {{ name }}!",
            serde_json::json!({"greeting": "Hello", "name": "World"}),
        )
        .unwrap();
        assert_eq!(result, "Hello, World!");
    }

    #[test]
    fn render_nested_access() {
        let result = render(
            "{{ user.name }}",
            serde_json::json!({"user": {"name": "Alice"}}),
        )
        .unwrap();
        assert_eq!(result, "Alice");
    }

    #[test]
    fn render_array_index() {
        let result = render(
            "{{ items[0] }}",
            serde_json::json!({"items": ["first", "second"]}),
        )
        .unwrap();
        assert_eq!(result, "first");
    }

    #[test]
    fn render_negative_index() {
        let result = render(
            "{{ items[-1] }}",
            serde_json::json!({"items": ["a", "b", "c"]}),
        )
        .unwrap();
        assert_eq!(result, "c");
    }

    #[test]
    fn render_for_loop() {
        let result = render(
            "{% for item in items %}{{ item }}{% endfor %}",
            serde_json::json!({"items": ["a", "b", "c"]}),
        )
        .unwrap();
        assert_eq!(result, "abc");
    }

    #[test]
    fn render_for_loop_index() {
        let result = render(
            "{% for item in items %}{{ loop.index }}:{{ item }} {% endfor %}",
            serde_json::json!({"items": ["a", "b"]}),
        )
        .unwrap();
        assert_eq!(result, "1:a 2:b ");
    }

    #[test]
    fn render_if_true() {
        let result = render(
            "{% if show %}visible{% endif %}",
            serde_json::json!({"show": true}),
        )
        .unwrap();
        assert_eq!(result, "visible");
    }

    #[test]
    fn render_if_false() {
        let result = render(
            "{% if show %}visible{% endif %}",
            serde_json::json!({"show": false}),
        )
        .unwrap();
        assert_eq!(result, "");
    }

    #[test]
    fn render_if_else() {
        let result = render(
            "{% if show %}yes{% else %}no{% endif %}",
            serde_json::json!({"show": false}),
        )
        .unwrap();
        assert_eq!(result, "no");
    }

    #[test]
    fn render_arithmetic() {
        let result = render("{{ a + b }}", serde_json::json!({"a": 1, "b": 2})).unwrap();
        assert_eq!(result, "3");
    }

    #[test]
    fn render_comparison() {
        let result = render(
            "{% if x > 5 %}big{% else %}small{% endif %}",
            serde_json::json!({"x": 10}),
        )
        .unwrap();
        assert_eq!(result, "big");
    }

    #[test]
    fn render_logical() {
        let result = render(
            "{% if a and b %}both{% endif %}",
            serde_json::json!({"a": true, "b": true}),
        )
        .unwrap();
        assert_eq!(result, "both");
    }

    #[test]
    fn render_concat() {
        let result = render(
            "{{ first ~ ' ' ~ last }}",
            serde_json::json!({"first": "John", "last": "Doe"}),
        )
        .unwrap();
        assert_eq!(result, "John Doe");
    }

    #[test]
    fn render_ternary() {
        let result = render(
            "{{ 'yes' if active else 'no' }}",
            serde_json::json!({"active": true}),
        )
        .unwrap();
        assert_eq!(result, "yes");
    }

    #[test]
    fn render_missing_variable_strict() {
        let result = render("{{ missing }}", serde_json::json!({}));
        assert!(result.is_err());
    }

    #[test]
    fn test_escape_html() {
        assert_eq!(escape_html("<script>"), "&lt;script&gt;");
        assert_eq!(escape_html("a & b"), "a &amp; b");
        assert_eq!(escape_html("\"quotes\""), "&quot;quotes&quot;");
    }
}
