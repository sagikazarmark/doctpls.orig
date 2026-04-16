//! Expression detection for template syntax.
//!
//! Finds `{{ }}`, `{% %}`, and `{# #}` expressions in text,
//! properly handling nested braces and string literals.

use crate::error::ErrorLocation;
use crate::TemplateError;

/// Convert a byte position to line and column numbers (1-indexed)
fn byte_position_to_line_column(text: &str, byte_pos: usize) -> (usize, usize) {
    let mut line = 1;
    let mut column = 1;
    let mut current_pos = 0;

    for c in text.chars() {
        if current_pos >= byte_pos {
            break;
        }
        if c == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
        current_pos += c.len_utf8();
    }

    (line, column)
}

/// Extract surrounding context around a position
fn extract_context(text: &str, pos: usize, context_chars: usize) -> String {
    let start = pos.saturating_sub(context_chars);
    let end = (pos + context_chars).min(text.len());

    // Find safe char boundaries
    let start = text
        .char_indices()
        .find(|(i, _)| *i >= start)
        .map(|(i, _)| i)
        .unwrap_or(0);
    let end = text
        .char_indices()
        .find(|(i, _)| *i >= end)
        .map(|(i, _)| i)
        .unwrap_or(text.len());

    let mut context = String::new();
    if start > 0 {
        context.push_str("...");
    }
    context.push_str(&text[start..end]);
    if end < text.len() {
        context.push_str("...");
    }
    context
}

/// Type of template delimiter
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelimiterType {
    /// Output expression: `{{ }}`
    Expression,
    /// Control statement: `{% %}`
    Control,
    /// Comment: `{# #}`
    Comment,
}

/// A template expression found in text
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expression {
    /// Start byte offset in the text (inclusive)
    pub start: usize,
    /// End byte offset in the text (exclusive)
    pub end: usize,
    /// The type of delimiter
    pub delimiter_type: DelimiterType,
}

impl Expression {
    /// Returns the length of the expression in bytes
    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.end - self.start
    }

    /// Returns true if the expression is empty (should never happen for valid expressions)
    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.end <= self.start
    }
}

/// Find all template expressions in the given text.
///
/// Returns expressions in order of appearance. Properly handles:
/// - Nested braces: `{{ items | default([]) }}`
/// - String literals: `{{ "hello }}" }}`
/// - Escaped characters in strings: `{{ "say \"hi\"" }}`
///
/// # Errors
///
/// Returns `TemplateError::UnclosedDelimiter` if an opening delimiter has no matching close.
pub fn find_expressions(text: &str) -> Result<Vec<Expression>, TemplateError> {
    let mut expressions = Vec::new();
    let bytes = text.as_bytes();
    let mut pos = 0;

    while pos < bytes.len() {
        // Look for opening delimiters: {{, {%, {#
        if let Some((offset, delimiter_type)) = find_opening_delimiter(&bytes[pos..]) {
            let abs_start = pos + offset;

            // Find matching closing delimiter
            let close_pattern = match delimiter_type {
                DelimiterType::Expression => b"}}",
                DelimiterType::Control => b"%}",
                DelimiterType::Comment => b"#}",
            };

            let search_start = abs_start + 2; // Skip opening delimiter
            if search_start >= bytes.len() {
                let (line, column) = byte_position_to_line_column(text, abs_start);
                let context = extract_context(text, abs_start, 20);
                return Err(TemplateError::UnclosedDelimiter {
                    delimiter: String::from_utf8_lossy(&bytes[abs_start..abs_start + 2])
                        .to_string(),
                    position: abs_start,
                    location: Some(ErrorLocation::at_position(line, column).with_context(context)),
                });
            }

            match find_closing_delimiter(&bytes[search_start..], close_pattern) {
                Some(end_rel) => {
                    let abs_end = search_start + end_rel + 2; // Include closing delimiter
                    expressions.push(Expression {
                        start: abs_start,
                        end: abs_end,
                        delimiter_type,
                    });
                    pos = abs_end;
                }
                None => {
                    let (line, column) = byte_position_to_line_column(text, abs_start);
                    let context = extract_context(text, abs_start, 20);
                    return Err(TemplateError::UnclosedDelimiter {
                        delimiter: String::from_utf8_lossy(&bytes[abs_start..abs_start + 2])
                            .to_string(),
                        position: abs_start,
                        location: Some(
                            ErrorLocation::at_position(line, column).with_context(context),
                        ),
                    });
                }
            }
        } else {
            break;
        }
    }

    Ok(expressions)
}

/// Find the first opening delimiter in the byte slice.
/// Returns the offset and delimiter type if found.
fn find_opening_delimiter(bytes: &[u8]) -> Option<(usize, DelimiterType)> {
    for i in 0..bytes.len().saturating_sub(1) {
        if bytes[i] == b'{' {
            match bytes.get(i + 1) {
                Some(b'{') => return Some((i, DelimiterType::Expression)),
                Some(b'%') => return Some((i, DelimiterType::Control)),
                Some(b'#') => return Some((i, DelimiterType::Comment)),
                _ => {}
            }
        }
    }
    None
}

/// Find the closing delimiter, respecting nested braces and string literals.
/// Returns the byte offset of the start of the closing delimiter.
fn find_closing_delimiter(bytes: &[u8], pattern: &[u8]) -> Option<usize> {
    let mut in_string = false;
    let mut string_char: u8 = 0;
    let mut brace_depth: i32 = 0;
    let mut pos = 0;

    while pos < bytes.len() {
        let ch = bytes[pos];

        // Handle string literals
        if !in_string && (ch == b'"' || ch == b'\'') {
            in_string = true;
            string_char = ch;
            pos += 1;
            continue;
        }

        if in_string {
            if ch == b'\\' && pos + 1 < bytes.len() {
                pos += 2; // Skip escaped character
                continue;
            }
            if ch == string_char {
                in_string = false;
            }
            pos += 1;
            continue;
        }

        // Track nested braces/brackets/parens
        match ch {
            b'(' | b'[' | b'{' => brace_depth += 1,
            b')' | b']' | b'}' if brace_depth > 0 => brace_depth -= 1,
            _ => {}
        }

        // Only match closing delimiter at depth 0
        if brace_depth == 0 && pos + pattern.len() <= bytes.len() {
            if &bytes[pos..pos + pattern.len()] == pattern {
                return Some(pos);
            }
        }

        pos += 1;
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    mod find_expressions_tests {
        use super::*;

        #[test]
        fn simple_expression() {
            let exprs = find_expressions("{{ name }}").unwrap();
            assert_eq!(exprs.len(), 1);
            assert_eq!(exprs[0].start, 0);
            assert_eq!(exprs[0].end, 10);
            assert_eq!(exprs[0].delimiter_type, DelimiterType::Expression);
        }

        #[test]
        fn simple_control() {
            let exprs = find_expressions("{% for x in items %}").unwrap();
            assert_eq!(exprs.len(), 1);
            assert_eq!(exprs[0].delimiter_type, DelimiterType::Control);
        }

        #[test]
        fn simple_comment() {
            let exprs = find_expressions("{# comment #}").unwrap();
            assert_eq!(exprs.len(), 1);
            assert_eq!(exprs[0].delimiter_type, DelimiterType::Comment);
        }

        #[test]
        fn multiple_expressions() {
            let text = "Hello {{ name }}, you have {{ count }} items";
            let exprs = find_expressions(text).unwrap();
            assert_eq!(exprs.len(), 2);
            // "Hello " is 6 chars, so first {{ starts at 6
            assert_eq!(exprs[0].start, 6);
            // "{{ name }}" is 10 chars, so ends at 16
            assert_eq!(exprs[0].end, 16);
            // ", you have " is 11 chars after position 16, so second {{ starts at 27
            assert_eq!(exprs[1].start, 27);
            // "{{ count }}" is 11 chars, so ends at 38
            assert_eq!(exprs[1].end, 38);
        }

        #[test]
        fn nested_braces() {
            let exprs = find_expressions("{{ items | default([]) }}").unwrap();
            assert_eq!(exprs.len(), 1);
            assert_eq!(exprs[0].end, 25);
        }

        #[test]
        fn nested_dict() {
            let exprs = find_expressions("{{ items | default({}) }}").unwrap();
            assert_eq!(exprs.len(), 1);
            assert_eq!(exprs[0].end, 25);
        }

        #[test]
        fn nested_parens() {
            let exprs = find_expressions("{{ func(a, b) }}").unwrap();
            assert_eq!(exprs.len(), 1);
            assert_eq!(exprs[0].end, 16);
        }

        #[test]
        fn string_with_closing_delimiter() {
            let text = r#"{{ "hello }}" }}"#;
            let exprs = find_expressions(text).unwrap();
            assert_eq!(exprs.len(), 1);
            // The expression should include the whole thing, not stop at the first }}
            // Text is: {{ "hello }}" }} which is 16 characters (0-15)
            assert_eq!(exprs[0].end, text.len());
        }

        #[test]
        fn string_with_escaped_quote() {
            let exprs = find_expressions(r#"{{ "say \"hi\"" }}"#).unwrap();
            assert_eq!(exprs.len(), 1);
            assert_eq!(exprs[0].end, 18);
        }

        #[test]
        fn single_quoted_string() {
            let exprs = find_expressions("{{ 'hello }}' }}").unwrap();
            assert_eq!(exprs.len(), 1);
            assert_eq!(exprs[0].end, 16);
        }

        #[test]
        fn mixed_delimiters() {
            let exprs =
                find_expressions("{% for x in items %}{{ x }}{# comment #}{% endfor %}").unwrap();
            assert_eq!(exprs.len(), 4);
            assert_eq!(exprs[0].delimiter_type, DelimiterType::Control);
            assert_eq!(exprs[1].delimiter_type, DelimiterType::Expression);
            assert_eq!(exprs[2].delimiter_type, DelimiterType::Comment);
            assert_eq!(exprs[3].delimiter_type, DelimiterType::Control);
        }

        #[test]
        fn no_expressions() {
            let exprs = find_expressions("plain text").unwrap();
            assert_eq!(exprs.len(), 0);
        }

        #[test]
        fn text_with_single_brace() {
            let exprs = find_expressions("a { b } c").unwrap();
            assert_eq!(exprs.len(), 0);
        }

        #[test]
        fn unclosed_expression_returns_error() {
            let result = find_expressions("{{ unclosed");
            assert!(result.is_err());
            match result {
                Err(TemplateError::UnclosedDelimiter {
                    delimiter,
                    position,
                    location,
                }) => {
                    assert_eq!(delimiter, "{{");
                    assert_eq!(position, 0);
                    // Should have location info
                    assert!(location.is_some());
                    let loc = location.unwrap();
                    assert_eq!(loc.line, Some(1));
                    assert_eq!(loc.column, Some(1));
                }
                _ => panic!("Expected UnclosedDelimiter error"),
            }
        }

        #[test]
        fn unclosed_control_returns_error() {
            let result = find_expressions("{% for x in");
            assert!(result.is_err());
        }

        #[test]
        fn complex_filter_chain() {
            let exprs =
                find_expressions("{{ items | map('name') | join(', ') | default('none') }}")
                    .unwrap();
            assert_eq!(exprs.len(), 1);
            assert_eq!(exprs[0].end, 56);
        }

        #[test]
        fn expression_at_end_of_text() {
            let exprs = find_expressions("prefix {{ x }}").unwrap();
            assert_eq!(exprs.len(), 1);
            assert_eq!(exprs[0].start, 7);
            assert_eq!(exprs[0].end, 14);
        }

        #[test]
        fn adjacent_expressions() {
            let exprs = find_expressions("{{ a }}{{ b }}").unwrap();
            assert_eq!(exprs.len(), 2);
            assert_eq!(exprs[0].end, 7);
            assert_eq!(exprs[1].start, 7);
        }

        #[test]
        fn deeply_nested_braces() {
            let exprs = find_expressions("{{ func(a, [b, {c: d}]) }}").unwrap();
            assert_eq!(exprs.len(), 1);
            assert_eq!(exprs[0].end, 26);
        }
    }

    mod expression_tests {
        use super::*;

        #[test]
        fn len_returns_correct_value() {
            let expr = Expression {
                start: 5,
                end: 15,
                delimiter_type: DelimiterType::Expression,
            };
            assert_eq!(expr.len(), 10);
        }

        #[test]
        fn is_empty_returns_false_for_valid() {
            let expr = Expression {
                start: 0,
                end: 10,
                delimiter_type: DelimiterType::Expression,
            };
            assert!(!expr.is_empty());
        }
    }
}
