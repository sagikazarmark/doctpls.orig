//! String filters for templates.

use crate::error::{Result, TemplateError};
use crate::value::{Number, Value};

/// Convert to lowercase
pub fn lower(value: Value) -> Result<Value> {
    let s = value_to_string(&value)?;
    Ok(Value::String(s.to_lowercase()))
}

/// Convert to uppercase
pub fn upper(value: Value) -> Result<Value> {
    let s = value_to_string(&value)?;
    Ok(Value::String(s.to_uppercase()))
}

/// Capitalize first character
pub fn capitalize(value: Value) -> Result<Value> {
    let s = value_to_string(&value)?;
    if s.is_empty() {
        return Ok(Value::String(s));
    }
    let mut chars = s.chars();
    let first = chars.next().unwrap().to_uppercase();
    let rest: String = chars.collect::<String>().to_lowercase();
    Ok(Value::String(format!("{}{}", first, rest)))
}

/// Convert to title case
pub fn title(value: Value) -> Result<Value> {
    let s = value_to_string(&value)?;
    let result = s
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => {
                    let rest: String = chars.collect::<String>().to_lowercase();
                    format!("{}{}", first.to_uppercase(), rest)
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    Ok(Value::String(result))
}

/// Trim whitespace from both ends
pub fn trim(value: Value) -> Result<Value> {
    let s = value_to_string(&value)?;
    Ok(Value::String(s.trim().to_string()))
}

/// Trim whitespace from start
pub fn trim_start(value: Value) -> Result<Value> {
    let s = value_to_string(&value)?;
    Ok(Value::String(s.trim_start().to_string()))
}

/// Trim whitespace from end
pub fn trim_end(value: Value) -> Result<Value> {
    let s = value_to_string(&value)?;
    Ok(Value::String(s.trim_end().to_string()))
}

/// Truncate string to length, with optional suffix
pub fn truncate(value: Value, args: Vec<Value>) -> Result<Value> {
    let s = value_to_string(&value)?;

    let length = args
        .first()
        .and_then(|v| v.as_i64())
        .ok_or_else(|| TemplateError::filter_error("truncate", "expected length argument"))?
        as usize;

    let suffix = args
        .get(1)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| "...".to_string());

    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= length {
        return Ok(Value::String(s));
    }

    let truncated: String = chars[..length].iter().collect();
    Ok(Value::String(format!("{}{}", truncated, suffix)))
}

/// Replace occurrences of old with new
pub fn replace(value: Value, args: Vec<Value>) -> Result<Value> {
    let s = value_to_string(&value)?;

    if args.len() < 2 {
        return Err(TemplateError::filter_error(
            "replace",
            "expected old and new arguments",
        ));
    }

    let old = args[0]
        .as_str()
        .ok_or_else(|| TemplateError::filter_error("replace", "old must be a string"))?;
    let new = args[1]
        .as_str()
        .ok_or_else(|| TemplateError::filter_error("replace", "new must be a string"))?;

    Ok(Value::String(s.replace(old, new)))
}

/// Split string into array
pub fn split(value: Value, args: Vec<Value>) -> Result<Value> {
    let s = value_to_string(&value)?;

    let separator = args
        .first()
        .and_then(|v| v.as_str())
        .ok_or_else(|| TemplateError::filter_error("split", "expected separator argument"))?;

    let parts: Vec<Value> = s.split(separator).map(|p| Value::String(p.to_string())).collect();
    Ok(Value::Array(parts))
}

/// Return default value if input is falsy
pub fn default(value: Value, args: Vec<Value>) -> Result<Value> {
    if value.is_truthy() {
        return Ok(value);
    }

    args.into_iter()
        .next()
        .ok_or_else(|| TemplateError::filter_error("default", "expected default value argument"))
}

/// Get length of string or array
pub fn length(value: Value) -> Result<Value> {
    match &value {
        Value::String(s) => Ok(Value::Number(Number::Integer(s.chars().count() as i64))),
        Value::Array(arr) => Ok(Value::Number(Number::Integer(arr.len() as i64))),
        Value::Object(obj) => Ok(Value::Number(Number::Integer(obj.len() as i64))),
        _ => Err(TemplateError::type_error("string, array, or object", value.type_name(), "length")),
    }
}

/// Reverse string or array
pub fn reverse_filter(value: Value) -> Result<Value> {
    match value {
        Value::String(s) => Ok(Value::String(s.chars().rev().collect())),
        Value::Array(arr) => Ok(Value::Array(arr.into_iter().rev().collect())),
        _ => Err(TemplateError::type_error("string or array", value.type_name(), "reverse")),
    }
}

/// Escape HTML entities
pub fn escape(value: Value) -> Result<Value> {
    let s = value_to_string(&value)?;
    let escaped = s
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;");
    Ok(Value::String(escaped))
}

/// Escape XML entities (same as HTML for basic entities)
pub fn escape_xml(value: Value) -> Result<Value> {
    escape(value)
}

/// Convert newlines to <br> tags
pub fn nl2br(value: Value) -> Result<Value> {
    let s = value_to_string(&value)?;
    Ok(Value::String(s.replace('\n', "<br>")))
}

/// Pad string at start
pub fn pad_start(value: Value, args: Vec<Value>) -> Result<Value> {
    let s = value_to_string(&value)?;

    let length = args
        .first()
        .and_then(|v| v.as_i64())
        .ok_or_else(|| TemplateError::filter_error("pad_start", "expected length argument"))?
        as usize;

    let pad_char = args
        .get(1)
        .and_then(|v| v.as_str())
        .and_then(|s| s.chars().next())
        .unwrap_or(' ');

    let char_count = s.chars().count();
    if char_count >= length {
        return Ok(Value::String(s));
    }

    let padding: String = std::iter::repeat(pad_char).take(length - char_count).collect();
    Ok(Value::String(format!("{}{}", padding, s)))
}

/// Pad string at end
pub fn pad_end(value: Value, args: Vec<Value>) -> Result<Value> {
    let s = value_to_string(&value)?;

    let length = args
        .first()
        .and_then(|v| v.as_i64())
        .ok_or_else(|| TemplateError::filter_error("pad_end", "expected length argument"))?
        as usize;

    let pad_char = args
        .get(1)
        .and_then(|v| v.as_str())
        .and_then(|s| s.chars().next())
        .unwrap_or(' ');

    let char_count = s.chars().count();
    if char_count >= length {
        return Ok(Value::String(s));
    }

    let padding: String = std::iter::repeat(pad_char).take(length - char_count).collect();
    Ok(Value::String(format!("{}{}", s, padding)))
}

/// Convert value to string for filter processing
fn value_to_string(value: &Value) -> Result<String> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Number(n) => Ok(n.to_string()),
        Value::Bool(b) => Ok(b.to_string()),
        Value::Null => Ok(String::new()),
        _ => Ok(value.to_output_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lower() {
        assert_eq!(
            lower(Value::String("HELLO".to_string())).unwrap(),
            Value::String("hello".to_string())
        );
    }

    #[test]
    fn test_upper() {
        assert_eq!(
            upper(Value::String("hello".to_string())).unwrap(),
            Value::String("HELLO".to_string())
        );
    }

    #[test]
    fn test_capitalize() {
        assert_eq!(
            capitalize(Value::String("hello world".to_string())).unwrap(),
            Value::String("Hello world".to_string())
        );
        assert_eq!(
            capitalize(Value::String("".to_string())).unwrap(),
            Value::String("".to_string())
        );
    }

    #[test]
    fn test_title() {
        assert_eq!(
            title(Value::String("hello world".to_string())).unwrap(),
            Value::String("Hello World".to_string())
        );
    }

    #[test]
    fn test_trim() {
        assert_eq!(
            trim(Value::String("  hello  ".to_string())).unwrap(),
            Value::String("hello".to_string())
        );
    }

    #[test]
    fn test_truncate() {
        let result = truncate(
            Value::String("hello world".to_string()),
            vec![Value::Number(Number::Integer(5))],
        )
        .unwrap();
        assert_eq!(result, Value::String("hello...".to_string()));

        // With custom suffix
        let result = truncate(
            Value::String("hello world".to_string()),
            vec![
                Value::Number(Number::Integer(5)),
                Value::String("".to_string()),
            ],
        )
        .unwrap();
        assert_eq!(result, Value::String("hello".to_string()));

        // No truncation needed
        let result = truncate(
            Value::String("hi".to_string()),
            vec![Value::Number(Number::Integer(10))],
        )
        .unwrap();
        assert_eq!(result, Value::String("hi".to_string()));
    }

    #[test]
    fn test_replace() {
        let result = replace(
            Value::String("hello".to_string()),
            vec![
                Value::String("l".to_string()),
                Value::String("L".to_string()),
            ],
        )
        .unwrap();
        assert_eq!(result, Value::String("heLLo".to_string()));
    }

    #[test]
    fn test_split() {
        let result = split(
            Value::String("a,b,c".to_string()),
            vec![Value::String(",".to_string())],
        )
        .unwrap();
        assert_eq!(
            result,
            Value::Array(vec![
                Value::String("a".to_string()),
                Value::String("b".to_string()),
                Value::String("c".to_string()),
            ])
        );
    }

    #[test]
    fn test_default() {
        // Truthy value returns itself
        assert_eq!(
            default(Value::String("hello".to_string()), vec![Value::String("default".to_string())]).unwrap(),
            Value::String("hello".to_string())
        );

        // Falsy value returns default
        assert_eq!(
            default(Value::String("".to_string()), vec![Value::String("default".to_string())]).unwrap(),
            Value::String("default".to_string())
        );
        assert_eq!(
            default(Value::Null, vec![Value::String("default".to_string())]).unwrap(),
            Value::String("default".to_string())
        );
    }

    #[test]
    fn test_length() {
        assert_eq!(
            length(Value::String("hello".to_string())).unwrap(),
            Value::Number(Number::Integer(5))
        );
        assert_eq!(
            length(Value::Array(vec![Value::Null, Value::Null, Value::Null])).unwrap(),
            Value::Number(Number::Integer(3))
        );
    }

    #[test]
    fn test_reverse_string() {
        assert_eq!(
            reverse_filter(Value::String("hello".to_string())).unwrap(),
            Value::String("olleh".to_string())
        );
    }

    #[test]
    fn test_escape() {
        assert_eq!(
            escape(Value::String("<script>".to_string())).unwrap(),
            Value::String("&lt;script&gt;".to_string())
        );
        assert_eq!(
            escape(Value::String("\"'".to_string())).unwrap(),
            Value::String("&quot;&#39;".to_string())
        );
        assert_eq!(
            escape(Value::String("a&b".to_string())).unwrap(),
            Value::String("a&amp;b".to_string())
        );
    }

    #[test]
    fn test_pad_start() {
        let result = pad_start(
            Value::String("5".to_string()),
            vec![
                Value::Number(Number::Integer(3)),
                Value::String("0".to_string()),
            ],
        )
        .unwrap();
        assert_eq!(result, Value::String("005".to_string()));
    }

    #[test]
    fn test_pad_end() {
        let result = pad_end(
            Value::String("5".to_string()),
            vec![
                Value::Number(Number::Integer(3)),
                Value::String("0".to_string()),
            ],
        )
        .unwrap();
        assert_eq!(result, Value::String("500".to_string()));
    }
}
