//! Parser for building AST from tokens

use crate::ast::*;
use crate::error::TemplateError;
use crate::lexer::{Lexer, Token, TokenWithPos};
use crate::value::{Number, Value};

/// Parser for template source
pub struct Parser<'a> {
    lexer: Lexer<'a>,
    current_tokens: Vec<TokenWithPos>,
    token_pos: usize,
}

impl<'a> Parser<'a> {
    pub fn new(input: &'a str) -> Self {
        Self {
            lexer: Lexer::new(input),
            current_tokens: Vec::new(),
            token_pos: 0,
        }
    }

    /// Parse the template into an AST
    pub fn parse(&mut self) -> Result<TemplateAst, TemplateError> {
        let mut nodes = Vec::new();

        loop {
            let outer_tokens = self.lexer.tokenize()?;
            self.current_tokens = outer_tokens;
            self.token_pos = 0;

            if self.current_tokens.is_empty()
                || matches!(self.current_tokens[0].token, Token::Eof)
            {
                break;
            }

            // Re-parse with better approach
            break;
        }

        // Actually parse properly
        nodes = self.parse_nodes()?;

        Ok(TemplateAst::new(nodes))
    }

    fn parse_nodes(&mut self) -> Result<Vec<Node>, TemplateError> {
        let mut nodes = Vec::new();
        let mut lexer = Lexer::new(self.lexer.input);

        loop {
            if lexer.is_at_end() {
                break;
            }

            // Check what we're looking at
            let token = self.peek_outer(&mut lexer)?;

            match token {
                OuterToken::Text(text) => {
                    if !text.is_empty() {
                        nodes.push(Node::Text(text));
                    }
                }
                OuterToken::ExprStart { strip } => {
                    let node = self.parse_expression_block(&mut lexer, strip)?;
                    nodes.push(node);
                }
                OuterToken::ControlStart { strip } => {
                    let node = self.parse_control_block(&mut lexer, &mut nodes, strip)?;
                    if let Some(n) = node {
                        nodes.push(n);
                    }
                }
                OuterToken::Comment(_) => {
                    // Comments are stripped from output
                }
                OuterToken::Eof => break,
            }
        }

        Ok(nodes)
    }

    fn peek_outer(&self, lexer: &mut Lexer) -> Result<OuterToken, TemplateError> {
        if lexer.is_at_end() {
            return Ok(OuterToken::Eof);
        }

        let token = lexer.next_token_peek()?;
        Ok(token)
    }

    fn parse_expression_block(
        &mut self,
        lexer: &mut Lexer,
        strip_before: bool,
    ) -> Result<Node, TemplateError> {
        // Consume the {{
        lexer.consume_expr_start()?;

        // Parse the expression content
        let (expr, strip_after) = self.parse_expression_with_end(lexer)?;

        Ok(Node::Output {
            expr,
            strip_before,
            strip_after,
        })
    }

    fn parse_expression_with_end(
        &mut self,
        lexer: &mut Lexer,
    ) -> Result<(Expression, bool), TemplateError> {
        let tokens = lexer.lex_expression_content()?;
        self.current_tokens = tokens;
        self.token_pos = 0;

        let expr = self.parse_expression()?;

        // Get the strip_after from the end token
        let strip_after = if let Some(tok) = self.current_tokens.last() {
            matches!(tok.token, Token::ExprEnd { strip: true })
        } else {
            false
        };

        Ok((expr, strip_after))
    }

    fn parse_control_block(
        &mut self,
        lexer: &mut Lexer,
        _nodes: &mut Vec<Node>,
        strip_before: bool,
    ) -> Result<Option<Node>, TemplateError> {
        // Consume the {%
        lexer.consume_control_start()?;

        // Get control content tokens
        let tokens = lexer.lex_control_content()?;
        self.current_tokens = tokens;
        self.token_pos = 0;

        if self.current_tokens.is_empty() {
            return Err(TemplateError::SyntaxError {
                message: "Empty control block".to_string(),
                line: 0,
                column: 0,
                context: String::new(),
            });
        }

        // Determine what kind of control block
        match &self.current_tokens[0].token {
            Token::For => self.parse_for_loop(lexer, strip_before),
            Token::If => self.parse_conditional(lexer, strip_before),
            Token::EndFor | Token::EndIf | Token::Else | Token::Elif => {
                // These are handled by the parent blocks
                Ok(None)
            }
            _ => Err(TemplateError::SyntaxError {
                message: format!(
                    "Unexpected token in control block: {:?}",
                    self.current_tokens[0].token
                ),
                line: self.current_tokens[0].position.line,
                column: self.current_tokens[0].position.column,
                context: String::new(),
            }),
        }
    }

    fn parse_for_loop(
        &mut self,
        lexer: &mut Lexer,
        strip_before: bool,
    ) -> Result<Option<Node>, TemplateError> {
        self.token_pos += 1; // Skip 'for'

        // Parse variable(s)
        let variable = self.expect_ident()?;
        let key_variable = if self.check_token(Token::Comma) {
            self.token_pos += 1;
            let key = variable.clone();
            let val = self.expect_ident()?;
            Some((key, val))
        } else {
            None
        };

        self.expect_token(Token::In)?;

        // Parse iterable expression
        let iterable = self.parse_expression()?;

        // Get strip_after from the control end
        let strip_after = self.get_control_end_strip();

        // Parse body until endfor
        let body = self.parse_until_end(lexer, &[Token::EndFor])?;

        let (var, key) = if let Some((k, v)) = key_variable {
            (v, Some(k))
        } else {
            (variable, None)
        };

        Ok(Some(Node::ForLoop {
            variable: var,
            key_variable: key,
            iterable,
            body,
            strip_before,
            strip_after,
        }))
    }

    fn parse_conditional(
        &mut self,
        lexer: &mut Lexer,
        strip_before: bool,
    ) -> Result<Option<Node>, TemplateError> {
        self.token_pos += 1; // Skip 'if'

        let condition = self.parse_expression()?;
        let strip_after = self.get_control_end_strip();

        // Parse then branch
        let then_branch = self.parse_until_end(lexer, &[Token::Elif, Token::Else, Token::EndIf])?;

        // Check for elif/else branches
        let mut elif_branches = Vec::new();
        let mut else_branch = None;

        loop {
            // Check what ended the previous branch
            if self.current_tokens.is_empty() {
                break;
            }

            match &self.current_tokens[0].token {
                Token::Elif => {
                    self.token_pos = 1; // Skip 'elif'
                    let elif_condition = self.parse_expression()?;
                    let elif_body =
                        self.parse_until_end(lexer, &[Token::Elif, Token::Else, Token::EndIf])?;
                    elif_branches.push((elif_condition, elif_body));
                }
                Token::Else => {
                    let else_body = self.parse_until_end(lexer, &[Token::EndIf])?;
                    else_branch = Some(else_body);
                    break;
                }
                Token::EndIf => {
                    break;
                }
                _ => break,
            }
        }

        Ok(Some(Node::Conditional {
            condition,
            then_branch,
            elif_branches,
            else_branch,
            strip_before,
            strip_after,
        }))
    }

    fn parse_until_end(
        &mut self,
        lexer: &mut Lexer,
        end_tokens: &[Token],
    ) -> Result<Vec<Node>, TemplateError> {
        let mut nodes = Vec::new();

        loop {
            if lexer.is_at_end() {
                return Err(TemplateError::SyntaxError {
                    message: "Unexpected end of template, missing closing tag".to_string(),
                    line: 0,
                    column: 0,
                    context: String::new(),
                });
            }

            let token = lexer.peek_next_block()?;

            match token {
                BlockType::Text(text) => {
                    if !text.is_empty() {
                        nodes.push(Node::Text(text));
                    }
                }
                BlockType::Expression { strip_before } => {
                    let node = self.parse_expression_block(lexer, strip_before)?;
                    nodes.push(node);
                }
                BlockType::Control { strip_before } => {
                    lexer.consume_control_start()?;
                    let tokens = lexer.lex_control_content()?;
                    self.current_tokens = tokens;
                    self.token_pos = 0;

                    // Check if this is an end token
                    if !self.current_tokens.is_empty() {
                        for end_tok in end_tokens {
                            if std::mem::discriminant(&self.current_tokens[0].token)
                                == std::mem::discriminant(end_tok)
                            {
                                return Ok(nodes);
                            }
                        }
                    }

                    // Otherwise parse nested control
                    match &self.current_tokens[0].token {
                        Token::For => {
                            if let Some(node) = self.parse_for_loop(lexer, strip_before)? {
                                nodes.push(node);
                            }
                        }
                        Token::If => {
                            if let Some(node) = self.parse_conditional(lexer, strip_before)? {
                                nodes.push(node);
                            }
                        }
                        _ => {
                            return Err(TemplateError::SyntaxError {
                                message: format!(
                                    "Unexpected control token: {:?}",
                                    self.current_tokens[0].token
                                ),
                                line: self.current_tokens[0].position.line,
                                column: self.current_tokens[0].position.column,
                                context: String::new(),
                            });
                        }
                    }
                }
                BlockType::Comment => {
                    // Skip comments
                }
                BlockType::Eof => {
                    return Err(TemplateError::SyntaxError {
                        message: "Unexpected end of template".to_string(),
                        line: 0,
                        column: 0,
                        context: String::new(),
                    });
                }
            }
        }
    }

    fn parse_expression(&mut self) -> Result<Expression, TemplateError> {
        self.parse_ternary()
    }

    fn parse_ternary(&mut self) -> Result<Expression, TemplateError> {
        let expr = self.parse_or()?;

        // Check for "if" (ternary)
        if self.check_token(Token::If) {
            self.token_pos += 1;
            let condition = self.parse_or()?;
            self.expect_token(Token::Else)?;
            let else_expr = self.parse_ternary()?;

            return Ok(Expression::Ternary {
                condition: Box::new(condition),
                then_expr: Box::new(expr),
                else_expr: Box::new(else_expr),
            });
        }

        Ok(expr)
    }

    fn parse_or(&mut self) -> Result<Expression, TemplateError> {
        let mut left = self.parse_and()?;

        while self.check_token(Token::Or) {
            self.token_pos += 1;
            let right = self.parse_and()?;
            left = Expression::BinaryOp {
                left: Box::new(left),
                op: BinaryOperator::Or,
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expression, TemplateError> {
        let mut left = self.parse_not()?;

        while self.check_token(Token::And) {
            self.token_pos += 1;
            let right = self.parse_not()?;
            left = Expression::BinaryOp {
                left: Box::new(left),
                op: BinaryOperator::And,
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_not(&mut self) -> Result<Expression, TemplateError> {
        if self.check_token(Token::Not) {
            self.token_pos += 1;
            let operand = self.parse_not()?;
            return Ok(Expression::UnaryOp {
                op: UnaryOperator::Not,
                operand: Box::new(operand),
            });
        }

        self.parse_comparison()
    }

    fn parse_comparison(&mut self) -> Result<Expression, TemplateError> {
        let mut left = self.parse_concat()?;

        loop {
            let op = if self.check_token(Token::Eq) {
                Some(BinaryOperator::Eq)
            } else if self.check_token(Token::Ne) {
                Some(BinaryOperator::Ne)
            } else if self.check_token(Token::Lt) {
                Some(BinaryOperator::Lt)
            } else if self.check_token(Token::Le) {
                Some(BinaryOperator::Le)
            } else if self.check_token(Token::Gt) {
                Some(BinaryOperator::Gt)
            } else if self.check_token(Token::Ge) {
                Some(BinaryOperator::Ge)
            } else {
                None
            };

            if let Some(op) = op {
                self.token_pos += 1;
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

    fn parse_concat(&mut self) -> Result<Expression, TemplateError> {
        let mut left = self.parse_additive()?;

        while self.check_token(Token::Tilde) {
            self.token_pos += 1;
            let right = self.parse_additive()?;
            left = Expression::BinaryOp {
                left: Box::new(left),
                op: BinaryOperator::Concat,
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expression, TemplateError> {
        let mut left = self.parse_multiplicative()?;

        loop {
            let op = if self.check_token(Token::Plus) {
                Some(BinaryOperator::Add)
            } else if self.check_token(Token::Minus) {
                Some(BinaryOperator::Sub)
            } else {
                None
            };

            if let Some(op) = op {
                self.token_pos += 1;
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

    fn parse_multiplicative(&mut self) -> Result<Expression, TemplateError> {
        let mut left = self.parse_unary()?;

        loop {
            let op = if self.check_token(Token::Star) {
                Some(BinaryOperator::Mul)
            } else if self.check_token(Token::Slash) {
                Some(BinaryOperator::Div)
            } else if self.check_token(Token::Percent) {
                Some(BinaryOperator::Mod)
            } else {
                None
            };

            if let Some(op) = op {
                self.token_pos += 1;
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

    fn parse_unary(&mut self) -> Result<Expression, TemplateError> {
        if self.check_token(Token::Minus) {
            self.token_pos += 1;
            let operand = self.parse_unary()?;
            return Ok(Expression::UnaryOp {
                op: UnaryOperator::Neg,
                operand: Box::new(operand),
            });
        }

        self.parse_filter()
    }

    fn parse_filter(&mut self) -> Result<Expression, TemplateError> {
        let mut expr = self.parse_primary()?;

        while self.check_token(Token::Pipe) {
            self.token_pos += 1;

            let name = self.expect_ident()?;
            let args = if self.check_token(Token::LParen) {
                self.token_pos += 1;
                let args = self.parse_args()?;
                self.expect_token(Token::RParen)?;
                args
            } else {
                Vec::new()
            };

            expr = Expression::Filter {
                value: Box::new(expr),
                filter: FilterCall::new(&name, args),
            };
        }

        Ok(expr)
    }

    fn parse_args(&mut self) -> Result<Vec<Expression>, TemplateError> {
        let mut args = Vec::new();

        if !self.check_token(Token::RParen) {
            args.push(self.parse_expression()?);

            while self.check_token(Token::Comma) {
                self.token_pos += 1;
                args.push(self.parse_expression()?);
            }
        }

        Ok(args)
    }

    fn parse_primary(&mut self) -> Result<Expression, TemplateError> {
        let token = self.current_token()?;

        match &token.token {
            Token::Integer(i) => {
                let val = *i;
                self.token_pos += 1;
                Ok(Expression::Literal(Value::Number(Number::Integer(val))))
            }
            Token::Float(f) => {
                let val = *f;
                self.token_pos += 1;
                Ok(Expression::Literal(Value::Number(Number::Float(val))))
            }
            Token::StringLit(s) => {
                let val = s.clone();
                self.token_pos += 1;
                Ok(Expression::Literal(Value::String(val)))
            }
            Token::True => {
                self.token_pos += 1;
                Ok(Expression::Literal(Value::Bool(true)))
            }
            Token::False => {
                self.token_pos += 1;
                Ok(Expression::Literal(Value::Bool(false)))
            }
            Token::Null => {
                self.token_pos += 1;
                Ok(Expression::Literal(Value::Null))
            }
            Token::Ident(name) => {
                let name = name.clone();
                self.token_pos += 1;
                let path = self.parse_variable_path(name)?;
                Ok(Expression::Variable(path))
            }
            Token::LParen => {
                self.token_pos += 1;
                let expr = self.parse_expression()?;
                self.expect_token(Token::RParen)?;
                Ok(expr)
            }
            Token::LBracket => {
                self.token_pos += 1;
                let mut elements = Vec::new();
                if !self.check_token(Token::RBracket) {
                    elements.push(self.parse_expression()?);
                    while self.check_token(Token::Comma) {
                        self.token_pos += 1;
                        elements.push(self.parse_expression()?);
                    }
                }
                self.expect_token(Token::RBracket)?;
                let values: Vec<Value> = elements
                    .into_iter()
                    .filter_map(|e| {
                        if let Expression::Literal(v) = e {
                            Some(v)
                        } else {
                            None
                        }
                    })
                    .collect();
                Ok(Expression::Literal(Value::Array(values)))
            }
            _ => Err(TemplateError::SyntaxError {
                message: format!("Unexpected token: {:?}", token.token),
                line: token.position.line,
                column: token.position.column,
                context: String::new(),
            }),
        }
    }

    fn parse_variable_path(&mut self, first_name: String) -> Result<VariablePath, TemplateError> {
        let mut segments = vec![PathSegment::Field(first_name)];

        loop {
            if self.check_token(Token::Dot) {
                self.token_pos += 1;
                let name = self.expect_ident()?;
                segments.push(PathSegment::Field(name));
            } else if self.check_token(Token::LBracket) {
                self.token_pos += 1;

                // Can be number or expression
                let token = self.current_token()?;
                match &token.token {
                    Token::Integer(i) => {
                        let idx = *i;
                        self.token_pos += 1;
                        segments.push(PathSegment::Index(idx));
                    }
                    Token::Minus => {
                        self.token_pos += 1;
                        let token = self.current_token()?;
                        if let Token::Integer(i) = &token.token {
                            let idx = -*i;
                            self.token_pos += 1;
                            segments.push(PathSegment::Index(idx));
                        } else {
                            return Err(TemplateError::SyntaxError {
                                message: "Expected integer after minus in index".to_string(),
                                line: token.position.line,
                                column: token.position.column,
                                context: String::new(),
                            });
                        }
                    }
                    _ => {
                        return Err(TemplateError::SyntaxError {
                            message: "Expected integer index".to_string(),
                            line: token.position.line,
                            column: token.position.column,
                            context: String::new(),
                        });
                    }
                }

                self.expect_token(Token::RBracket)?;
            } else {
                break;
            }
        }

        Ok(VariablePath::new(segments))
    }

    // Helper methods

    fn current_token(&self) -> Result<&TokenWithPos, TemplateError> {
        self.current_tokens.get(self.token_pos).ok_or_else(|| {
            TemplateError::SyntaxError {
                message: "Unexpected end of expression".to_string(),
                line: 0,
                column: 0,
                context: String::new(),
            }
        })
    }

    fn check_token(&self, expected: Token) -> bool {
        self.current_tokens
            .get(self.token_pos)
            .map_or(false, |t| std::mem::discriminant(&t.token) == std::mem::discriminant(&expected))
    }

    fn expect_token(&mut self, expected: Token) -> Result<(), TemplateError> {
        if self.check_token(expected.clone()) {
            self.token_pos += 1;
            Ok(())
        } else {
            let token = self.current_tokens.get(self.token_pos);
            Err(TemplateError::SyntaxError {
                message: format!(
                    "Expected {:?}, got {:?}",
                    expected,
                    token.map(|t| &t.token)
                ),
                line: token.map_or(0, |t| t.position.line),
                column: token.map_or(0, |t| t.position.column),
                context: String::new(),
            })
        }
    }

    fn expect_ident(&mut self) -> Result<String, TemplateError> {
        let token = self.current_token()?;
        if let Token::Ident(name) = &token.token {
            let name = name.clone();
            self.token_pos += 1;
            Ok(name)
        } else {
            Err(TemplateError::SyntaxError {
                message: format!("Expected identifier, got {:?}", token.token),
                line: token.position.line,
                column: token.position.column,
                context: String::new(),
            })
        }
    }

    fn get_control_end_strip(&self) -> bool {
        self.current_tokens
            .last()
            .map_or(false, |t| matches!(t.token, Token::ControlEnd { strip: true }))
    }
}

// Extended lexer methods for parser
impl<'a> Lexer<'a> {
    fn next_token_peek(&mut self) -> Result<OuterToken, TemplateError> {
        if self.is_at_end() {
            return Ok(OuterToken::Eof);
        }

        if self.check_str("{{") {
            let strip = self.check_str("{{-");
            return Ok(OuterToken::ExprStart { strip });
        }
        if self.check_str("{%") {
            let strip = self.check_str("{%-");
            return Ok(OuterToken::ControlStart { strip });
        }
        if self.check_str("{#") {
            // Read comment
            self.advance(); // {
            self.advance(); // #
            let content_start = self.pos;
            while !self.is_at_end() && !self.check_str("#}") {
                self.advance();
            }
            let content = self.input[content_start..self.pos].to_string();
            if !self.is_at_end() {
                self.advance(); // #
                self.advance(); // }
            }
            return Ok(OuterToken::Comment(content));
        }

        // Text
        let start = self.pos;
        while !self.is_at_end()
            && !self.check_str("{{")
            && !self.check_str("{%")
            && !self.check_str("{#")
        {
            self.advance();
        }
        let text = self.input[start..self.pos].to_string();
        Ok(OuterToken::Text(text))
    }

    pub fn consume_expr_start(&mut self) -> Result<bool, TemplateError> {
        if !self.check_str("{{") {
            return Err(TemplateError::SyntaxError {
                message: "Expected '{{'".to_string(),
                line: self.line,
                column: self.column,
                context: String::new(),
            });
        }
        self.advance(); // {
        self.advance(); // {
        let strip = if self.check('-') {
            self.advance();
            true
        } else {
            false
        };
        Ok(strip)
    }

    pub fn consume_control_start(&mut self) -> Result<bool, TemplateError> {
        if !self.check_str("{%") {
            return Err(TemplateError::SyntaxError {
                message: "Expected '{%'".to_string(),
                line: self.line,
                column: self.column,
                context: String::new(),
            });
        }
        self.advance(); // {
        self.advance(); // %
        let strip = if self.check('-') {
            self.advance();
            true
        } else {
            false
        };
        Ok(strip)
    }

    pub fn peek_next_block(&mut self) -> Result<BlockType, TemplateError> {
        if self.is_at_end() {
            return Ok(BlockType::Eof);
        }

        if self.check_str("{{") {
            let strip = self.check_str("{{-");
            return Ok(BlockType::Expression {
                strip_before: strip,
            });
        }
        if self.check_str("{%") {
            let strip = self.check_str("{%-");
            return Ok(BlockType::Control {
                strip_before: strip,
            });
        }
        if self.check_str("{#") {
            // Skip comment
            self.advance();
            self.advance();
            while !self.is_at_end() && !self.check_str("#}") {
                self.advance();
            }
            if !self.is_at_end() {
                self.advance();
                self.advance();
            }
            return Ok(BlockType::Comment);
        }

        // Text
        let start = self.pos;
        while !self.is_at_end()
            && !self.check_str("{{")
            && !self.check_str("{%")
            && !self.check_str("{#")
        {
            self.advance();
        }
        let text = self.input[start..self.pos].to_string();
        Ok(BlockType::Text(text))
    }
}

#[derive(Debug)]
enum OuterToken {
    Text(String),
    ExprStart { strip: bool },
    ControlStart { strip: bool },
    Comment(String),
    Eof,
}

#[derive(Debug)]
enum BlockType {
    Text(String),
    Expression { strip_before: bool },
    Control { strip_before: bool },
    Comment,
    Eof,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_text_only() {
        let mut parser = Parser::new("Hello World");
        let ast = parser.parse().unwrap();
        assert_eq!(ast.nodes.len(), 1);
        assert!(matches!(&ast.nodes[0], Node::Text(s) if s == "Hello World"));
    }

    #[test]
    fn parse_simple_variable() {
        let mut parser = Parser::new("{{ name }}");
        let ast = parser.parse().unwrap();
        assert_eq!(ast.nodes.len(), 1);
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            assert!(matches!(expr, Expression::Variable(_)));
        } else {
            panic!("Expected Output node");
        }
    }

    #[test]
    fn parse_variable_with_text() {
        let mut parser = Parser::new("Hello {{ name }}!");
        let ast = parser.parse().unwrap();
        assert_eq!(ast.nodes.len(), 3);
        assert!(matches!(&ast.nodes[0], Node::Text(s) if s == "Hello "));
        assert!(matches!(&ast.nodes[1], Node::Output { .. }));
        assert!(matches!(&ast.nodes[2], Node::Text(s) if s == "!"));
    }

    #[test]
    fn parse_nested_access() {
        let mut parser = Parser::new("{{ user.profile.name }}");
        let ast = parser.parse().unwrap();
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            if let Expression::Variable(path) = expr {
                assert_eq!(path.segments.len(), 3);
            } else {
                panic!("Expected Variable expression");
            }
        }
    }

    #[test]
    fn parse_array_access() {
        let mut parser = Parser::new("{{ items[0] }}");
        let ast = parser.parse().unwrap();
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            if let Expression::Variable(path) = expr {
                assert_eq!(path.segments.len(), 2);
                assert!(matches!(path.segments[1], PathSegment::Index(0)));
            } else {
                panic!("Expected Variable expression");
            }
        }
    }

    #[test]
    fn parse_negative_index() {
        let mut parser = Parser::new("{{ items[-1] }}");
        let ast = parser.parse().unwrap();
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            if let Expression::Variable(path) = expr {
                assert!(matches!(path.segments[1], PathSegment::Index(-1)));
            } else {
                panic!("Expected Variable expression");
            }
        }
    }

    #[test]
    fn parse_for_loop() {
        let mut parser = Parser::new("{% for item in items %}{{ item }}{% endfor %}");
        let ast = parser.parse().unwrap();
        assert_eq!(ast.nodes.len(), 1);
        if let Node::ForLoop { variable, body, .. } = &ast.nodes[0] {
            assert_eq!(variable, "item");
            assert_eq!(body.len(), 1);
        } else {
            panic!("Expected ForLoop node");
        }
    }

    #[test]
    fn parse_if_simple() {
        let mut parser = Parser::new("{% if show %}visible{% endif %}");
        let ast = parser.parse().unwrap();
        assert_eq!(ast.nodes.len(), 1);
        assert!(matches!(&ast.nodes[0], Node::Conditional { .. }));
    }

    #[test]
    fn parse_if_else() {
        let mut parser = Parser::new("{% if show %}yes{% else %}no{% endif %}");
        let ast = parser.parse().unwrap();
        if let Node::Conditional {
            else_branch: Some(else_nodes),
            ..
        } = &ast.nodes[0]
        {
            assert_eq!(else_nodes.len(), 1);
        } else {
            panic!("Expected Conditional with else branch");
        }
    }

    #[test]
    fn parse_filter() {
        let mut parser = Parser::new("{{ name | lower }}");
        let ast = parser.parse().unwrap();
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            if let Expression::Filter { filter, .. } = expr {
                assert_eq!(filter.name, "lower");
            } else {
                panic!("Expected Filter expression");
            }
        }
    }

    #[test]
    fn parse_filter_with_args() {
        let mut parser = Parser::new("{{ value | truncate(10) }}");
        let ast = parser.parse().unwrap();
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            if let Expression::Filter { filter, .. } = expr {
                assert_eq!(filter.name, "truncate");
                assert_eq!(filter.args.len(), 1);
            } else {
                panic!("Expected Filter expression");
            }
        }
    }

    #[test]
    fn parse_arithmetic() {
        let mut parser = Parser::new("{{ a + b * c }}");
        let ast = parser.parse().unwrap();
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            // Should be a + (b * c) due to precedence
            assert!(matches!(expr, Expression::BinaryOp { op: BinaryOperator::Add, .. }));
        }
    }

    #[test]
    fn parse_comparison() {
        let mut parser = Parser::new("{{ x == 1 }}");
        let ast = parser.parse().unwrap();
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            assert!(matches!(expr, Expression::BinaryOp { op: BinaryOperator::Eq, .. }));
        }
    }

    #[test]
    fn parse_logical() {
        let mut parser = Parser::new("{{ a and b or c }}");
        let ast = parser.parse().unwrap();
        // Should be (a and b) or c
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            assert!(matches!(expr, Expression::BinaryOp { op: BinaryOperator::Or, .. }));
        }
    }

    #[test]
    fn parse_ternary() {
        let mut parser = Parser::new("{{ 'yes' if active else 'no' }}");
        let ast = parser.parse().unwrap();
        if let Node::Output { expr, .. } = &ast.nodes[0] {
            assert!(matches!(expr, Expression::Ternary { .. }));
        }
    }

    #[test]
    fn parse_comment_removed() {
        let mut parser = Parser::new("Hello{# comment #} World");
        let ast = parser.parse().unwrap();
        // Comment should be stripped
        assert_eq!(ast.nodes.len(), 2);
        assert!(matches!(&ast.nodes[0], Node::Text(s) if s == "Hello"));
        assert!(matches!(&ast.nodes[1], Node::Text(s) if s == " World"));
    }
}
