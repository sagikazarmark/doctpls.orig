//! Parser for converting tokens into AST.

use crate::ast::*;
use crate::error::{Result, TemplateError};
use crate::lexer::{Lexer, SpannedToken, Token};
use crate::value::{Number, Value};

/// Parser state
pub struct Parser {
    tokens: Vec<SpannedToken>,
    position: usize,
}

impl Parser {
    /// Create a new parser from source code
    pub fn new(source: &str) -> Result<Self> {
        let mut lexer = Lexer::new(source);
        let tokens = lexer.tokenize()?;
        Ok(Self { tokens, position: 0 })
    }

    /// Parse the entire template
    pub fn parse(&mut self) -> Result<TemplateAst> {
        let nodes = self.parse_nodes(&[Token::Eof])?;
        Ok(TemplateAst::new(nodes))
    }

    /// Parse nodes until we hit one of the stop tokens
    fn parse_nodes(&mut self, stop_tokens: &[Token]) -> Result<Vec<Node>> {
        let mut nodes = Vec::new();

        loop {
            let token = self.peek();

            // Check for stop tokens
            if stop_tokens.iter().any(|t| token_matches(&token.token, t)) {
                break;
            }

            match &token.token {
                Token::Eof => break,
                Token::Text(text) => {
                    nodes.push(Node::Text(text.clone()));
                    self.advance();
                }
                Token::Comment(_) => {
                    // Comments are stripped from output, but we include them in AST for completeness
                    if let Token::Comment(content) = &self.advance().token {
                        nodes.push(Node::Comment(content.clone()));
                    }
                }
                Token::ExprStart { strip } => {
                    let strip_before = *strip;
                    self.advance();
                    let expr = self.parse_expression()?;
                    let end = self.expect_expr_end()?;
                    let strip_after = matches!(end.token, Token::ExprEnd { strip: true });
                    nodes.push(Node::Output {
                        expr,
                        strip_before,
                        strip_after,
                    });
                }
                Token::CtrlStart { .. } => {
                    // Peek ahead to see if this is a stop token
                    let next = self.peek_at(1);
                    if stop_tokens.iter().any(|t| token_matches(&next.token, t)) {
                        break;
                    }
                    let node = self.parse_control_statement()?;
                    nodes.push(node);
                }
                _ => {
                    return Err(TemplateError::UnexpectedToken {
                        token: format!("{:?}", token.token),
                        line: token.position.line,
                        column: token.position.column,
                    });
                }
            }
        }

        Ok(nodes)
    }

    /// Parse a control statement ({% ... %})
    fn parse_control_statement(&mut self) -> Result<Node> {
        let start = self.advance(); // consume CtrlStart
        let strip_before = matches!(start.token, Token::CtrlStart { strip: true });

        let keyword = self.peek();
        match &keyword.token {
            Token::For => self.parse_for_loop(strip_before),
            Token::If => self.parse_conditional(strip_before),
            _ => {
                Err(TemplateError::UnexpectedToken {
                    token: format!("{:?}", keyword.token),
                    line: keyword.position.line,
                    column: keyword.position.column,
                })
            }
        }
    }

    /// Parse a for loop
    fn parse_for_loop(&mut self, strip_before: bool) -> Result<Node> {
        self.advance(); // consume 'for'

        // Parse loop variable(s)
        let first_var = self.expect_ident()?;

        let (variable, key_variable) = if self.check(&Token::Comma) {
            self.advance(); // consume comma
            let second_var = self.expect_ident()?;
            (second_var, Some(first_var))
        } else {
            (first_var, None)
        };

        self.expect(&Token::In)?;

        let iterable = self.parse_expression()?;

        let end = self.expect_ctrl_end()?;
        let strip_after_open = matches!(end.token, Token::CtrlEnd { strip: true });

        // Parse loop body
        let body = self.parse_nodes(&[Token::EndFor])?;

        // Consume endfor
        let close_start = self.expect_ctrl_start()?;
        let strip_before_close = matches!(close_start.token, Token::CtrlStart { strip: true });
        self.expect(&Token::EndFor)?;
        let close_end = self.expect_ctrl_end()?;
        let strip_after = matches!(close_end.token, Token::CtrlEnd { strip: true });

        Ok(Node::ForLoop {
            variable,
            key_variable,
            iterable,
            body,
            strip_before,
            strip_after_open,
            strip_before_close,
            strip_after,
        })
    }

    /// Parse a conditional (if/elif/else/endif)
    fn parse_conditional(&mut self, strip_before: bool) -> Result<Node> {
        self.advance(); // consume 'if'

        let condition = self.parse_expression()?;

        let end = self.expect_ctrl_end()?;
        let strip_after_open = matches!(end.token, Token::CtrlEnd { strip: true });

        // Parse then branch
        let then_branch = self.parse_nodes(&[Token::Elif, Token::Else, Token::EndIf])?;

        // Parse elif branches
        let mut elif_branches = Vec::new();
        while self.check(&Token::CtrlStart { strip: false }) || self.check(&Token::CtrlStart { strip: true }) {
            let next = self.peek_at(1);
            if !matches!(next.token, Token::Elif) {
                break;
            }
            self.advance(); // consume CtrlStart
            self.advance(); // consume 'elif'

            let elif_condition = self.parse_expression()?;
            self.expect_ctrl_end()?;

            let elif_body = self.parse_nodes(&[Token::Elif, Token::Else, Token::EndIf])?;
            elif_branches.push((elif_condition, elif_body));
        }

        // Parse else branch
        let else_branch = if self.check(&Token::CtrlStart { strip: false }) || self.check(&Token::CtrlStart { strip: true }) {
            let next = self.peek_at(1);
            if matches!(next.token, Token::Else) {
                self.advance(); // consume CtrlStart
                self.advance(); // consume 'else'
                self.expect_ctrl_end()?;
                Some(self.parse_nodes(&[Token::EndIf])?)
            } else {
                None
            }
        } else {
            None
        };

        // Consume endif
        self.expect_ctrl_start()?;
        self.expect(&Token::EndIf)?;
        let close_end = self.expect_ctrl_end()?;
        let strip_after = matches!(close_end.token, Token::CtrlEnd { strip: true });

        Ok(Node::Conditional {
            condition,
            then_branch,
            elif_branches,
            else_branch,
            strip_before,
            strip_after_open,
            strip_after,
        })
    }

    /// Parse an expression
    fn parse_expression(&mut self) -> Result<Expression> {
        self.parse_ternary()
    }

    /// Parse ternary: value if condition else other
    fn parse_ternary(&mut self) -> Result<Expression> {
        let expr = self.parse_or()?;

        if self.check(&Token::If) {
            self.advance(); // consume 'if'
            let condition = self.parse_or()?;
            self.expect(&Token::Else)?;
            let else_expr = self.parse_ternary()?;

            return Ok(Expression::Ternary {
                condition: Box::new(condition),
                then_expr: Box::new(expr),
                else_expr: Box::new(else_expr),
            });
        }

        Ok(expr)
    }

    /// Parse or: expr or expr
    fn parse_or(&mut self) -> Result<Expression> {
        let mut left = self.parse_and()?;

        while self.check(&Token::Or) {
            self.advance();
            let right = self.parse_and()?;
            left = Expression::BinaryOp {
                left: Box::new(left),
                op: BinaryOperator::Or,
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    /// Parse and: expr and expr
    fn parse_and(&mut self) -> Result<Expression> {
        let mut left = self.parse_not()?;

        while self.check(&Token::And) {
            self.advance();
            let right = self.parse_not()?;
            left = Expression::BinaryOp {
                left: Box::new(left),
                op: BinaryOperator::And,
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    /// Parse not: not expr
    fn parse_not(&mut self) -> Result<Expression> {
        if self.check(&Token::Not) {
            self.advance();
            let operand = self.parse_not()?;
            return Ok(Expression::UnaryOp {
                op: UnaryOperator::Not,
                operand: Box::new(operand),
            });
        }

        self.parse_comparison()
    }

    /// Parse comparison: expr (==|!=|<|<=|>|>=) expr
    fn parse_comparison(&mut self) -> Result<Expression> {
        let mut left = self.parse_concat()?;

        loop {
            let op = match self.peek().token {
                Token::Eq => Some(BinaryOperator::Eq),
                Token::Ne => Some(BinaryOperator::Ne),
                Token::Lt => Some(BinaryOperator::Lt),
                Token::Le => Some(BinaryOperator::Le),
                Token::Gt => Some(BinaryOperator::Gt),
                Token::Ge => Some(BinaryOperator::Ge),
                _ => None,
            };

            if let Some(op) = op {
                self.advance();
                let right = self.parse_concat()?;
                left = Expression::BinaryOp {
                    left: Box::new(left),
                    op,
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }

        Ok(left)
    }

    /// Parse concatenation: expr ~ expr
    fn parse_concat(&mut self) -> Result<Expression> {
        let mut left = self.parse_additive()?;

        while self.check(&Token::Tilde) {
            self.advance();
            let right = self.parse_additive()?;
            left = Expression::BinaryOp {
                left: Box::new(left),
                op: BinaryOperator::Concat,
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    /// Parse additive: expr (+|-) expr
    fn parse_additive(&mut self) -> Result<Expression> {
        let mut left = self.parse_multiplicative()?;

        loop {
            let op = match self.peek().token {
                Token::Plus => Some(BinaryOperator::Add),
                Token::Minus => Some(BinaryOperator::Sub),
                _ => None,
            };

            if let Some(op) = op {
                self.advance();
                let right = self.parse_multiplicative()?;
                left = Expression::BinaryOp {
                    left: Box::new(left),
                    op,
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }

        Ok(left)
    }

    /// Parse multiplicative: expr (*|/|%) expr
    fn parse_multiplicative(&mut self) -> Result<Expression> {
        let mut left = self.parse_unary()?;

        loop {
            let op = match self.peek().token {
                Token::Star => Some(BinaryOperator::Mul),
                Token::Slash => Some(BinaryOperator::Div),
                Token::Percent => Some(BinaryOperator::Mod),
                _ => None,
            };

            if let Some(op) = op {
                self.advance();
                let right = self.parse_unary()?;
                left = Expression::BinaryOp {
                    left: Box::new(left),
                    op,
                    right: Box::new(right),
                };
            } else {
                break;
            }
        }

        Ok(left)
    }

    /// Parse unary: -expr
    fn parse_unary(&mut self) -> Result<Expression> {
        if self.check(&Token::Minus) {
            self.advance();
            let operand = self.parse_unary()?;
            return Ok(Expression::UnaryOp {
                op: UnaryOperator::Neg,
                operand: Box::new(operand),
            });
        }

        self.parse_filter()
    }

    /// Parse filter application: expr | filter(args)
    fn parse_filter(&mut self) -> Result<Expression> {
        let mut expr = self.parse_primary()?;

        while self.check(&Token::Pipe) {
            self.advance();
            let filter_name = self.expect_ident()?;

            let args = if self.check(&Token::LParen) {
                self.advance();
                let args = self.parse_argument_list()?;
                self.expect(&Token::RParen)?;
                args
            } else {
                Vec::new()
            };

            expr = Expression::Filter {
                value: Box::new(expr),
                filter: FilterCall::new(filter_name, args),
            };
        }

        Ok(expr)
    }

    /// Parse primary expression
    fn parse_primary(&mut self) -> Result<Expression> {
        let token = self.peek();

        match &token.token {
            Token::Integer(i) => {
                let value = *i;
                self.advance();
                Ok(Expression::Literal(Value::Number(Number::Integer(value))))
            }
            Token::Float(f) => {
                let value = *f;
                self.advance();
                Ok(Expression::Literal(Value::Number(Number::Float(value))))
            }
            Token::String(s) => {
                let value = s.clone();
                self.advance();
                Ok(Expression::Literal(Value::String(value)))
            }
            Token::True => {
                self.advance();
                Ok(Expression::Literal(Value::Bool(true)))
            }
            Token::False => {
                self.advance();
                Ok(Expression::Literal(Value::Bool(false)))
            }
            Token::Null => {
                self.advance();
                Ok(Expression::Literal(Value::Null))
            }
            Token::Ident(_) => {
                self.parse_variable()
            }
            Token::LParen => {
                self.advance();
                let expr = self.parse_expression()?;
                self.expect(&Token::RParen)?;
                Ok(Expression::Grouped(Box::new(expr)))
            }
            Token::LBracket => {
                self.parse_array_literal()
            }
            _ => {
                Err(TemplateError::UnexpectedToken {
                    token: format!("{:?}", token.token),
                    line: token.position.line,
                    column: token.position.column,
                })
            }
        }
    }

    /// Parse a variable path: name, user.email, items[0].name
    fn parse_variable(&mut self) -> Result<Expression> {
        let mut segments = Vec::new();

        // First segment must be an identifier
        let name = self.expect_ident()?;
        segments.push(PathSegment::Field(name));

        // Parse additional segments
        loop {
            if self.check(&Token::Dot) {
                self.advance();
                let field = self.expect_ident()?;
                segments.push(PathSegment::Field(field));
            } else if self.check(&Token::LBracket) {
                self.advance();

                // Parse index - can be positive or negative integer
                let is_negative = self.check(&Token::Minus);
                if is_negative {
                    self.advance();
                }

                let token = self.peek();
                let index = match &token.token {
                    Token::Integer(i) => {
                        let value = *i;
                        self.advance();
                        if is_negative { -value } else { value }
                    }
                    _ => {
                        return Err(TemplateError::UnexpectedToken {
                            token: format!("{:?}", token.token),
                            line: token.position.line,
                            column: token.position.column,
                        });
                    }
                };

                self.expect(&Token::RBracket)?;
                segments.push(PathSegment::Index(index));
            } else {
                break;
            }
        }

        Ok(Expression::Variable(VariablePath::new(segments)))
    }

    /// Parse an array literal: [a, b, c]
    fn parse_array_literal(&mut self) -> Result<Expression> {
        self.advance(); // consume '['

        let mut elements = Vec::new();

        if !self.check(&Token::RBracket) {
            elements.push(self.parse_expression()?);

            while self.check(&Token::Comma) {
                self.advance();
                if self.check(&Token::RBracket) {
                    break; // trailing comma
                }
                elements.push(self.parse_expression()?);
            }
        }

        self.expect(&Token::RBracket)?;

        Ok(Expression::Literal(Value::Array(
            elements.into_iter().map(|e| {
                // For now, we only support literal arrays
                match e {
                    Expression::Literal(v) => v,
                    _ => Value::Null, // Fallback for non-literals
                }
            }).collect()
        )))
    }

    /// Parse an argument list
    fn parse_argument_list(&mut self) -> Result<Vec<Expression>> {
        let mut args = Vec::new();

        if !self.check(&Token::RParen) {
            args.push(self.parse_expression()?);

            while self.check(&Token::Comma) {
                self.advance();
                if self.check(&Token::RParen) {
                    break; // trailing comma
                }
                args.push(self.parse_expression()?);
            }
        }

        Ok(args)
    }

    /// Peek at current token
    fn peek(&self) -> &SpannedToken {
        self.tokens.get(self.position).unwrap_or_else(|| {
            self.tokens.last().expect("tokens should not be empty")
        })
    }

    /// Peek at token at offset from current position
    fn peek_at(&self, offset: usize) -> &SpannedToken {
        self.tokens.get(self.position + offset).unwrap_or_else(|| {
            self.tokens.last().expect("tokens should not be empty")
        })
    }

    /// Advance to next token and return current
    fn advance(&mut self) -> &SpannedToken {
        if self.position < self.tokens.len() {
            self.position += 1;
        }
        self.tokens.get(self.position - 1).unwrap()
    }

    /// Check if current token matches
    fn check(&self, expected: &Token) -> bool {
        token_matches(&self.peek().token, expected)
    }

    /// Expect a specific token
    fn expect(&mut self, expected: &Token) -> Result<&SpannedToken> {
        if self.check(expected) {
            Ok(self.advance())
        } else {
            let token = self.peek();
            Err(TemplateError::UnexpectedToken {
                token: format!("{:?} (expected {:?})", token.token, expected),
                line: token.position.line,
                column: token.position.column,
            })
        }
    }

    /// Expect an identifier and return its name
    fn expect_ident(&mut self) -> Result<String> {
        let token = self.peek();
        match &token.token {
            Token::Ident(name) => {
                let name = name.clone();
                self.advance();
                Ok(name)
            }
            _ => Err(TemplateError::UnexpectedToken {
                token: format!("{:?} (expected identifier)", token.token),
                line: token.position.line,
                column: token.position.column,
            }),
        }
    }

    /// Expect expression end
    fn expect_expr_end(&mut self) -> Result<&SpannedToken> {
        let token = self.peek();
        match &token.token {
            Token::ExprEnd { .. } => Ok(self.advance()),
            _ => Err(TemplateError::UnexpectedToken {
                token: format!("{:?} (expected }}}}", token.token),
                line: token.position.line,
                column: token.position.column,
            }),
        }
    }

    /// Expect control end
    fn expect_ctrl_end(&mut self) -> Result<&SpannedToken> {
        let token = self.peek();
        match &token.token {
            Token::CtrlEnd { .. } => Ok(self.advance()),
            _ => Err(TemplateError::UnexpectedToken {
                token: format!("{:?} (expected %}})", token.token),
                line: token.position.line,
                column: token.position.column,
            }),
        }
    }

    /// Expect control start
    fn expect_ctrl_start(&mut self) -> Result<&SpannedToken> {
        let token = self.peek();
        match &token.token {
            Token::CtrlStart { .. } => Ok(self.advance()),
            _ => Err(TemplateError::UnexpectedToken {
                token: format!("{:?} (expected {{%)", token.token),
                line: token.position.line,
                column: token.position.column,
            }),
        }
    }
}

/// Check if tokens match (ignoring strip flag for delimiter tokens)
fn token_matches(actual: &Token, expected: &Token) -> bool {
    match (actual, expected) {
        (Token::ExprStart { .. }, Token::ExprStart { .. }) => true,
        (Token::ExprEnd { .. }, Token::ExprEnd { .. }) => true,
        (Token::CtrlStart { .. }, Token::CtrlStart { .. }) => true,
        (Token::CtrlEnd { .. }, Token::CtrlEnd { .. }) => true,
        _ => actual == expected,
    }
}

/// Convenience function to parse a template string
pub fn parse(source: &str) -> Result<TemplateAst> {
    let mut parser = Parser::new(source)?;
    parser.parse()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_text_only() {
        let ast = parse("Hello World").unwrap();
        assert_eq!(ast.nodes.len(), 1);
        assert!(matches!(&ast.nodes[0], Node::Text(t) if t == "Hello World"));
    }

    #[test]
    fn test_parse_simple_variable() {
        let ast = parse("{{ name }}").unwrap();
        assert_eq!(ast.nodes.len(), 1);
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            if let Expression::Variable(path) = expr {
                assert_eq!(path.to_path_string(), "name");
            } else {
                panic!("expected Variable expression");
            }
        } else {
            panic!("expected Output node");
        }
    }

    #[test]
    fn test_parse_nested_variable() {
        let ast = parse("{{ user.profile.name }}").unwrap();
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            if let Expression::Variable(path) = expr {
                assert_eq!(path.to_path_string(), "user.profile.name");
            } else {
                panic!("expected Variable expression");
            }
        } else {
            panic!("expected Output node");
        }
    }

    #[test]
    fn test_parse_array_index() {
        let ast = parse("{{ items[0] }}").unwrap();
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            if let Expression::Variable(path) = expr {
                assert_eq!(path.to_path_string(), "items[0]");
            } else {
                panic!("expected Variable expression");
            }
        } else {
            panic!("expected Output node");
        }
    }

    #[test]
    fn test_parse_negative_index() {
        let ast = parse("{{ items[-1] }}").unwrap();
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            if let Expression::Variable(path) = expr {
                assert_eq!(path.to_path_string(), "items[-1]");
            } else {
                panic!("expected Variable expression");
            }
        } else {
            panic!("expected Output node");
        }
    }

    #[test]
    fn test_parse_for_loop() {
        let ast = parse("{% for item in items %}{{ item }}{% endfor %}").unwrap();
        assert_eq!(ast.nodes.len(), 1);
        if let Node::ForLoop { variable, iterable, body, .. } = &ast.nodes[0] {
            assert_eq!(variable, "item");
            if let Expression::Variable(path) = iterable {
                assert_eq!(path.to_path_string(), "items");
            }
            assert_eq!(body.len(), 1);
        } else {
            panic!("expected ForLoop node");
        }
    }

    #[test]
    fn test_parse_for_loop_key_value() {
        let ast = parse("{% for key, value in obj %}{{ key }}{% endfor %}").unwrap();
        if let Node::ForLoop { variable, key_variable, .. } = &ast.nodes[0] {
            assert_eq!(variable, "value");
            assert_eq!(key_variable.as_deref(), Some("key"));
        } else {
            panic!("expected ForLoop node");
        }
    }

    #[test]
    fn test_parse_if() {
        let ast = parse("{% if x %}yes{% endif %}").unwrap();
        assert_eq!(ast.nodes.len(), 1);
        if let Node::Conditional { condition, then_branch, else_branch, .. } = &ast.nodes[0] {
            if let Expression::Variable(path) = condition {
                assert_eq!(path.to_path_string(), "x");
            }
            assert_eq!(then_branch.len(), 1);
            assert!(else_branch.is_none());
        } else {
            panic!("expected Conditional node");
        }
    }

    #[test]
    fn test_parse_if_else() {
        let ast = parse("{% if x %}yes{% else %}no{% endif %}").unwrap();
        if let Node::Conditional { then_branch, else_branch, .. } = &ast.nodes[0] {
            assert_eq!(then_branch.len(), 1);
            assert!(else_branch.is_some());
            assert_eq!(else_branch.as_ref().unwrap().len(), 1);
        } else {
            panic!("expected Conditional node");
        }
    }

    #[test]
    fn test_parse_if_elif_else() {
        let ast = parse("{% if x %}a{% elif y %}b{% else %}c{% endif %}").unwrap();
        if let Node::Conditional { elif_branches, else_branch, .. } = &ast.nodes[0] {
            assert_eq!(elif_branches.len(), 1);
            assert!(else_branch.is_some());
        } else {
            panic!("expected Conditional node");
        }
    }

    #[test]
    fn test_parse_filter() {
        let ast = parse("{{ name | lower }}").unwrap();
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            if let Expression::Filter { filter, .. } = expr {
                assert_eq!(filter.name, "lower");
                assert!(filter.args.is_empty());
            } else {
                panic!("expected Filter expression");
            }
        } else {
            panic!("expected Output node");
        }
    }

    #[test]
    fn test_parse_filter_with_args() {
        let ast = parse("{{ num | round(2) }}").unwrap();
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            if let Expression::Filter { filter, .. } = expr {
                assert_eq!(filter.name, "round");
                assert_eq!(filter.args.len(), 1);
            } else {
                panic!("expected Filter expression");
            }
        } else {
            panic!("expected Output node");
        }
    }

    #[test]
    fn test_parse_filter_chain() {
        let ast = parse("{{ name | trim | lower }}").unwrap();
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            // Should be Filter(Filter(Variable, trim), lower)
            if let Expression::Filter { value, filter } = expr {
                assert_eq!(filter.name, "lower");
                if let Expression::Filter { filter: inner, .. } = value.as_ref() {
                    assert_eq!(inner.name, "trim");
                } else {
                    panic!("expected nested Filter");
                }
            } else {
                panic!("expected Filter expression");
            }
        } else {
            panic!("expected Output node");
        }
    }

    #[test]
    fn test_parse_comparison() {
        let ast = parse("{% if x == 1 %}yes{% endif %}").unwrap();
        if let Node::Conditional { condition, .. } = &ast.nodes[0] {
            if let Expression::BinaryOp { op, .. } = condition {
                assert_eq!(*op, BinaryOperator::Eq);
            } else {
                panic!("expected BinaryOp expression");
            }
        } else {
            panic!("expected Conditional node");
        }
    }

    #[test]
    fn test_parse_arithmetic() {
        let ast = parse("{{ a + b * c }}").unwrap();
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            // Should be Add(a, Mul(b, c)) due to precedence
            if let Expression::BinaryOp { op, right, .. } = expr {
                assert_eq!(*op, BinaryOperator::Add);
                if let Expression::BinaryOp { op: inner_op, .. } = right.as_ref() {
                    assert_eq!(*inner_op, BinaryOperator::Mul);
                } else {
                    panic!("expected nested BinaryOp");
                }
            } else {
                panic!("expected BinaryOp expression");
            }
        } else {
            panic!("expected Output node");
        }
    }

    #[test]
    fn test_parse_ternary() {
        let ast = parse("{{ 'yes' if active else 'no' }}").unwrap();
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            assert!(matches!(expr, Expression::Ternary { .. }));
        } else {
            panic!("expected Output node");
        }
    }

    #[test]
    fn test_parse_comment() {
        let ast = parse("before{# comment #}after").unwrap();
        assert_eq!(ast.nodes.len(), 3);
        assert!(matches!(&ast.nodes[1], Node::Comment(c) if c == "comment"));
    }

    #[test]
    fn test_parse_whitespace_control() {
        let ast = parse("{%- if x -%}{% endif %}").unwrap();
        if let Node::Conditional { strip_before, strip_after_open, .. } = &ast.nodes[0] {
            assert!(*strip_before);
            assert!(*strip_after_open);
        } else {
            panic!("expected Conditional node");
        }
    }

    #[test]
    fn test_parse_error_missing_endfor() {
        let result = parse("{% for x in y %}content");
        assert!(result.is_err());
    }

    #[test]
    fn test_parse_error_missing_endif() {
        let result = parse("{% if x %}content");
        assert!(result.is_err());
    }
}
