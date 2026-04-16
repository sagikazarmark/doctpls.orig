//! Lexer for tokenizing template source

use crate::error::{Position, TemplateError};

/// Token types produced by the lexer
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    /// Raw text outside any delimiters
    Text(String),

    /// {{ with optional whitespace strip
    ExprStart { strip: bool },
    /// }} with optional whitespace strip
    ExprEnd { strip: bool },

    /// {% with optional whitespace strip
    ControlStart { strip: bool },
    /// %} with optional whitespace strip
    ControlEnd { strip: bool },

    /// Comment content {# ... #}
    CommentContent(String),

    // Keywords
    For,
    In,
    EndFor,
    If,
    Elif,
    Else,
    EndIf,
    And,
    Or,
    Not,

    // Identifiers and literals
    Ident(String),
    Integer(i64),
    Float(f64),
    StringLit(String),
    True,
    False,
    Null,

    // Operators
    Pipe,     // |
    Dot,      // .
    Comma,    // ,
    Colon,    // :
    LParen,   // (
    RParen,   // )
    LBracket, // [
    RBracket, // ]
    Plus,     // +
    Minus,    // -
    Star,     // *
    Slash,    // /
    Percent,  // %
    Tilde,    // ~
    Eq,       // ==
    Ne,       // !=
    Lt,       // <
    Le,       // <=
    Gt,       // >
    Ge,       // >=

    /// End of file
    Eof,
}

/// Token with position information
#[derive(Debug, Clone)]
pub struct TokenWithPos {
    pub token: Token,
    pub position: Position,
}

/// Lexer state
pub struct Lexer<'a> {
    pub input: &'a str,
    pub chars: Vec<char>,
    pub pos: usize,
    pub line: usize,
    pub column: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Self {
            input,
            chars: input.chars().collect(),
            pos: 0,
            line: 1,
            column: 1,
        }
    }

    /// Tokenize the entire input
    pub fn tokenize(&mut self) -> Result<Vec<TokenWithPos>, TemplateError> {
        let mut tokens = Vec::new();

        while !self.is_at_end() {
            let token = self.next_token()?;
            if matches!(token.token, Token::Eof) {
                break;
            }
            tokens.push(token);
        }

        tokens.push(TokenWithPos {
            token: Token::Eof,
            position: self.current_position(),
        });

        Ok(tokens)
    }

    fn next_token(&mut self) -> Result<TokenWithPos, TemplateError> {
        if self.is_at_end() {
            return Ok(TokenWithPos {
                token: Token::Eof,
                position: self.current_position(),
            });
        }

        let start_pos = self.current_position();

        // Check for template delimiters
        if self.check_str("{{") {
            return self.lex_expr_start(start_pos);
        }
        if self.check_str("{%") {
            return self.lex_control_start(start_pos);
        }
        if self.check_str("{#") {
            return self.lex_comment(start_pos);
        }

        // Otherwise, it's text content
        self.lex_text(start_pos)
    }

    fn lex_text(&mut self, start_pos: Position) -> Result<TokenWithPos, TemplateError> {
        let mut text = String::new();

        while !self.is_at_end() {
            if self.check_str("{{") || self.check_str("{%") || self.check_str("{#") {
                break;
            }
            text.push(self.advance());
        }

        Ok(TokenWithPos {
            token: Token::Text(text),
            position: start_pos,
        })
    }

    fn lex_expr_start(&mut self, start_pos: Position) -> Result<TokenWithPos, TemplateError> {
        self.advance(); // {
        self.advance(); // {
        let strip = if self.check('-') {
            self.advance();
            true
        } else {
            false
        };

        Ok(TokenWithPos {
            token: Token::ExprStart { strip },
            position: start_pos,
        })
    }

    fn lex_control_start(&mut self, start_pos: Position) -> Result<TokenWithPos, TemplateError> {
        self.advance(); // {
        self.advance(); // %
        let strip = if self.check('-') {
            self.advance();
            true
        } else {
            false
        };

        Ok(TokenWithPos {
            token: Token::ControlStart { strip },
            position: start_pos,
        })
    }

    fn lex_comment(&mut self, start_pos: Position) -> Result<TokenWithPos, TemplateError> {
        self.advance(); // {
        self.advance(); // #

        let content_start = self.pos;
        while !self.is_at_end() {
            if self.check_str("#}") {
                break;
            }
            self.advance();
        }

        let content = self.input[content_start..self.pos].to_string();

        if self.is_at_end() {
            return Err(TemplateError::UnmatchedDelimiter {
                delimiter: "{#".to_string(),
                position: start_pos,
            });
        }

        self.advance(); // #
        self.advance(); // }

        Ok(TokenWithPos {
            token: Token::CommentContent(content),
            position: start_pos,
        })
    }

    /// Lex tokens inside an expression {{ ... }}
    pub fn lex_expression_content(&mut self) -> Result<Vec<TokenWithPos>, TemplateError> {
        let mut tokens = Vec::new();

        self.skip_whitespace();

        while !self.is_at_end() {
            if self.check('-') && self.check_str_at(1, "}}") {
                let pos = self.current_position();
                self.advance();
                self.advance();
                self.advance();
                tokens.push(TokenWithPos {
                    token: Token::ExprEnd { strip: true },
                    position: pos,
                });
                return Ok(tokens);
            }
            if self.check_str("}}") {
                let pos = self.current_position();
                self.advance();
                self.advance();
                tokens.push(TokenWithPos {
                    token: Token::ExprEnd { strip: false },
                    position: pos,
                });
                return Ok(tokens);
            }

            let token = self.lex_inner_token()?;
            tokens.push(token);
            self.skip_whitespace();
        }

        Err(TemplateError::UnmatchedDelimiter {
            delimiter: "{{".to_string(),
            position: self.current_position(),
        })
    }

    /// Lex tokens inside a control block {% ... %}
    pub fn lex_control_content(&mut self) -> Result<Vec<TokenWithPos>, TemplateError> {
        let mut tokens = Vec::new();

        self.skip_whitespace();

        while !self.is_at_end() {
            if self.check('-') && self.check_str_at(1, "%}") {
                let pos = self.current_position();
                self.advance();
                self.advance();
                self.advance();
                tokens.push(TokenWithPos {
                    token: Token::ControlEnd { strip: true },
                    position: pos,
                });
                return Ok(tokens);
            }
            if self.check_str("%}") {
                let pos = self.current_position();
                self.advance();
                self.advance();
                tokens.push(TokenWithPos {
                    token: Token::ControlEnd { strip: false },
                    position: pos,
                });
                return Ok(tokens);
            }

            let token = self.lex_inner_token()?;
            tokens.push(token);
            self.skip_whitespace();
        }

        Err(TemplateError::UnmatchedDelimiter {
            delimiter: "{%".to_string(),
            position: self.current_position(),
        })
    }

    pub fn lex_inner_token(&mut self) -> Result<TokenWithPos, TemplateError> {
        let pos = self.current_position();
        let c = self.peek().unwrap();

        if c == '"' || c == '\'' {
            return self.lex_string(pos);
        }

        if c.is_ascii_digit() {
            return self.lex_number(pos);
        }

        if c.is_alphabetic() || c == '_' {
            return self.lex_identifier(pos);
        }

        match c {
            '|' => {
                self.advance();
                Ok(TokenWithPos {
                    token: Token::Pipe,
                    position: pos,
                })
            }
            '.' => {
                self.advance();
                Ok(TokenWithPos {
                    token: Token::Dot,
                    position: pos,
                })
            }
            ',' => {
                self.advance();
                Ok(TokenWithPos {
                    token: Token::Comma,
                    position: pos,
                })
            }
            ':' => {
                self.advance();
                Ok(TokenWithPos {
                    token: Token::Colon,
                    position: pos,
                })
            }
            '(' => {
                self.advance();
                Ok(TokenWithPos {
                    token: Token::LParen,
                    position: pos,
                })
            }
            ')' => {
                self.advance();
                Ok(TokenWithPos {
                    token: Token::RParen,
                    position: pos,
                })
            }
            '[' => {
                self.advance();
                Ok(TokenWithPos {
                    token: Token::LBracket,
                    position: pos,
                })
            }
            ']' => {
                self.advance();
                Ok(TokenWithPos {
                    token: Token::RBracket,
                    position: pos,
                })
            }
            '+' => {
                self.advance();
                Ok(TokenWithPos {
                    token: Token::Plus,
                    position: pos,
                })
            }
            '-' => {
                self.advance();
                Ok(TokenWithPos {
                    token: Token::Minus,
                    position: pos,
                })
            }
            '*' => {
                self.advance();
                Ok(TokenWithPos {
                    token: Token::Star,
                    position: pos,
                })
            }
            '/' => {
                self.advance();
                Ok(TokenWithPos {
                    token: Token::Slash,
                    position: pos,
                })
            }
            '%' => {
                self.advance();
                Ok(TokenWithPos {
                    token: Token::Percent,
                    position: pos,
                })
            }
            '~' => {
                self.advance();
                Ok(TokenWithPos {
                    token: Token::Tilde,
                    position: pos,
                })
            }
            '=' => {
                self.advance();
                if self.check('=') {
                    self.advance();
                    Ok(TokenWithPos {
                        token: Token::Eq,
                        position: pos,
                    })
                } else {
                    Err(TemplateError::SyntaxError {
                        message: "Expected '==' for equality comparison".to_string(),
                        line: pos.line,
                        column: pos.column,
                        context: String::new(),
                    })
                }
            }
            '!' => {
                self.advance();
                if self.check('=') {
                    self.advance();
                    Ok(TokenWithPos {
                        token: Token::Ne,
                        position: pos,
                    })
                } else {
                    Err(TemplateError::SyntaxError {
                        message: "Expected '!=' for inequality comparison".to_string(),
                        line: pos.line,
                        column: pos.column,
                        context: String::new(),
                    })
                }
            }
            '<' => {
                self.advance();
                if self.check('=') {
                    self.advance();
                    Ok(TokenWithPos {
                        token: Token::Le,
                        position: pos,
                    })
                } else {
                    Ok(TokenWithPos {
                        token: Token::Lt,
                        position: pos,
                    })
                }
            }
            '>' => {
                self.advance();
                if self.check('=') {
                    self.advance();
                    Ok(TokenWithPos {
                        token: Token::Ge,
                        position: pos,
                    })
                } else {
                    Ok(TokenWithPos {
                        token: Token::Gt,
                        position: pos,
                    })
                }
            }
            _ => Err(TemplateError::SyntaxError {
                message: format!("Unexpected character: '{}'", c),
                line: pos.line,
                column: pos.column,
                context: String::new(),
            }),
        }
    }

    fn lex_string(&mut self, start_pos: Position) -> Result<TokenWithPos, TemplateError> {
        let quote = self.advance();
        let mut value = String::new();

        while !self.is_at_end() {
            let c = self.peek().unwrap();
            if c == quote {
                self.advance();
                return Ok(TokenWithPos {
                    token: Token::StringLit(value),
                    position: start_pos,
                });
            }
            if c == '\\' {
                self.advance();
                if let Some(escaped) = self.peek() {
                    match escaped {
                        'n' => value.push('\n'),
                        't' => value.push('\t'),
                        'r' => value.push('\r'),
                        '\\' => value.push('\\'),
                        '"' => value.push('"'),
                        '\'' => value.push('\''),
                        _ => {
                            value.push('\\');
                            value.push(escaped);
                        }
                    }
                    self.advance();
                }
            } else {
                value.push(self.advance());
            }
        }

        Err(TemplateError::UnmatchedDelimiter {
            delimiter: quote.to_string(),
            position: start_pos,
        })
    }

    fn lex_number(&mut self, start_pos: Position) -> Result<TokenWithPos, TemplateError> {
        let mut num_str = String::new();
        let mut is_float = false;

        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                num_str.push(self.advance());
            } else if c == '.' && !is_float {
                if let Some(next) = self.peek_at(1) {
                    if next.is_ascii_digit() {
                        is_float = true;
                        num_str.push(self.advance());
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            } else {
                break;
            }
        }

        if is_float {
            let f: f64 = num_str.parse().map_err(|_| TemplateError::SyntaxError {
                message: format!("Invalid float: {}", num_str),
                line: start_pos.line,
                column: start_pos.column,
                context: String::new(),
            })?;
            Ok(TokenWithPos {
                token: Token::Float(f),
                position: start_pos,
            })
        } else {
            let i: i64 = num_str.parse().map_err(|_| TemplateError::SyntaxError {
                message: format!("Invalid integer: {}", num_str),
                line: start_pos.line,
                column: start_pos.column,
                context: String::new(),
            })?;
            Ok(TokenWithPos {
                token: Token::Integer(i),
                position: start_pos,
            })
        }
    }

    fn lex_identifier(&mut self, start_pos: Position) -> Result<TokenWithPos, TemplateError> {
        let mut ident = String::new();

        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || c == '_' {
                ident.push(self.advance());
            } else {
                break;
            }
        }

        let token = match ident.as_str() {
            "for" => Token::For,
            "in" => Token::In,
            "endfor" => Token::EndFor,
            "if" => Token::If,
            "elif" => Token::Elif,
            "else" => Token::Else,
            "endif" => Token::EndIf,
            "and" => Token::And,
            "or" => Token::Or,
            "not" => Token::Not,
            "true" | "True" => Token::True,
            "false" | "False" => Token::False,
            "null" | "none" | "None" => Token::Null,
            _ => Token::Ident(ident),
        };

        Ok(TokenWithPos {
            token,
            position: start_pos,
        })
    }

    // Public helper methods

    pub fn is_at_end(&self) -> bool {
        self.pos >= self.chars.len()
    }

    pub fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    pub fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    pub fn check(&self, expected: char) -> bool {
        self.peek() == Some(expected)
    }

    pub fn check_str(&self, s: &str) -> bool {
        self.input
            .get(self.pos..)
            .map_or(false, |rest| rest.starts_with(s))
    }

    pub fn check_str_at(&self, offset: usize, s: &str) -> bool {
        self.input
            .get(self.pos + offset..)
            .map_or(false, |rest| rest.starts_with(s))
    }

    pub fn advance(&mut self) -> char {
        let c = self.chars[self.pos];
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        c
    }

    pub fn skip_whitespace(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.advance();
            } else {
                break;
            }
        }
    }

    pub fn current_position(&self) -> Position {
        Position::new(self.line, self.column, self.pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lex_text_only() {
        let mut lexer = Lexer::new("Hello World");
        let tokens = lexer.tokenize().unwrap();
        assert_eq!(tokens.len(), 2);
        assert!(matches!(&tokens[0].token, Token::Text(s) if s == "Hello World"));
    }

    #[test]
    fn lex_simple_variable() {
        let mut lexer = Lexer::new("{{ x }}");
        let tokens = lexer.tokenize().unwrap();
        assert!(matches!(&tokens[0].token, Token::ExprStart { strip: false }));
    }

    #[test]
    fn lex_variable_with_text() {
        let mut lexer = Lexer::new("Hi {{ name }}!");
        let tokens = lexer.tokenize().unwrap();
        assert!(matches!(&tokens[0].token, Token::Text(s) if s == "Hi "));
        assert!(matches!(&tokens[1].token, Token::ExprStart { strip: false }));
    }

    #[test]
    fn lex_control_for() {
        let mut lexer = Lexer::new("{% for x in y %}");
        let tokens = lexer.tokenize().unwrap();
        assert!(matches!(&tokens[0].token, Token::ControlStart { strip: false }));
    }

    #[test]
    fn lex_comment() {
        let mut lexer = Lexer::new("{# comment #}");
        let tokens = lexer.tokenize().unwrap();
        assert!(matches!(&tokens[0].token, Token::CommentContent(s) if s == " comment "));
    }

    #[test]
    fn lex_whitespace_control() {
        let mut lexer = Lexer::new("{%- x -%}");
        let tokens = lexer.tokenize().unwrap();
        assert!(matches!(&tokens[0].token, Token::ControlStart { strip: true }));
    }

    #[test]
    fn lex_string_literal() {
        let mut lexer = Lexer::new("\"hello world\"");
        let result = lexer.lex_inner_token().unwrap();
        assert!(matches!(&result.token, Token::StringLit(s) if s == "hello world"));
    }

    #[test]
    fn lex_number_integer() {
        let mut lexer = Lexer::new("42");
        let result = lexer.lex_inner_token().unwrap();
        assert!(matches!(&result.token, Token::Integer(42)));
    }

    #[test]
    fn lex_number_float() {
        let mut lexer = Lexer::new("3.14");
        let result = lexer.lex_inner_token().unwrap();
        assert!(matches!(&result.token, Token::Float(f) if (*f - 3.14).abs() < 0.001));
    }

    #[test]
    fn lex_operators() {
        let mut lexer = Lexer::new("+ - * / %");
        let t1 = lexer.lex_inner_token().unwrap();
        assert!(matches!(t1.token, Token::Plus));
        lexer.skip_whitespace();
        let t2 = lexer.lex_inner_token().unwrap();
        assert!(matches!(t2.token, Token::Minus));
    }

    #[test]
    fn lex_comparison_operators() {
        let mut lexer = Lexer::new("== != < <= > >=");
        let t1 = lexer.lex_inner_token().unwrap();
        assert!(matches!(t1.token, Token::Eq));
        lexer.skip_whitespace();
        let t2 = lexer.lex_inner_token().unwrap();
        assert!(matches!(t2.token, Token::Ne));
    }

    #[test]
    fn lex_keywords() {
        let tests = vec![
            ("for", Token::For),
            ("in", Token::In),
            ("endfor", Token::EndFor),
            ("if", Token::If),
            ("elif", Token::Elif),
            ("else", Token::Else),
            ("endif", Token::EndIf),
            ("and", Token::And),
            ("or", Token::Or),
            ("not", Token::Not),
            ("true", Token::True),
            ("false", Token::False),
            ("null", Token::Null),
        ];

        for (input, expected) in tests {
            let mut lexer = Lexer::new(input);
            let result = lexer.lex_inner_token().unwrap();
            assert_eq!(result.token, expected, "Failed for input: {}", input);
        }
    }

    #[test]
    fn lex_identifier() {
        let mut lexer = Lexer::new("my_var");
        let result = lexer.lex_inner_token().unwrap();
        assert!(matches!(&result.token, Token::Ident(s) if s == "my_var"));
    }

    #[test]
    fn lex_unclosed_comment() {
        let mut lexer = Lexer::new("{# unclosed");
        let result = lexer.tokenize();
        assert!(result.is_err());
    }

    #[test]
    fn lex_escaped_string() {
        let mut lexer = Lexer::new(r#""hello\nworld""#);
        let result = lexer.lex_inner_token().unwrap();
        assert!(matches!(&result.token, Token::StringLit(s) if s == "hello\nworld"));
    }
}
