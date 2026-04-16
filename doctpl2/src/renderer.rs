//! Template renderer - evaluates AST with data.

use indexmap::IndexMap;

use crate::ast::*;
use crate::error::{Result, TemplateError};
use crate::filters::FilterRegistry;
use crate::value::{Number, Value};

/// Configuration for rendering behavior
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MissingVariableBehavior {
    /// Return an error on missing variables
    #[default]
    Strict,
    /// Preserve the original placeholder
    Preserve,
    /// Replace with empty string
    Empty,
}

/// Rendering context holding data and configuration
pub struct RenderContext {
    /// The root data value
    data: Value,
    /// Stack of local scopes (for loop variables)
    scopes: Vec<IndexMap<String, Value>>,
    /// Missing variable behavior
    pub missing_behavior: MissingVariableBehavior,
    /// Whether to auto-escape output
    pub auto_escape: bool,
}

impl RenderContext {
    /// Create a new render context
    pub fn new(data: Value) -> Self {
        Self {
            data,
            scopes: vec![IndexMap::new()],
            missing_behavior: MissingVariableBehavior::Strict,
            auto_escape: true,
        }
    }

    /// Look up a variable by name
    pub fn get_variable(&self, name: &str) -> Option<&Value> {
        // Check local scopes first (most recent first)
        for scope in self.scopes.iter().rev() {
            if let Some(value) = scope.get(name) {
                return Some(value);
            }
        }

        // Check root data
        self.data.get_path(name)
    }

    /// Push a new scope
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
    pub fn set_variable(&mut self, name: String, value: Value) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, value);
        }
    }
}

/// Render a template AST to a string
pub fn render(ast: &TemplateAst, context: &mut RenderContext) -> Result<String> {
    let mut output = String::new();

    for (i, node) in ast.nodes.iter().enumerate() {
        let rendered = render_node(node, context)?;

        // Handle whitespace stripping
        let should_strip_before = match node {
            Node::Output { strip_before, .. } => *strip_before,
            Node::ForLoop { strip_before, .. } => *strip_before,
            Node::Conditional { strip_before, .. } => *strip_before,
            _ => false,
        };

        if should_strip_before && !output.is_empty() {
            // Strip trailing whitespace from previous output
            output = output.trim_end().to_string();
        }

        let prev_strip_after = if i > 0 {
            match &ast.nodes[i - 1] {
                Node::Output { strip_after, .. } => *strip_after,
                Node::ForLoop { strip_after, .. } => *strip_after,
                Node::Conditional { strip_after, .. } => *strip_after,
                _ => false,
            }
        } else {
            false
        };

        let text_to_add = if prev_strip_after {
            rendered.trim_start().to_string()
        } else {
            rendered
        };

        output.push_str(&text_to_add);
    }

    Ok(output)
}

/// Render a single node
fn render_node(node: &Node, context: &mut RenderContext) -> Result<String> {
    match node {
        Node::Text(text) => Ok(text.clone()),

        Node::Comment(_) => Ok(String::new()), // Comments are stripped

        Node::Output { expr, .. } => {
            let value = evaluate_expression(expr, context)?;
            let output = value.to_output_string();

            // Apply auto-escaping if enabled
            if context.auto_escape {
                Ok(escape_html(&output))
            } else {
                Ok(output)
            }
        }

        Node::ForLoop {
            variable,
            key_variable,
            iterable,
            body,
            strip_after_open,
            strip_before_close,
            ..
        } => {
            let iterable_value = evaluate_expression(iterable, context)?;
            let mut output = String::new();

            match iterable_value {
                Value::Array(items) => {
                    let length = items.len();

                    for (index, item) in items.into_iter().enumerate() {
                        context.push_scope();

                        // Set loop variables
                        context.set_variable(variable.clone(), item);
                        context.set_variable("loop".to_string(), create_loop_object(index, length));

                        // Render body
                        let body_output = render_nodes(body, context, *strip_after_open, *strip_before_close)?;
                        output.push_str(&body_output);

                        context.pop_scope();
                    }
                }
                Value::Object(obj) => {
                    let length = obj.len();

                    for (index, (key, value)) in obj.into_iter().enumerate() {
                        context.push_scope();

                        // Set loop variables
                        if let Some(key_var) = key_variable {
                            context.set_variable(key_var.clone(), Value::String(key));
                        }
                        context.set_variable(variable.clone(), value);
                        context.set_variable("loop".to_string(), create_loop_object(index, length));

                        // Render body
                        let body_output = render_nodes(body, context, *strip_after_open, *strip_before_close)?;
                        output.push_str(&body_output);

                        context.pop_scope();
                    }
                }
                _ => {
                    return Err(TemplateError::type_error(
                        "array or object",
                        iterable_value.type_name(),
                        "for loop",
                    ));
                }
            }

            Ok(output)
        }

        Node::Conditional {
            condition,
            then_branch,
            elif_branches,
            else_branch,
            strip_after_open,
            ..
        } => {
            let condition_value = evaluate_expression(condition, context)?;

            if condition_value.is_truthy() {
                return render_nodes(then_branch, context, *strip_after_open, false);
            }

            for (elif_condition, elif_body) in elif_branches {
                let elif_value = evaluate_expression(elif_condition, context)?;
                if elif_value.is_truthy() {
                    return render_nodes(elif_body, context, false, false);
                }
            }

            if let Some(else_body) = else_branch {
                return render_nodes(else_body, context, false, false);
            }

            Ok(String::new())
        }
    }
}

/// Render a list of nodes
fn render_nodes(
    nodes: &[Node],
    context: &mut RenderContext,
    strip_start: bool,
    strip_end: bool,
) -> Result<String> {
    let mut output = String::new();

    for (i, node) in nodes.iter().enumerate() {
        let rendered = render_node(node, context)?;

        // Strip start whitespace from first node if needed
        let text_to_add = if i == 0 && strip_start {
            rendered.trim_start().to_string()
        } else {
            rendered
        };

        output.push_str(&text_to_add);
    }

    // Strip end whitespace if needed
    if strip_end {
        output = output.trim_end().to_string();
    }

    Ok(output)
}

/// Evaluate an expression
fn evaluate_expression(expr: &Expression, context: &mut RenderContext) -> Result<Value> {
    match expr {
        Expression::Literal(value) => Ok(value.clone()),

        Expression::Variable(path) => {
            // Handle special loop variables
            if let Some(PathSegment::Field(name)) = path.segments.first() {
                if name == "loop" && path.segments.len() > 1 {
                    // Access loop object property
                    if let Some(loop_obj) = context.get_variable("loop") {
                        let rest_path = path.segments[1..]
                            .iter()
                            .map(|s| match s {
                                PathSegment::Field(f) => f.clone(),
                                PathSegment::Index(i) => i.to_string(),
                            })
                            .collect::<Vec<_>>()
                            .join(".");
                        if let Some(value) = loop_obj.get_path(&rest_path) {
                            return Ok(value.clone());
                        }
                    }
                }

                // First check if the first segment exists in scope
                if let Some(value) = context.get_variable(name) {
                    // Navigate the rest of the path
                    if path.segments.len() == 1 {
                        return Ok(value.clone());
                    }

                    let rest_path = path_to_string(&path.segments[1..]);
                    if let Some(nested) = value.get_path(&rest_path) {
                        return Ok(nested.clone());
                    }
                }
            }

            // Try full path from root data
            let full_path = path.to_path_string();
            if let Some(value) = context.data.get_path(&full_path) {
                return Ok(value.clone());
            }

            // Handle missing variable according to behavior
            match context.missing_behavior {
                MissingVariableBehavior::Strict => {
                    Err(TemplateError::missing_variable(
                        path.segments.first()
                            .map(|s| match s {
                                PathSegment::Field(f) => f.clone(),
                                PathSegment::Index(i) => i.to_string(),
                            })
                            .unwrap_or_default(),
                        full_path,
                    ))
                }
                MissingVariableBehavior::Preserve => {
                    Ok(Value::String(format!("{{{{ {} }}}}", full_path)))
                }
                MissingVariableBehavior::Empty => Ok(Value::String(String::new())),
            }
        }

        Expression::BinaryOp { left, op, right } => {
            let left_value = evaluate_expression(left, context)?;
            let right_value = evaluate_expression(right, context)?;
            evaluate_binary_op(&left_value, *op, &right_value)
        }

        Expression::UnaryOp { op, operand } => {
            let operand_value = evaluate_expression(operand, context)?;
            evaluate_unary_op(*op, &operand_value)
        }

        Expression::Ternary {
            condition,
            then_expr,
            else_expr,
        } => {
            let condition_value = evaluate_expression(condition, context)?;
            if condition_value.is_truthy() {
                evaluate_expression(then_expr, context)
            } else {
                evaluate_expression(else_expr, context)
            }
        }

        Expression::Filter { value, filter } => {
            let input_value = evaluate_expression(value, context)?;

            // Check for raw filter - skip escaping
            if filter.name == "raw" {
                // Temporarily disable auto-escape for the value
                return Ok(input_value);
            }

            let args: Vec<Value> = filter
                .args
                .iter()
                .map(|arg| evaluate_expression(arg, context))
                .collect::<Result<_>>()?;

            FilterRegistry::apply(&filter.name, input_value, args)
        }

        Expression::Grouped(inner) => evaluate_expression(inner, context),
    }
}

/// Evaluate a binary operation
fn evaluate_binary_op(left: &Value, op: BinaryOperator, right: &Value) -> Result<Value> {
    match op {
        // Arithmetic
        BinaryOperator::Add => {
            let l = value_to_number(left)?;
            let r = value_to_number(right)?;
            Ok(add_numbers(l, r))
        }
        BinaryOperator::Sub => {
            let l = value_to_number(left)?;
            let r = value_to_number(right)?;
            Ok(sub_numbers(l, r))
        }
        BinaryOperator::Mul => {
            let l = value_to_number(left)?;
            let r = value_to_number(right)?;
            Ok(mul_numbers(l, r))
        }
        BinaryOperator::Div => {
            let l = value_to_number(left)?;
            let r = value_to_number(right)?;
            if is_zero(&r) {
                return Err(TemplateError::DivisionByZero);
            }
            Ok(div_numbers(l, r))
        }
        BinaryOperator::Mod => {
            let l = value_to_number(left)?;
            let r = value_to_number(right)?;
            if is_zero(&r) {
                return Err(TemplateError::DivisionByZero);
            }
            Ok(mod_numbers(l, r))
        }

        // Comparison
        BinaryOperator::Eq => Ok(Value::Bool(values_equal(left, right))),
        BinaryOperator::Ne => Ok(Value::Bool(!values_equal(left, right))),
        BinaryOperator::Lt => Ok(Value::Bool(compare_values(left, right) < 0)),
        BinaryOperator::Le => Ok(Value::Bool(compare_values(left, right) <= 0)),
        BinaryOperator::Gt => Ok(Value::Bool(compare_values(left, right) > 0)),
        BinaryOperator::Ge => Ok(Value::Bool(compare_values(left, right) >= 0)),

        // Logical
        BinaryOperator::And => Ok(Value::Bool(left.is_truthy() && right.is_truthy())),
        BinaryOperator::Or => Ok(Value::Bool(left.is_truthy() || right.is_truthy())),

        // String concatenation
        BinaryOperator::Concat => {
            let l = left.to_output_string();
            let r = right.to_output_string();
            Ok(Value::String(format!("{}{}", l, r)))
        }
    }
}

/// Evaluate a unary operation
fn evaluate_unary_op(op: UnaryOperator, operand: &Value) -> Result<Value> {
    match op {
        UnaryOperator::Not => Ok(Value::Bool(!operand.is_truthy())),
        UnaryOperator::Neg => {
            match operand {
                Value::Number(Number::Integer(i)) => Ok(Value::Number(Number::Integer(-i))),
                Value::Number(Number::Float(f)) => Ok(Value::Number(Number::Float(-f))),
                _ => Err(TemplateError::type_error("number", operand.type_name(), "negation")),
            }
        }
    }
}

/// Convert value to number for arithmetic
fn value_to_number(value: &Value) -> Result<Value> {
    match value {
        Value::Number(_) => Ok(value.clone()),
        Value::String(s) => {
            if let Ok(i) = s.parse::<i64>() {
                Ok(Value::Number(Number::Integer(i)))
            } else if let Ok(f) = s.parse::<f64>() {
                Ok(Value::Number(Number::Float(f)))
            } else {
                Err(TemplateError::type_error("number", "string", "arithmetic"))
            }
        }
        _ => Err(TemplateError::type_error("number", value.type_name(), "arithmetic")),
    }
}

/// Check if a number value is zero
fn is_zero(value: &Value) -> bool {
    match value {
        Value::Number(Number::Integer(i)) => *i == 0,
        Value::Number(Number::Float(f)) => *f == 0.0,
        _ => false,
    }
}

/// Add two numbers
fn add_numbers(left: Value, right: Value) -> Value {
    match (&left, &right) {
        (Value::Number(Number::Integer(l)), Value::Number(Number::Integer(r))) => {
            Value::Number(Number::Integer(l + r))
        }
        _ => {
            let l = left.as_f64().unwrap_or(0.0);
            let r = right.as_f64().unwrap_or(0.0);
            Value::Number(Number::Float(l + r))
        }
    }
}

/// Subtract two numbers
fn sub_numbers(left: Value, right: Value) -> Value {
    match (&left, &right) {
        (Value::Number(Number::Integer(l)), Value::Number(Number::Integer(r))) => {
            Value::Number(Number::Integer(l - r))
        }
        _ => {
            let l = left.as_f64().unwrap_or(0.0);
            let r = right.as_f64().unwrap_or(0.0);
            Value::Number(Number::Float(l - r))
        }
    }
}

/// Multiply two numbers
fn mul_numbers(left: Value, right: Value) -> Value {
    match (&left, &right) {
        (Value::Number(Number::Integer(l)), Value::Number(Number::Integer(r))) => {
            Value::Number(Number::Integer(l * r))
        }
        _ => {
            let l = left.as_f64().unwrap_or(0.0);
            let r = right.as_f64().unwrap_or(0.0);
            Value::Number(Number::Float(l * r))
        }
    }
}

/// Divide two numbers
fn div_numbers(left: Value, right: Value) -> Value {
    let l = left.as_f64().unwrap_or(0.0);
    let r = right.as_f64().unwrap_or(1.0);
    Value::Number(Number::Float(l / r))
}

/// Modulo two numbers
fn mod_numbers(left: Value, right: Value) -> Value {
    match (&left, &right) {
        (Value::Number(Number::Integer(l)), Value::Number(Number::Integer(r))) => {
            Value::Number(Number::Integer(l % r))
        }
        _ => {
            let l = left.as_f64().unwrap_or(0.0);
            let r = right.as_f64().unwrap_or(1.0);
            Value::Number(Number::Float(l % r))
        }
    }
}

/// Check if two values are equal
fn values_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(l), Value::Bool(r)) => l == r,
        (Value::Number(nl), Value::Number(nr)) => {
            let l = match nl {
                Number::Integer(i) => *i as f64,
                Number::Float(f) => *f,
            };
            let r = match nr {
                Number::Integer(i) => *i as f64,
                Number::Float(f) => *f,
            };
            (l - r).abs() < f64::EPSILON
        }
        (Value::String(l), Value::String(r)) => l == r,
        (Value::Array(l), Value::Array(r)) => {
            l.len() == r.len() && l.iter().zip(r.iter()).all(|(a, b)| values_equal(a, b))
        }
        _ => false,
    }
}

/// Compare two values (-1, 0, 1)
fn compare_values(left: &Value, right: &Value) -> i32 {
    match (left, right) {
        (Value::Number(nl), Value::Number(nr)) => {
            let l = match nl {
                Number::Integer(i) => *i as f64,
                Number::Float(f) => *f,
            };
            let r = match nr {
                Number::Integer(i) => *i as f64,
                Number::Float(f) => *f,
            };
            if l < r { -1 } else if l > r { 1 } else { 0 }
        }
        (Value::String(l), Value::String(r)) => l.cmp(r) as i32,
        _ => 0,
    }
}

/// Create a loop object with metadata
fn create_loop_object(index: usize, length: usize) -> Value {
    let mut obj = IndexMap::new();
    obj.insert("index".to_string(), Value::Number(Number::Integer((index + 1) as i64)));
    obj.insert("index0".to_string(), Value::Number(Number::Integer(index as i64)));
    obj.insert("first".to_string(), Value::Bool(index == 0));
    obj.insert("last".to_string(), Value::Bool(index == length - 1));
    obj.insert("length".to_string(), Value::Number(Number::Integer(length as i64)));
    Value::Object(obj)
}

/// Convert path segments to string
fn path_to_string(segments: &[PathSegment]) -> String {
    let mut result = String::new();
    for (i, segment) in segments.iter().enumerate() {
        match segment {
            PathSegment::Field(name) => {
                if i > 0 {
                    result.push('.');
                }
                result.push_str(name);
            }
            PathSegment::Index(idx) => {
                result.push('[');
                result.push_str(&idx.to_string());
                result.push(']');
            }
        }
    }
    result
}

/// Escape HTML entities
fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;
    use serde_json::json;

    fn render_template(template: &str, data: serde_json::Value) -> Result<String> {
        let ast = parse(template)?;
        let mut context = RenderContext::new(data.into());
        context.auto_escape = false; // Disable for most tests
        render(&ast, &mut context)
    }

    #[test]
    fn test_render_text_only() {
        let result = render_template("Hello World", json!({})).unwrap();
        assert_eq!(result, "Hello World");
    }

    #[test]
    fn test_render_simple_variable() {
        let result = render_template("Hello, {{ name }}!", json!({"name": "World"})).unwrap();
        assert_eq!(result, "Hello, World!");
    }

    #[test]
    fn test_render_nested_variable() {
        let result = render_template(
            "{{ user.profile.name }}",
            json!({"user": {"profile": {"name": "Alice"}}}),
        )
        .unwrap();
        assert_eq!(result, "Alice");
    }

    #[test]
    fn test_render_array_index() {
        let result = render_template(
            "{{ items[0] }} and {{ items[1] }}",
            json!({"items": ["first", "second"]}),
        )
        .unwrap();
        assert_eq!(result, "first and second");
    }

    #[test]
    fn test_render_negative_index() {
        let result = render_template(
            "Last: {{ items[-1] }}",
            json!({"items": ["a", "b", "c"]}),
        )
        .unwrap();
        assert_eq!(result, "Last: c");
    }

    #[test]
    fn test_render_for_loop() {
        let result = render_template(
            "{% for item in items %}{{ item }}{% endfor %}",
            json!({"items": ["a", "b", "c"]}),
        )
        .unwrap();
        assert_eq!(result, "abc");
    }

    #[test]
    fn test_render_for_loop_index() {
        let result = render_template(
            "{% for item in items %}{{ loop.index }}:{{ item }} {% endfor %}",
            json!({"items": ["a", "b"]}),
        )
        .unwrap();
        assert_eq!(result, "1:a 2:b ");
    }

    #[test]
    fn test_render_for_loop_first_last() {
        let result = render_template(
            "{% for item in items %}{% if loop.first %}[{% endif %}{{ item }}{% if loop.last %}]{% endif %}{% endfor %}",
            json!({"items": ["a", "b", "c"]}),
        )
        .unwrap();
        assert_eq!(result, "[abc]");
    }

    #[test]
    fn test_render_nested_for_loops() {
        let result = render_template(
            "{% for row in matrix %}{% for cell in row %}{{ cell }}{% endfor %};{% endfor %}",
            json!({"matrix": [[1, 2], [3, 4]]}),
        )
        .unwrap();
        assert_eq!(result, "12;34;");
    }

    #[test]
    fn test_render_for_loop_object() {
        let result = render_template(
            "{% for key, value in obj %}{{ key }}={{ value }} {% endfor %}",
            json!({"obj": {"a": 1, "b": 2}}),
        )
        .unwrap();
        assert!(result.contains("a=1"));
        assert!(result.contains("b=2"));
    }

    #[test]
    fn test_render_for_loop_empty() {
        let result = render_template(
            "{% for item in items %}{{ item }}{% endfor %}",
            json!({"items": []}),
        )
        .unwrap();
        assert_eq!(result, "");
    }

    #[test]
    fn test_render_if_true() {
        let result = render_template(
            "{% if show %}visible{% endif %}",
            json!({"show": true}),
        )
        .unwrap();
        assert_eq!(result, "visible");
    }

    #[test]
    fn test_render_if_false() {
        let result = render_template(
            "{% if show %}visible{% endif %}",
            json!({"show": false}),
        )
        .unwrap();
        assert_eq!(result, "");
    }

    #[test]
    fn test_render_if_else() {
        let result = render_template(
            "{% if show %}yes{% else %}no{% endif %}",
            json!({"show": false}),
        )
        .unwrap();
        assert_eq!(result, "no");
    }

    #[test]
    fn test_render_if_elif_else() {
        let template = "{% if x == 1 %}one{% elif x == 2 %}two{% else %}other{% endif %}";
        assert_eq!(render_template(template, json!({"x": 1})).unwrap(), "one");
        assert_eq!(render_template(template, json!({"x": 2})).unwrap(), "two");
        assert_eq!(render_template(template, json!({"x": 3})).unwrap(), "other");
    }

    #[test]
    fn test_render_comparisons() {
        assert_eq!(
            render_template("{% if x == 1 %}y{% endif %}", json!({"x": 1})).unwrap(),
            "y"
        );
        assert_eq!(
            render_template("{% if x != 1 %}y{% endif %}", json!({"x": 2})).unwrap(),
            "y"
        );
        assert_eq!(
            render_template("{% if x > 1 %}y{% endif %}", json!({"x": 2})).unwrap(),
            "y"
        );
        assert_eq!(
            render_template("{% if x >= 1 %}y{% endif %}", json!({"x": 1})).unwrap(),
            "y"
        );
        assert_eq!(
            render_template("{% if x < 1 %}y{% endif %}", json!({"x": 0})).unwrap(),
            "y"
        );
        assert_eq!(
            render_template("{% if x <= 1 %}y{% endif %}", json!({"x": 1})).unwrap(),
            "y"
        );
    }

    #[test]
    fn test_render_logical_operators() {
        assert_eq!(
            render_template("{% if a and b %}y{% endif %}", json!({"a": true, "b": true})).unwrap(),
            "y"
        );
        assert_eq!(
            render_template("{% if a and b %}y{% endif %}", json!({"a": true, "b": false})).unwrap(),
            ""
        );
        assert_eq!(
            render_template("{% if a or b %}y{% endif %}", json!({"a": false, "b": true})).unwrap(),
            "y"
        );
        assert_eq!(
            render_template("{% if not a %}y{% endif %}", json!({"a": false})).unwrap(),
            "y"
        );
    }

    #[test]
    fn test_render_filter() {
        let result = render_template("{{ name | lower }}", json!({"name": "HELLO"})).unwrap();
        assert_eq!(result, "hello");
    }

    #[test]
    fn test_render_filter_chain() {
        let result = render_template(
            "{{ name | trim | lower | capitalize }}",
            json!({"name": "  HELLO WORLD  "}),
        )
        .unwrap();
        assert_eq!(result, "Hello world");
    }

    #[test]
    fn test_render_arithmetic() {
        assert_eq!(
            render_template("{{ a + b }}", json!({"a": 1, "b": 2})).unwrap(),
            "3"
        );
        assert_eq!(
            render_template("{{ a - b }}", json!({"a": 5, "b": 3})).unwrap(),
            "2"
        );
        assert_eq!(
            render_template("{{ a * b }}", json!({"a": 3, "b": 4})).unwrap(),
            "12"
        );
        assert_eq!(
            render_template("{{ a / b }}", json!({"a": 10, "b": 4})).unwrap(),
            "2.5"
        );
        assert_eq!(
            render_template("{{ a % b }}", json!({"a": 10, "b": 3})).unwrap(),
            "1"
        );
    }

    #[test]
    fn test_render_concat() {
        let result = render_template(
            "{{ first ~ ' ' ~ last }}",
            json!({"first": "John", "last": "Doe"}),
        )
        .unwrap();
        assert_eq!(result, "John Doe");
    }

    #[test]
    fn test_render_ternary() {
        let template = "{{ 'yes' if active else 'no' }}";
        assert_eq!(render_template(template, json!({"active": true})).unwrap(), "yes");
        assert_eq!(render_template(template, json!({"active": false})).unwrap(), "no");
    }

    #[test]
    fn test_render_comment_removed() {
        let result = render_template("Hello{# comment #} World", json!({})).unwrap();
        assert_eq!(result, "Hello World");
    }

    #[test]
    fn test_render_auto_escape() {
        let ast = parse("{{ content }}").unwrap();
        let mut context = RenderContext::new(json!({"content": "<script>alert('xss')</script>"}).into());
        context.auto_escape = true;
        let result = render(&ast, &mut context).unwrap();
        assert_eq!(result, "&lt;script&gt;alert(&#39;xss&#39;)&lt;/script&gt;");
    }

    #[test]
    fn test_render_missing_variable_strict() {
        let ast = parse("{{ missing }}").unwrap();
        let mut context = RenderContext::new(json!({}).into());
        context.missing_behavior = MissingVariableBehavior::Strict;
        let result = render(&ast, &mut context);
        assert!(result.is_err());
    }

    #[test]
    fn test_render_missing_variable_preserve() {
        let ast = parse("{{ missing }}").unwrap();
        let mut context = RenderContext::new(json!({}).into());
        context.missing_behavior = MissingVariableBehavior::Preserve;
        context.auto_escape = false;
        let result = render(&ast, &mut context).unwrap();
        assert_eq!(result, "{{ missing }}");
    }

    #[test]
    fn test_render_missing_variable_empty() {
        let ast = parse("{{ missing }}").unwrap();
        let mut context = RenderContext::new(json!({}).into());
        context.missing_behavior = MissingVariableBehavior::Empty;
        let result = render(&ast, &mut context).unwrap();
        assert_eq!(result, "");
    }
}
