//! Abstract Syntax Tree definitions for templates.

use crate::value::Value;

/// Root of template AST
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateAst {
    pub nodes: Vec<Node>,
}

impl TemplateAst {
    pub fn new(nodes: Vec<Node>) -> Self {
        Self { nodes }
    }
}

/// AST node
#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    /// Raw text (not inside delimiters)
    Text(String),

    /// Comment {# ... #} - removed from output
    Comment(String),

    /// Expression output {{ ... }}
    Output {
        expr: Expression,
        /// Whether to strip whitespace before
        strip_before: bool,
        /// Whether to strip whitespace after
        strip_after: bool,
    },

    /// For loop {% for x in y %}...{% endfor %}
    ForLoop {
        /// Loop variable name
        variable: String,
        /// Optional key variable for {% for k, v in obj %}
        key_variable: Option<String>,
        /// Expression to iterate
        iterable: Expression,
        /// Loop body
        body: Vec<Node>,
        /// Whether to strip whitespace before opening tag
        strip_before: bool,
        /// Whether to strip whitespace after opening tag
        strip_after_open: bool,
        /// Whether to strip whitespace before closing tag
        strip_before_close: bool,
        /// Whether to strip whitespace after closing tag
        strip_after: bool,
    },

    /// Conditional {% if %}...{% elif %}...{% else %}...{% endif %}
    Conditional {
        condition: Expression,
        then_branch: Vec<Node>,
        elif_branches: Vec<(Expression, Vec<Node>)>,
        else_branch: Option<Vec<Node>>,
        /// Whether to strip whitespace before opening tag
        strip_before: bool,
        /// Whether to strip whitespace after opening tag
        strip_after_open: bool,
        /// Whether to strip whitespace after closing tag
        strip_after: bool,
    },
}

/// Expression (evaluates to a value)
#[derive(Debug, Clone, PartialEq)]
pub enum Expression {
    /// Literal value
    Literal(Value),

    /// Variable reference: name, user.email, items[0].price
    Variable(VariablePath),

    /// Binary operation: a + b, x == y
    BinaryOp {
        left: Box<Expression>,
        op: BinaryOperator,
        right: Box<Expression>,
    },

    /// Unary operation: not x, -y
    UnaryOp {
        op: UnaryOperator,
        operand: Box<Expression>,
    },

    /// Ternary: value if condition else other
    Ternary {
        condition: Box<Expression>,
        then_expr: Box<Expression>,
        else_expr: Box<Expression>,
    },

    /// Filter application: value | filter(args)
    Filter {
        value: Box<Expression>,
        filter: FilterCall,
    },

    /// Parenthesized expression (for grouping)
    Grouped(Box<Expression>),
}

/// Path to a variable: user.address.city or items[0].name
#[derive(Debug, Clone, PartialEq)]
pub struct VariablePath {
    pub segments: Vec<PathSegment>,
}

impl VariablePath {
    pub fn new(segments: Vec<PathSegment>) -> Self {
        Self { segments }
    }

    pub fn simple(name: impl Into<String>) -> Self {
        Self {
            segments: vec![PathSegment::Field(name.into())],
        }
    }

    /// Convert path to string representation
    pub fn to_path_string(&self) -> String {
        let mut result = String::new();
        for (i, segment) in self.segments.iter().enumerate() {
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
}

#[derive(Debug, Clone, PartialEq)]
pub enum PathSegment {
    /// .field_name
    Field(String),
    /// [0] or [-1]
    Index(i64),
}

/// Filter invocation
#[derive(Debug, Clone, PartialEq)]
pub struct FilterCall {
    pub name: String,
    pub args: Vec<Expression>,
}

impl FilterCall {
    pub fn new(name: impl Into<String>, args: Vec<Expression>) -> Self {
        Self {
            name: name.into(),
            args,
        }
    }
}

/// Binary operators
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOperator {
    // Arithmetic
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    // Comparison
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    // Logical
    And,
    Or,
    // String
    Concat,
}

impl BinaryOperator {
    /// Get the precedence of this operator (higher binds tighter)
    pub fn precedence(&self) -> u8 {
        match self {
            BinaryOperator::Or => 1,
            BinaryOperator::And => 2,
            BinaryOperator::Eq | BinaryOperator::Ne => 3,
            BinaryOperator::Lt | BinaryOperator::Le | BinaryOperator::Gt | BinaryOperator::Ge => 4,
            BinaryOperator::Concat => 5,
            BinaryOperator::Add | BinaryOperator::Sub => 6,
            BinaryOperator::Mul | BinaryOperator::Div | BinaryOperator::Mod => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOperator {
    Not,
    Neg,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_variable_path_simple() {
        let path = VariablePath::simple("name");
        assert_eq!(path.to_path_string(), "name");
    }

    #[test]
    fn test_variable_path_nested() {
        let path = VariablePath::new(vec![
            PathSegment::Field("user".to_string()),
            PathSegment::Field("profile".to_string()),
            PathSegment::Field("name".to_string()),
        ]);
        assert_eq!(path.to_path_string(), "user.profile.name");
    }

    #[test]
    fn test_variable_path_with_index() {
        let path = VariablePath::new(vec![
            PathSegment::Field("items".to_string()),
            PathSegment::Index(0),
            PathSegment::Field("name".to_string()),
        ]);
        assert_eq!(path.to_path_string(), "items[0].name");
    }

    #[test]
    fn test_operator_precedence() {
        assert!(BinaryOperator::Mul.precedence() > BinaryOperator::Add.precedence());
        assert!(BinaryOperator::And.precedence() > BinaryOperator::Or.precedence());
        assert!(BinaryOperator::Eq.precedence() > BinaryOperator::And.precedence());
    }
}
