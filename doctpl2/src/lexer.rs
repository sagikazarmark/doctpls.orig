//! Lexer for tokenizing template source.

use crate::error::{Position, Result, TemplateError};

/// Token types produced by the lexer
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    /// Raw text outside delimiters
    Text(String),

    /// Start of expression {{ or {{-
    ExprStart { strip: bool },
    /// End of expression }} or -}}
    ExprEnd { strip: bool },

    /// Start of control statement {% or {%-
    CtrlStart { strip: bool },
    /// End of control statement %} or -%}
    CtrlEnd { strip: bool },

    /// Comment content (between {# and #})
    Comment(String),

    /// Identifier (variable name, keyword)
    Ident(String),

    /// Integer literal
    Integer(i64),

    /// Float literal
    Float(f64),

    /// String literal
    String(String),

    /// Boolean true
    True,
    /// Boolean false
    False,
    /// Null/none
    Null,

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

    // Operators
    Pipe,       // |
    Dot,        // .
    Comma,      // ,
    LParen,     // (
    RParen,     // )
    LBracket,   // [
    RBracket,   // ]
    Plus,       // +
    Minus,      // -
    Star,       // *
    Slash,      // /
    Percent,    // %
    Tilde,      // ~ (string concatenation)
    Eq,         // ==
    Ne,         // !=
    Lt,         // <
    Le,         // <=
    Gt,         // >
    Ge,         // >=
    Assign,     // = (used in some contexts)

    /// End of input
    Eof,
}

impl Token {
    pub fn is_keyword(&self) -> bool {
        matches!(
            self,
            Token::For | Token::In | Token::EndFor |
            Token::If | Token::Elif | Token::Else | Token::EndIf |
            Token::And | Token::Or | Token::Not |
            Token::True | Token::False | Token::Null
        )
    }
}

/// A token with position information
#[derive(Debug, Clone)]
pub struct SpannedToken {
    pub token: Token,
    pub position: Position,
}

impl SpannedToken {
    pub fn new(token: Token, position: Position) -> Self {
        Self { token, position }
    }
}

/// Lexer state
pub struct Lexer<'a> {
    input: &'a str,
    chars: std::iter::Peekable<std::str::CharIndices<'a>>,
    position: Position,
    /// Current mode: text or inside delimiters
    mode: LexerMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum LexerMode {
    /// Outside any delimiters, collecting raw text
    Text,
    /// Inside expression {{ ... }}
    Expression,
    /// Inside control statement {% ... %}
    Control,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        Self {
            input,
            chars: input.char_indices().peekable(),
            position: Position::default(),
            mode: LexerMode::Text,
        }
    }

    /// Tokenize the entire input
    pub fn tokenize(&mut self) -> Result<Vec<SpannedToken>> {
        let mut tokens = Vec::new();

        loop {
            let token = self.next_token()?;
            let is_eof = token.token == Token::Eof;
            tokens.push(token);
            if is_eof {
                break;
            }
        }

        Ok(tokens)
    }

    /// Get the next token
    pub fn next_token(&mut self) -> Result<SpannedToken> {
        match self.mode {
            LexerMode::Text => self.lex_text(),
            LexerMode::Expression | LexerMode::Control => self.lex_inside_delimiters(),
        }
    }

    /// Lex text mode (outside delimiters)
    fn lex_text(&mut self) -> Result<SpannedToken> {
        let start_pos = self.position.clone();
        let mut text = String::new();

        while let Some(&(idx, ch)) = self.chars.peek() {
            // Check for delimiter starts
            if ch == '{' {
                let rest = &self.input[idx..];

                if rest.starts_with("{{") || rest.starts_with("{%-") || rest.starts_with("{{-") {
                    if !text.is_empty() {
                        return Ok(SpannedToken::new(Token::Text(text), start_pos));
                    }
                    return self.lex_delimiter_start();
                } else if rest.starts_with("{%") {
                    if !text.is_empty() {
                        return Ok(SpannedToken::new(Token::Text(text), start_pos));
                    }
                    return self.lex_delimiter_start();
                } else if rest.starts_with("{#") {
                    if !text.is_empty() {
                        return Ok(SpannedToken::new(Token::Text(text), start_pos));
                    }
                    return self.lex_comment();
                }
            }

            text.push(ch);
            self.advance();
        }

        if !text.is_empty() {
            Ok(SpannedToken::new(Token::Text(text), start_pos))
        } else {
            Ok(SpannedToken::new(Token::Eof, self.position.clone()))
        }
    }

    /// Lex delimiter start ({{ or {%)
    fn lex_delimiter_start(&mut self) -> Result<SpannedToken> {
        let start_pos = self.position.clone();

        // Consume '{'
        self.advance();

        let second = self.peek_char().ok_or_else(|| {
            TemplateError::UnexpectedEof
        })?;

        match second {
            '{' => {
                self.advance();
                let strip = self.check_and_consume('-');
                self.mode = LexerMode::Expression;
                Ok(SpannedToken::new(Token::ExprStart { strip }, start_pos))
            }
            '%' => {
                self.advance();
                let strip = self.check_and_consume('-');
                self.mode = LexerMode::Control;
                Ok(SpannedToken::new(Token::CtrlStart { strip }, start_pos))
            }
            _ => {
                // Not a delimiter, return as text
                Ok(SpannedToken::new(Token::Text("{".to_string()), start_pos))
            }
        }
    }

    /// Lex a comment {# ... #}
    fn lex_comment(&mut self) -> Result<SpannedToken> {
        let start_pos = self.position.clone();

        // Consume '{#'
        self.advance();
        self.advance();

        let mut content = String::new();

        loop {
            match self.peek_char() {
                None => {
                    return Err(TemplateError::UnmatchedDelimiter {
                        delimiter: "{#".to_string(),
                        position: start_pos,
                    });
                }
                Some('#') => {
                    self.advance();
                    if self.check_and_consume('}') {
                        return Ok(SpannedToken::new(Token::Comment(content.trim().to_string()), start_pos));
                    } else {
                        content.push('#');
                    }
                }
                Some(ch) => {
                    content.push(ch);
                    self.advance();
                }
            }
        }
    }

    /// Lex inside delimiters (expression or control)
    fn lex_inside_delimiters(&mut self) -> Result<SpannedToken> {
        self.skip_whitespace();

        let start_pos = self.position.clone();

        let ch = match self.peek_char() {
            None => return Err(TemplateError::UnexpectedEof),
            Some(ch) => ch,
        };

        // Check for closing delimiters
        if ch == '-' || ch == '%' || ch == '}' {
            if let Some(token) = self.try_lex_delimiter_end()? {
                return Ok(SpannedToken::new(token, start_pos));
            }
        }

        // Operators and punctuation
        match ch {
            '|' => {
                self.advance();
                return Ok(SpannedToken::new(Token::Pipe, start_pos));
            }
            '.' => {
                self.advance();
                return Ok(SpannedToken::new(Token::Dot, start_pos));
            }
            ',' => {
                self.advance();
                return Ok(SpannedToken::new(Token::Comma, start_pos));
            }
            '(' => {
                self.advance();
                return Ok(SpannedToken::new(Token::LParen, start_pos));
            }
            ')' => {
                self.advance();
                return Ok(SpannedToken::new(Token::RParen, start_pos));
            }
            '[' => {
                self.advance();
                return Ok(SpannedToken::new(Token::LBracket, start_pos));
            }
            ']' => {
                self.advance();
                return Ok(SpannedToken::new(Token::RBracket, start_pos));
            }
            '+' => {
                self.advance();
                return Ok(SpannedToken::new(Token::Plus, start_pos));
            }
            '-' => {
                self.advance();
                return Ok(SpannedToken::new(Token::Minus, start_pos));
            }
            '*' => {
                self.advance();
                return Ok(SpannedToken::new(Token::Star, start_pos));
            }
            '/' => {
                self.advance();
                return Ok(SpannedToken::new(Token::Slash, start_pos));
            }
            '~' => {
                self.advance();
                return Ok(SpannedToken::new(Token::Tilde, start_pos));
            }
            '%' => {
                self.advance();
                return Ok(SpannedToken::new(Token::Percent, start_pos));
            }
            '=' => {
                self.advance();
                if self.check_and_consume('=') {
                    return Ok(SpannedToken::new(Token::Eq, start_pos));
                }
                return Ok(SpannedToken::new(Token::Assign, start_pos));
            }
            '!' => {
                self.advance();
                if self.check_and_consume('=') {
                    return Ok(SpannedToken::new(Token::Ne, start_pos));
                }
                return Err(TemplateError::syntax_error(
                    "expected '=' after '!'",
                    start_pos.line,
                    start_pos.column,
                    "!",
                ));
            }
            '<' => {
                self.advance();
                if self.check_and_consume('=') {
                    return Ok(SpannedToken::new(Token::Le, start_pos));
                }
                return Ok(SpannedToken::new(Token::Lt, start_pos));
            }
            '>' => {
                self.advance();
                if self.check_and_consume('=') {
                    return Ok(SpannedToken::new(Token::Ge, start_pos));
                }
                return Ok(SpannedToken::new(Token::Gt, start_pos));
            }
            '"' | '\'' => {
                return self.lex_string(ch);
            }
            _ if ch.is_ascii_digit() => {
                return self.lex_number();
            }
            _ if is_ident_start(ch) => {
                return self.lex_identifier();
            }
            _ => {
                return Err(TemplateError::syntax_error(
                    format!("unexpected character '{}'", ch),
                    start_pos.line,
                    start_pos.column,
                    ch.to_string(),
                ));
            }
        }
    }

    /// Try to lex a closing delimiter
    fn try_lex_delimiter_end(&mut self) -> Result<Option<Token>> {
        let start_idx = self.current_offset();
        let rest = &self.input[start_idx..];

        // Check for -}} or -%}
        if rest.starts_with("-}}") && self.mode == LexerMode::Expression {
            self.advance();
            self.advance();
            self.advance();
            self.mode = LexerMode::Text;
            return Ok(Some(Token::ExprEnd { strip: true }));
        }
        if rest.starts_with("-%}") && self.mode == LexerMode::Control {
            self.advance();
            self.advance();
            self.advance();
            self.mode = LexerMode::Text;
            return Ok(Some(Token::CtrlEnd { strip: true }));
        }

        // Check for }} or %}
        if rest.starts_with("}}") && self.mode == LexerMode::Expression {
            self.advance();
            self.advance();
            self.mode = LexerMode::Text;
            return Ok(Some(Token::ExprEnd { strip: false }));
        }
        if rest.starts_with("%}") && self.mode == LexerMode::Control {
            self.advance();
            self.advance();
            self.mode = LexerMode::Text;
            return Ok(Some(Token::CtrlEnd { strip: false }));
        }

        Ok(None)
    }

    /// Lex a string literal
    fn lex_string(&mut self, quote: char) -> Result<SpannedToken> {
        let start_pos = self.position.clone();
        self.advance(); // consume opening quote

        let mut value = String::new();

        loop {
            match self.peek_char() {
                None => {
                    return Err(TemplateError::syntax_error(
                        "unterminated string literal",
                        start_pos.line,
                        start_pos.column,
                        &value,
                    ));
                }
                Some('\\') => {
                    self.advance();
                    match self.peek_char() {
                        Some('n') => { self.advance(); value.push('\n'); }
                        Some('t') => { self.advance(); value.push('\t'); }
                        Some('r') => { self.advance(); value.push('\r'); }
                        Some('\\') => { self.advance(); value.push('\\'); }
                        Some('"') => { self.advance(); value.push('"'); }
                        Some('\'') => { self.advance(); value.push('\''); }
                        Some(ch) => { self.advance(); value.push(ch); }
                        None => {
                            return Err(TemplateError::syntax_error(
                                "unterminated escape sequence",
                                self.position.line,
                                self.position.column,
                                "\\",
                            ));
                        }
                    }
                }
                Some(ch) if ch == quote => {
                    self.advance();
                    return Ok(SpannedToken::new(Token::String(value), start_pos));
                }
                Some(ch) => {
                    self.advance();
                    value.push(ch);
                }
            }
        }
    }

    /// Lex a number (integer or float)
    fn lex_number(&mut self) -> Result<SpannedToken> {
        let start_pos = self.position.clone();
        let mut num_str = String::new();
        let mut is_float = false;

        // Handle negative sign (already handled in lex_inside_delimiters as Minus token)

        // Integer part
        while let Some(ch) = self.peek_char() {
            if ch.is_ascii_digit() {
                num_str.push(ch);
                self.advance();
            } else {
                break;
            }
        }

        // Decimal part
        if self.peek_char() == Some('.') {
            // Look ahead to see if it's a float or a method call
            let next_idx = self.current_offset() + 1;
            if next_idx < self.input.len() {
                let next_char = self.input[next_idx..].chars().next();
                if let Some(ch) = next_char {
                    if ch.is_ascii_digit() {
                        is_float = true;
                        num_str.push('.');
                        self.advance();

                        while let Some(ch) = self.peek_char() {
                            if ch.is_ascii_digit() {
                                num_str.push(ch);
                                self.advance();
                            } else {
                                break;
                            }
                        }
                    }
                }
            }
        }

        // Exponent part
        if let Some('e' | 'E') = self.peek_char() {
            is_float = true;
            num_str.push('e');
            self.advance();

            if let Some('+' | '-') = self.peek_char() {
                num_str.push(self.peek_char().unwrap());
                self.advance();
            }

            while let Some(ch) = self.peek_char() {
                if ch.is_ascii_digit() {
                    num_str.push(ch);
                    self.advance();
                } else {
                    break;
                }
            }
        }

        if is_float {
            let value: f64 = num_str.parse().map_err(|_| {
                TemplateError::syntax_error(
                    format!("invalid float literal: {}", num_str),
                    start_pos.line,
                    start_pos.column,
                    &num_str,
                )
            })?;
            Ok(SpannedToken::new(Token::Float(value), start_pos))
        } else {
            let value: i64 = num_str.parse().map_err(|_| {
                TemplateError::syntax_error(
                    format!("invalid integer literal: {}", num_str),
                    start_pos.line,
                    start_pos.column,
                    &num_str,
                )
            })?;
            Ok(SpannedToken::new(Token::Integer(value), start_pos))
        }
    }

    /// Lex an identifier or keyword
    fn lex_identifier(&mut self) -> Result<SpannedToken> {
        let start_pos = self.position.clone();
        let mut ident = String::new();

        while let Some(ch) = self.peek_char() {
            if is_ident_continue(ch) {
                ident.push(ch);
                self.advance();
            } else {
                break;
            }
        }

        // Check for keywords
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

        Ok(SpannedToken::new(token, start_pos))
    }

    /// Peek at current character
    fn peek_char(&mut self) -> Option<char> {
        self.chars.peek().map(|&(_, ch)| ch)
    }

    /// Advance to next character
    fn advance(&mut self) {
        if let Some((_, ch)) = self.chars.next() {
            self.position.offset += ch.len_utf8();
            if ch == '\n' {
                self.position.line += 1;
                self.position.column = 1;
            } else {
                self.position.column += 1;
            }
        }
    }

    /// Skip whitespace
    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek_char() {
            if ch.is_whitespace() {
                self.advance();
            } else {
                break;
            }
        }
    }

    /// Check and consume a character if it matches
    fn check_and_consume(&mut self, expected: char) -> bool {
        if self.peek_char() == Some(expected) {
            self.advance();
            true
        } else {
            false
        }
    }

    /// Get current byte offset
    fn current_offset(&mut self) -> usize {
        self.chars.peek().map(|&(idx, _)| idx).unwrap_or(self.input.len())
    }
}

/// Check if character can start an identifier
fn is_ident_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_'
}

/// Check if character can continue an identifier
fn is_ident_continue(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokenize(input: &str) -> Vec<Token> {
        let mut lexer = Lexer::new(input);
        lexer.tokenize().unwrap().into_iter().map(|st| st.token).collect()
    }

    #[test]
    fn test_lex_text_only() {
        let tokens = tokenize("Hello World");
        assert_eq!(tokens, vec![Token::Text("Hello World".to_string()), Token::Eof]);
    }

    #[test]
    fn test_lex_simple_variable() {
        let tokens = tokenize("{{ x }}");
        assert_eq!(tokens, vec![
            Token::ExprStart { strip: false },
            Token::Ident("x".to_string()),
            Token::ExprEnd { strip: false },
            Token::Eof,
        ]);
    }

    #[test]
    fn test_lex_variable_with_text() {
        let tokens = tokenize("Hi {{ name }}!");
        assert_eq!(tokens, vec![
            Token::Text("Hi ".to_string()),
            Token::ExprStart { strip: false },
            Token::Ident("name".to_string()),
            Token::ExprEnd { strip: false },
            Token::Text("!".to_string()),
            Token::Eof,
        ]);
    }

    #[test]
    fn test_lex_control_for() {
        let tokens = tokenize("{% for x in items %}");
        assert_eq!(tokens, vec![
            Token::CtrlStart { strip: false },
            Token::For,
            Token::Ident("x".to_string()),
            Token::In,
            Token::Ident("items".to_string()),
            Token::CtrlEnd { strip: false },
            Token::Eof,
        ]);
    }

    #[test]
    fn test_lex_control_if() {
        let tokens = tokenize("{% if cond %}");
        assert_eq!(tokens, vec![
            Token::CtrlStart { strip: false },
            Token::If,
            Token::Ident("cond".to_string()),
            Token::CtrlEnd { strip: false },
            Token::Eof,
        ]);
    }

    #[test]
    fn test_lex_comment() {
        let tokens = tokenize("{# this is a comment #}");
        assert_eq!(tokens, vec![
            Token::Comment("this is a comment".to_string()),
            Token::Eof,
        ]);
    }

    #[test]
    fn test_lex_filter_chain() {
        let tokens = tokenize("{{ x | a | b }}");
        assert_eq!(tokens, vec![
            Token::ExprStart { strip: false },
            Token::Ident("x".to_string()),
            Token::Pipe,
            Token::Ident("a".to_string()),
            Token::Pipe,
            Token::Ident("b".to_string()),
            Token::ExprEnd { strip: false },
            Token::Eof,
        ]);
    }

    #[test]
    fn test_lex_filter_with_args() {
        let tokens = tokenize("{{ x | f(1, 2) }}");
        assert_eq!(tokens, vec![
            Token::ExprStart { strip: false },
            Token::Ident("x".to_string()),
            Token::Pipe,
            Token::Ident("f".to_string()),
            Token::LParen,
            Token::Integer(1),
            Token::Comma,
            Token::Integer(2),
            Token::RParen,
            Token::ExprEnd { strip: false },
            Token::Eof,
        ]);
    }

    #[test]
    fn test_lex_whitespace_control() {
        let tokens = tokenize("{%- x -%}");
        assert_eq!(tokens, vec![
            Token::CtrlStart { strip: true },
            Token::Ident("x".to_string()),
            Token::CtrlEnd { strip: true },
            Token::Eof,
        ]);
    }

    #[test]
    fn test_lex_string_double_quotes() {
        let tokens = tokenize(r#"{{ "hello" }}"#);
        assert_eq!(tokens, vec![
            Token::ExprStart { strip: false },
            Token::String("hello".to_string()),
            Token::ExprEnd { strip: false },
            Token::Eof,
        ]);
    }

    #[test]
    fn test_lex_string_single_quotes() {
        let tokens = tokenize("{{ 'hello' }}");
        assert_eq!(tokens, vec![
            Token::ExprStart { strip: false },
            Token::String("hello".to_string()),
            Token::ExprEnd { strip: false },
            Token::Eof,
        ]);
    }

    #[test]
    fn test_lex_string_escape() {
        let tokens = tokenize(r#"{{ "he said \"hi\"" }}"#);
        assert_eq!(tokens, vec![
            Token::ExprStart { strip: false },
            Token::String("he said \"hi\"".to_string()),
            Token::ExprEnd { strip: false },
            Token::Eof,
        ]);
    }

    #[test]
    fn test_lex_numbers() {
        let tokens = tokenize("{{ 42 }}");
        assert_eq!(tokens[1], Token::Integer(42));

        let tokens = tokenize("{{ 3.14 }}");
        assert_eq!(tokens[1], Token::Float(3.14));
    }

    #[test]
    fn test_lex_comparison_operators() {
        let tokens = tokenize("{{ a == b }}");
        assert!(tokens.contains(&Token::Eq));

        let tokens = tokenize("{{ a != b }}");
        assert!(tokens.contains(&Token::Ne));

        let tokens = tokenize("{{ a < b }}");
        assert!(tokens.contains(&Token::Lt));

        let tokens = tokenize("{{ a <= b }}");
        assert!(tokens.contains(&Token::Le));

        let tokens = tokenize("{{ a > b }}");
        assert!(tokens.contains(&Token::Gt));

        let tokens = tokenize("{{ a >= b }}");
        assert!(tokens.contains(&Token::Ge));
    }

    #[test]
    fn test_lex_logical_operators() {
        let tokens = tokenize("{% if a and b %}");
        assert!(tokens.contains(&Token::And));

        let tokens = tokenize("{% if a or b %}");
        assert!(tokens.contains(&Token::Or));

        let tokens = tokenize("{% if not a %}");
        assert!(tokens.contains(&Token::Not));
    }

    #[test]
    fn test_lex_nested_path() {
        let tokens = tokenize("{{ user.profile.name }}");
        assert_eq!(tokens, vec![
            Token::ExprStart { strip: false },
            Token::Ident("user".to_string()),
            Token::Dot,
            Token::Ident("profile".to_string()),
            Token::Dot,
            Token::Ident("name".to_string()),
            Token::ExprEnd { strip: false },
            Token::Eof,
        ]);
    }

    #[test]
    fn test_lex_array_index() {
        let tokens = tokenize("{{ items[0] }}");
        assert_eq!(tokens, vec![
            Token::ExprStart { strip: false },
            Token::Ident("items".to_string()),
            Token::LBracket,
            Token::Integer(0),
            Token::RBracket,
            Token::ExprEnd { strip: false },
            Token::Eof,
        ]);
    }

    #[test]
    fn test_lex_empty_input() {
        let tokens = tokenize("");
        assert_eq!(tokens, vec![Token::Eof]);
    }

    #[test]
    fn test_lex_unicode_identifier() {
        let tokens = tokenize("{{ name }}");
        assert_eq!(tokens[1], Token::Ident("name".to_string()));
    }

    #[test]
    fn test_lex_consecutive_expressions() {
        let tokens = tokenize("{{ a }}{{ b }}");
        assert_eq!(tokens.len(), 7); // 2 complete expressions + Eof
    }

    #[test]
    fn test_lex_unclosed_expression_error() {
        let mut lexer = Lexer::new("{{ x");
        let result = lexer.tokenize();
        assert!(result.is_err());
    }
}
