//! AST node definitions for the template engine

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
        strip_before: bool,
        strip_after: bool,
    },

    /// For loop {% for x in y %}...{% endfor %}
    ForLoop {
        variable: String,
        key_variable: Option<String>,
        iterable: Expression,
        body: Vec<Node>,
        strip_before: bool,
        strip_after: bool,
    },

    /// Conditional {% if %}...{% elif %}...{% else %}...{% endif %}
    Conditional {
        condition: Expression,
        then_branch: Vec<Node>,
        elif_branches: Vec<(Expression, Vec<Node>)>,
        else_branch: Option<Vec<Node>>,
        strip_before: bool,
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

    pub fn simple(name: &str) -> Self {
        Self {
            segments: vec![PathSegment::Field(name.to_string())],
        }
    }
}

/// Segment of a variable path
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
    pub fn new(name: &str, args: Vec<Expression>) -> Self {
        Self {
            name: name.to_string(),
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

/// Unary operators
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOperator {
    Not,
    Neg,
}
