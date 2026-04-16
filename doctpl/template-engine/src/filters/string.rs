//! String filters

use crate::error::TemplateError;
use crate::renderer::{escape_html, escape_xml};
use crate::value::{Number, Value};

pub fn filter_lower(value: Value) -> Result<Value, TemplateError> {
    let s = value.to_output_string();
    Ok(Value::String(s.to_lowercase()))
}

pub fn filter_upper(value: Value) -> Result<Value, TemplateError> {
    let s = value.to_output_string();
    Ok(Value::String(s.to_uppercase()))
}

pub fn filter_capitalize(value: Value) -> Result<Value, TemplateError> {
    let s = value.to_output_string();
    if s.is_empty() {
        return Ok(Value::String(s));
    }
    let mut chars = s.chars();
    let first = chars.next().unwrap().to_uppercase().to_string();
    let rest: String = chars.collect::<String>().to_lowercase();
    Ok(Value::String(first + &rest))
}

pub fn filter_title(value: Value) -> Result<Value, TemplateError> {
    let s = value.to_output_string();
    let result: String = s
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => {
                    let first_upper = first.to_uppercase().to_string();
                    let rest: String = chars.collect::<String>().to_lowercase();
                    first_upper + &rest
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    Ok(Value::String(result))
}

pub fn filter_trim(value: Value) -> Result<Value, TemplateError> {
    let s = value.to_output_string();
    Ok(Value::String(s.trim().to_string()))
}

pub fn filter_trim_start(value: Value) -> Result<Value, TemplateError> {
    let s = value.to_output_string();
    Ok(Value::String(s.trim_start().to_string()))
}

pub fn filter_trim_end(value: Value) -> Result<Value, TemplateError> {
    let s = value.to_output_string();
    Ok(Value::String(s.trim_end().to_string()))
}

pub fn filter_truncate(value: Value, args: &[Value]) -> Result<Value, TemplateError> {
    let s = value.to_output_string();

    let length = args.first().ok_or_else(|| TemplateError::FilterError {
        filter: "truncate".to_string(),
        message: "Missing length argument".to_string(),
    })?;

    let length = match length {
        Value::Number(Number::Integer(n)) => *n as usize,
        _ => {
            return Err(TemplateError::FilterError {
                filter: "truncate".to_string(),
                message: "Length must be an integer".to_string(),
            })
        }
    };

    let suffix = args
        .get(1)
        .map(|v| v.to_output_string())
        .unwrap_or_else(|| "...".to_string());

    if s.chars().count() <= length {
        return Ok(Value::String(s));
    }

    let truncated: String = s.chars().take(length).collect();
    Ok(Value::String(truncated + &suffix))
}

pub fn filter_replace(value: Value, args: &[Value]) -> Result<Value, TemplateError> {
    let s = value.to_output_string();

    if args.len() < 2 {
        return Err(TemplateError::FilterError {
            filter: "replace".to_string(),
            message: "Replace requires two arguments: old, new".to_string(),
        });
    }

    let old = args[0].to_output_string();
    let new = args[1].to_output_string();

    Ok(Value::String(s.replace(&old, &new)))
}

pub fn filter_split(value: Value, args: &[Value]) -> Result<Value, TemplateError> {
    let s = value.to_output_string();

    let separator = args
        .first()
        .map(|v| v.to_output_string())
        .unwrap_or_else(|| " ".to_string());

    let parts: Vec<Value> = s.split(&separator).map(|p| Value::String(p.to_string())).collect();

    Ok(Value::Array(parts))
}

pub fn filter_default(value: Value, args: &[Value]) -> Result<Value, TemplateError> {
    if value.is_truthy() {
        return Ok(value);
    }

    let default = args.first().cloned().unwrap_or(Value::String(String::new()));
    Ok(default)
}

pub fn filter_length(value: Value) -> Result<Value, TemplateError> {
    let len = match &value {
        Value::String(s) => s.chars().count(),
        Value::Array(a) => a.len(),
        Value::Object(o) => o.len(),
        _ => {
            return Err(TemplateError::FilterError {
                filter: "length".to_string(),
                message: "Cannot get length of this type".to_string(),
            })
        }
    };
    Ok(Value::Number(Number::Integer(len as i64)))
}

pub fn filter_escape(value: Value) -> Result<Value, TemplateError> {
    let s = value.to_output_string();
    Ok(Value::String(escape_html(&s)))
}

pub fn filter_escape_xml(value: Value) -> Result<Value, TemplateError> {
    let s = value.to_output_string();
    Ok(Value::String(escape_xml(&s)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lower() {
        let result = filter_lower(Value::String("HELLO".to_string())).unwrap();
        assert_eq!(result, Value::String("hello".to_string()));
    }

    #[test]
    fn test_upper() {
        let result = filter_upper(Value::String("hello".to_string())).unwrap();
        assert_eq!(result, Value::String("HELLO".to_string()));
    }

    #[test]
    fn test_capitalize() {
        let result = filter_capitalize(Value::String("hello world".to_string())).unwrap();
        assert_eq!(result, Value::String("Hello world".to_string()));
    }

    #[test]
    fn test_title() {
        let result = filter_title(Value::String("hello world".to_string())).unwrap();
        assert_eq!(result, Value::String("Hello World".to_string()));
    }

    #[test]
    fn test_trim() {
        let result = filter_trim(Value::String("  hello  ".to_string())).unwrap();
        assert_eq!(result, Value::String("hello".to_string()));
    }

    #[test]
    fn test_truncate() {
        let result = filter_truncate(
            Value::String("hello world".to_string()),
            &[Value::Number(Number::Integer(5))],
        )
        .unwrap();
        assert_eq!(result, Value::String("hello...".to_string()));
    }

    #[test]
    fn test_truncate_no_truncation() {
        let result = filter_truncate(
            Value::String("hi".to_string()),
            &[Value::Number(Number::Integer(10))],
        )
        .unwrap();
        assert_eq!(result, Value::String("hi".to_string()));
    }

    #[test]
    fn test_replace() {
        let result = filter_replace(
            Value::String("hello".to_string()),
            &[
                Value::String("l".to_string()),
                Value::String("L".to_string()),
            ],
        )
        .unwrap();
        assert_eq!(result, Value::String("heLLo".to_string()));
    }

    #[test]
    fn test_split() {
        let result = filter_split(
            Value::String("a,b,c".to_string()),
            &[Value::String(",".to_string())],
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
    fn test_default_null() {
        let result = filter_default(Value::Null, &[Value::String("N/A".to_string())]).unwrap();
        assert_eq!(result, Value::String("N/A".to_string()));
    }

    #[test]
    fn test_default_has_value() {
        let result = filter_default(
            Value::String("hi".to_string()),
            &[Value::String("N/A".to_string())],
        )
        .unwrap();
        assert_eq!(result, Value::String("hi".to_string()));
    }

    #[test]
    fn test_length_string() {
        let result = filter_length(Value::String("hello".to_string())).unwrap();
        assert_eq!(result, Value::Number(Number::Integer(5)));
    }

    #[test]
    fn test_length_array() {
        let result = filter_length(Value::Array(vec![Value::Null, Value::Null, Value::Null])).unwrap();
        assert_eq!(result, Value::Number(Number::Integer(3)));
    }

    #[test]
    fn test_escape() {
        let result = filter_escape(Value::String("<script>".to_string())).unwrap();
        assert_eq!(result, Value::String("&lt;script&gt;".to_string()));
    }
}
