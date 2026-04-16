//! XML normalization for fragmented template expressions.
//!
//! Word often splits text across multiple XML runs, which can fragment
//! template expressions like `{{ customer.name }}`. This module merges
//! those fragments back together.

use crate::error::{Result, TemplateError};

/// Represents a template expression found in text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expression {
    /// Start position in the concatenated text.
    pub start: usize,
    /// End position (exclusive) in the concatenated text.
    pub end: usize,
    /// The full expression text including delimiters.
    pub text: String,
    /// Type of expression.
    pub kind: ExpressionKind,
}

/// The type of template expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpressionKind {
    /// Output expression: `{{ ... }}`
    Output,
    /// Control flow: `{% ... %}`
    Control,
    /// Comment: `{# ... #}`
    Comment,
}

/// Finds template expressions in text, handling nested braces and string literals.
pub fn find_expressions(text: &str) -> Result<Vec<Expression>> {
    let mut expressions = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        if i + 1 < len && chars[i] == '{' {
            let next = chars[i + 1];
            let (kind, end_delim) = match next {
                '{' => (ExpressionKind::Output, "}}"),
                '%' => (ExpressionKind::Control, "%}"),
                '#' => (ExpressionKind::Comment, "#}"),
                _ => {
                    i += 1;
                    continue;
                }
            };

            let start_pos = i;
            let inner_start = i + 2;

            // Find the closing delimiter
            if let Some(end_offset) = find_closing_delimiter(&chars[inner_start..], end_delim) {
                let end_pos = inner_start + end_offset + end_delim.len();
                let expr_text: String = chars[start_pos..end_pos].iter().collect();

                expressions.push(Expression {
                    start: start_pos,
                    end: end_pos,
                    text: expr_text,
                    kind,
                });

                i = end_pos;
            } else {
                // Unclosed delimiter - report error with context
                return Err(TemplateError::unclosed_delimiter(text, start_pos, 50));
            }
        } else {
            i += 1;
        }
    }

    Ok(expressions)
}

/// Finds the closing delimiter, handling nested braces and string literals.
fn find_closing_delimiter(chars: &[char], pattern: &str) -> Option<usize> {
    let pattern_chars: Vec<char> = pattern.chars().collect();
    let mut in_string = false;
    let mut string_char = ' ';
    let mut escape_next = false;
    let mut brace_depth = 0;
    let mut paren_depth = 0;
    let mut bracket_depth = 0;

    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];

        // Handle escape sequences in strings
        if escape_next {
            escape_next = false;
            i += 1;
            continue;
        }

        if in_string {
            if ch == '\\' {
                escape_next = true;
            } else if ch == string_char {
                in_string = false;
            }
            i += 1;
            continue;
        }

        // Track string literals
        if ch == '"' || ch == '\'' {
            in_string = true;
            string_char = ch;
            i += 1;
            continue;
        }

        // Track nested structures
        match ch {
            '(' => paren_depth += 1,
            ')' if paren_depth > 0 => paren_depth -= 1,
            '[' => bracket_depth += 1,
            ']' if bracket_depth > 0 => bracket_depth -= 1,
            '{' => brace_depth += 1,
            '}' if brace_depth > 0 => brace_depth -= 1,
            _ => {}
        }

        // Match closing delimiter only at depth 0
        if brace_depth == 0 && paren_depth == 0 && bracket_depth == 0 {
            if i + pattern_chars.len() <= chars.len() {
                let matches = pattern_chars
                    .iter()
                    .enumerate()
                    .all(|(j, &pc)| chars[i + j] == pc);
                if matches {
                    return Some(i);
                }
            }
        }

        i += 1;
    }

    None
}

/// Represents a text run within a paragraph.
#[derive(Debug, Clone)]
pub struct TextRun {
    /// Index of this run in the paragraph.
    pub index: usize,
    /// Start position of this run's text in the concatenated text.
    pub text_start: usize,
    /// End position of this run's text in the concatenated text.
    pub text_end: usize,
    /// The text content of this run.
    pub text: String,
    /// Whether this run has been merged into another.
    pub merged: bool,
}

/// Determines which runs an expression spans.
pub fn expression_spans_runs(expr: &Expression, runs: &[TextRun]) -> Vec<usize> {
    runs.iter()
        .filter(|r| {
            // Expression overlaps with this run
            expr.start < r.text_end && expr.end > r.text_start
        })
        .map(|r| r.index)
        .collect()
}

/// Checks if an expression spans multiple runs.
pub fn expression_spans_multiple_runs(expr: &Expression, runs: &[TextRun]) -> bool {
    expression_spans_runs(expr, runs).len() > 1
}

/// Information needed to merge runs for a single expression.
#[derive(Debug)]
pub struct MergeInstruction {
    /// Indices of runs to merge.
    pub run_indices: Vec<usize>,
    /// The complete expression text.
    pub expression_text: String,
    /// Position where this expression starts within the first run.
    pub start_offset_in_first_run: usize,
    /// Position where this expression ends within the last run.
    pub end_offset_in_last_run: usize,
}

/// Calculates merge instructions for expressions spanning multiple runs.
pub fn calculate_merge_instructions(
    expressions: &[Expression],
    runs: &[TextRun],
) -> Vec<MergeInstruction> {
    let mut instructions = Vec::new();

    for expr in expressions {
        let spanning_runs = expression_spans_runs(expr, runs);
        if spanning_runs.len() > 1 {
            // Find runs by their index value, not array position
            // (run indices may have gaps due to empty runs being skipped)
            let first_idx = spanning_runs[0];
            let last_idx = *spanning_runs.last().unwrap();

            let first_run = match runs.iter().find(|r| r.index == first_idx) {
                Some(r) => r,
                None => continue,
            };
            let last_run = match runs.iter().find(|r| r.index == last_idx) {
                Some(r) => r,
                None => continue,
            };

            let start_offset = expr.start.saturating_sub(first_run.text_start);
            let end_offset = expr.end.saturating_sub(last_run.text_start);

            instructions.push(MergeInstruction {
                run_indices: spanning_runs,
                expression_text: expr.text.clone(),
                start_offset_in_first_run: start_offset,
                end_offset_in_last_run: end_offset,
            });
        }
    }

    instructions
}

/// Checks if text contains any template markers.
pub fn contains_template_markers(text: &str) -> bool {
    text.contains("{{") || text.contains("{%") || text.contains("{#")
}

/// Checks if text is control-only (contains only control tags and whitespace).
pub fn is_control_only(text: &str) -> bool {
    // Remove all control tags
    let without_control = remove_control_tags(text);
    // Check if only whitespace remains
    without_control.trim().is_empty()
}

/// Removes all control tags from text, leaving other content.
pub fn remove_control_tags(text: &str) -> String {
    let mut result = text.to_string();
    let chars: Vec<char> = text.chars().collect();
    let mut removals = Vec::new();

    let mut i = 0;
    while i < chars.len() {
        if i + 1 < chars.len() && chars[i] == '{' && chars[i + 1] == '%' {
            let start = i;
            if let Some(end_offset) = find_closing_delimiter(&chars[i + 2..], "%}") {
                let end = i + 2 + end_offset + 2;
                removals.push((start, end));
                i = end;
                continue;
            }
        }
        i += 1;
    }

    // Apply removals in reverse order to maintain positions
    for (start, end) in removals.into_iter().rev() {
        let start_byte = chars[..start].iter().collect::<String>().len();
        let end_byte = chars[..end].iter().collect::<String>().len();
        result.replace_range(start_byte..end_byte, "");
    }

    result
}

/// Checks if text contains output expressions.
pub fn contains_output_expressions(text: &str) -> bool {
    if let Ok(exprs) = find_expressions(text) {
        exprs.iter().any(|e| e.kind == ExpressionKind::Output)
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_find_simple_expression() {
        let text = "Hello {{ name }}!";
        let exprs = find_expressions(text).unwrap();
        assert_eq!(exprs.len(), 1);
        assert_eq!(exprs[0].text, "{{ name }}");
        assert_eq!(exprs[0].kind, ExpressionKind::Output);
    }

    #[test]
    fn test_find_control_expression() {
        let text = "{% for item in items %}";
        let exprs = find_expressions(text).unwrap();
        assert_eq!(exprs.len(), 1);
        assert_eq!(exprs[0].text, "{% for item in items %}");
        assert_eq!(exprs[0].kind, ExpressionKind::Control);
    }

    #[test]
    fn test_find_nested_braces() {
        let text = "{{ items | default([]) }}";
        let exprs = find_expressions(text).unwrap();
        assert_eq!(exprs.len(), 1);
        assert_eq!(exprs[0].text, "{{ items | default([]) }}");
    }

    #[test]
    fn test_find_string_with_delimiter() {
        let text = r#"{{ "hello }}" }}"#;
        let exprs = find_expressions(text).unwrap();
        assert_eq!(exprs.len(), 1);
        assert_eq!(exprs[0].text, r#"{{ "hello }}" }}"#);
    }

    #[test]
    fn test_find_multiple_expressions() {
        let text = "{{ a }} and {{ b }}";
        let exprs = find_expressions(text).unwrap();
        assert_eq!(exprs.len(), 2);
        assert_eq!(exprs[0].text, "{{ a }}");
        assert_eq!(exprs[1].text, "{{ b }}");
    }

    #[test]
    fn test_is_control_only() {
        assert!(is_control_only("{% for item in items %}"));
        assert!(is_control_only("  {% if true %}  "));
        assert!(is_control_only("{% endfor %}"));
        assert!(!is_control_only("{{ name }}"));
        assert!(!is_control_only("{% for item in items %} text"));
        assert!(!is_control_only("Hello world"));
    }

    #[test]
    fn test_contains_template_markers() {
        assert!(contains_template_markers("{{ name }}"));
        assert!(contains_template_markers("{% if %}"));
        assert!(contains_template_markers("{# comment #}"));
        assert!(!contains_template_markers("plain text"));
    }

    #[test]
    fn test_expression_spanning() {
        let runs = vec![
            TextRun {
                index: 0,
                text_start: 0,
                text_end: 3,
                text: "{{ ".to_string(),
                merged: false,
            },
            TextRun {
                index: 1,
                text_start: 3,
                text_end: 7,
                text: "name".to_string(),
                merged: false,
            },
            TextRun {
                index: 2,
                text_start: 7,
                text_end: 10,
                text: " }}".to_string(),
                merged: false,
            },
        ];

        let expr = Expression {
            start: 0,
            end: 10,
            text: "{{ name }}".to_string(),
            kind: ExpressionKind::Output,
        };

        assert!(expression_spans_multiple_runs(&expr, &runs));
        assert_eq!(expression_spans_runs(&expr, &runs), vec![0, 1, 2]);
    }
}

#[test]
fn test_whitespace_control_syntax() {
    // Test basic whitespace control
    let text = "{{- client.name -}}";
    let exprs = find_expressions(text).unwrap();
    assert_eq!(exprs.len(), 1);
    assert_eq!(exprs[0].text, "{{- client.name -}}");
    
    // Test with surrounding text
    let text2 = "Hello {{- name -}} world";
    let exprs2 = find_expressions(text2).unwrap();
    assert_eq!(exprs2.len(), 1);
    assert_eq!(exprs2[0].text, "{{- name -}}");
}
