//! Runtime value type for template evaluation.

use indexmap::IndexMap;
use serde_json::Value as JsonValue;
use std::fmt;

/// Runtime value during template evaluation
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    Array(Vec<Value>),
    Object(IndexMap<String, Value>),
}

/// Number type that preserves integer vs float distinction
#[derive(Debug, Clone, PartialEq)]
pub enum Number {
    Integer(i64),
    Float(f64),
}

impl Value {
    /// Check if value is truthy (Jinja semantics)
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(n) => match n {
                Number::Integer(i) => *i != 0,
                Number::Float(f) => *f != 0.0,
            },
            Value::String(s) => !s.is_empty(),
            Value::Array(arr) => !arr.is_empty(),
            Value::Object(obj) => !obj.is_empty(),
        }
    }

    /// Get nested value by path (e.g., "user.address.city" or "items[0].name")
    pub fn get_path(&self, path: &str) -> Option<&Value> {
        if path.is_empty() {
            return Some(self);
        }

        let mut current = self;
        let mut remaining = path;

        while !remaining.is_empty() {
            // Check for array index
            if remaining.starts_with('[') {
                if let Some(end_bracket) = remaining.find(']') {
                    let index_str = &remaining[1..end_bracket];
                    if let Ok(index) = index_str.parse::<i64>() {
                        if let Value::Array(arr) = current {
                            let actual_index = if index < 0 {
                                (arr.len() as i64 + index) as usize
                            } else {
                                index as usize
                            };
                            current = arr.get(actual_index)?;
                            remaining = &remaining[end_bracket + 1..];
                            if remaining.starts_with('.') {
                                remaining = &remaining[1..];
                            }
                            continue;
                        }
                    }
                    return None;
                }
                return None;
            }

            // Find the next segment boundary
            let dot_pos = remaining.find('.');
            let bracket_pos = remaining.find('[');

            let segment_end = match (dot_pos, bracket_pos) {
                (Some(d), Some(b)) => d.min(b),
                (Some(d), None) => d,
                (None, Some(b)) => b,
                (None, None) => remaining.len(),
            };

            let segment = &remaining[..segment_end];

            if let Value::Object(obj) = current {
                current = obj.get(segment)?;
            } else {
                return None;
            }

            remaining = &remaining[segment_end..];
            if remaining.starts_with('.') {
                remaining = &remaining[1..];
            }
        }

        Some(current)
    }

    /// Convert to string for output
    pub fn to_output_string(&self) -> String {
        match self {
            Value::Null => String::new(),
            Value::Bool(b) => b.to_string(),
            Value::Number(n) => n.to_string(),
            Value::String(s) => s.clone(),
            Value::Array(arr) => {
                let items: Vec<String> = arr.iter().map(|v| v.to_output_string()).collect();
                format!("[{}]", items.join(", "))
            }
            Value::Object(obj) => {
                let items: Vec<String> = obj
                    .iter()
                    .map(|(k, v)| format!("{}: {}", k, v.to_output_string()))
                    .collect();
                format!("{{{}}}", items.join(", "))
            }
        }
    }

    /// Get type name for error messages
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Null => "null",
            Value::Bool(_) => "boolean",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
        }
    }

    /// Try to get as i64
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Number(Number::Integer(i)) => Some(*i),
            Value::Number(Number::Float(f)) => Some(*f as i64),
            _ => None,
        }
    }

    /// Try to get as f64
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(Number::Integer(i)) => Some(*i as f64),
            Value::Number(Number::Float(f)) => Some(*f),
            _ => None,
        }
    }

    /// Try to get as string reference
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    /// Try to get as array reference
    pub fn as_array(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Array(arr) => Some(arr),
            _ => None,
        }
    }

    /// Try to get as object reference
    pub fn as_object(&self) -> Option<&IndexMap<String, Value>> {
        match self {
            Value::Object(obj) => Some(obj),
            _ => None,
        }
    }

    /// Try to get as bool
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// Check if value is null
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    /// Get length for strings and arrays
    pub fn len(&self) -> Option<usize> {
        match self {
            Value::String(s) => Some(s.chars().count()),
            Value::Array(arr) => Some(arr.len()),
            Value::Object(obj) => Some(obj.len()),
            _ => None,
        }
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Number::Integer(i) => write!(f, "{}", i),
            Number::Float(fl) => {
                if fl.fract() == 0.0 && fl.abs() < 1e15 {
                    write!(f, "{:.1}", fl)
                } else {
                    write!(f, "{}", fl)
                }
            }
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_output_string())
    }
}

// Conversion from serde_json::Value
impl From<JsonValue> for Value {
    fn from(json: JsonValue) -> Self {
        match json {
            JsonValue::Null => Value::Null,
            JsonValue::Bool(b) => Value::Bool(b),
            JsonValue::Number(n) => {
                if let Some(i) = n.as_i64() {
                    Value::Number(Number::Integer(i))
                } else if let Some(f) = n.as_f64() {
                    Value::Number(Number::Float(f))
                } else {
                    Value::Null
                }
            }
            JsonValue::String(s) => Value::String(s),
            JsonValue::Array(arr) => Value::Array(arr.into_iter().map(Value::from).collect()),
            JsonValue::Object(obj) => {
                Value::Object(obj.into_iter().map(|(k, v)| (k, Value::from(v))).collect())
            }
        }
    }
}

impl From<&JsonValue> for Value {
    fn from(json: &JsonValue) -> Self {
        json.clone().into()
    }
}

// Convenience conversions
impl From<i64> for Value {
    fn from(i: i64) -> Self {
        Value::Number(Number::Integer(i))
    }
}

impl From<i32> for Value {
    fn from(i: i32) -> Self {
        Value::Number(Number::Integer(i as i64))
    }
}

impl From<f64> for Value {
    fn from(f: f64) -> Self {
        Value::Number(Number::Float(f))
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Value::Bool(b)
    }
}

impl From<String> for Value {
    fn from(s: String) -> Self {
        Value::String(s)
    }
}

impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Value::String(s.to_string())
    }
}

impl<T: Into<Value>> From<Vec<T>> for Value {
    fn from(v: Vec<T>) -> Self {
        Value::Array(v.into_iter().map(|x| x.into()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_truthiness_null() {
        assert!(!Value::Null.is_truthy());
    }

    #[test]
    fn test_truthiness_bool() {
        assert!(Value::Bool(true).is_truthy());
        assert!(!Value::Bool(false).is_truthy());
    }

    #[test]
    fn test_truthiness_number() {
        assert!(Value::Number(Number::Integer(1)).is_truthy());
        assert!(!Value::Number(Number::Integer(0)).is_truthy());
        assert!(Value::Number(Number::Float(0.1)).is_truthy());
        assert!(!Value::Number(Number::Float(0.0)).is_truthy());
    }

    #[test]
    fn test_truthiness_string() {
        assert!(Value::String("hello".to_string()).is_truthy());
        assert!(!Value::String(String::new()).is_truthy());
    }

    #[test]
    fn test_truthiness_array() {
        assert!(Value::Array(vec![Value::Null]).is_truthy());
        assert!(!Value::Array(vec![]).is_truthy());
    }

    #[test]
    fn test_truthiness_object() {
        let mut obj = IndexMap::new();
        obj.insert("key".to_string(), Value::Null);
        assert!(Value::Object(obj).is_truthy());
        assert!(!Value::Object(IndexMap::new()).is_truthy());
    }

    #[test]
    fn test_get_path_simple() {
        let value: Value = json!({"name": "Alice"}).into();
        assert_eq!(
            value.get_path("name"),
            Some(&Value::String("Alice".to_string()))
        );
    }

    #[test]
    fn test_get_path_nested() {
        let value: Value = json!({"user": {"profile": {"name": "Alice"}}}).into();
        assert_eq!(
            value.get_path("user.profile.name"),
            Some(&Value::String("Alice".to_string()))
        );
    }

    #[test]
    fn test_get_path_array_index() {
        let value: Value = json!({"items": ["a", "b", "c"]}).into();
        assert_eq!(
            value.get_path("items[0]"),
            Some(&Value::String("a".to_string()))
        );
        assert_eq!(
            value.get_path("items[1]"),
            Some(&Value::String("b".to_string()))
        );
    }

    #[test]
    fn test_get_path_negative_index() {
        let value: Value = json!({"items": ["a", "b", "c"]}).into();
        assert_eq!(
            value.get_path("items[-1]"),
            Some(&Value::String("c".to_string()))
        );
        assert_eq!(
            value.get_path("items[-2]"),
            Some(&Value::String("b".to_string()))
        );
    }

    #[test]
    fn test_get_path_mixed() {
        let value: Value = json!({"users": [{"name": "Alice"}, {"name": "Bob"}]}).into();
        assert_eq!(
            value.get_path("users[0].name"),
            Some(&Value::String("Alice".to_string()))
        );
        assert_eq!(
            value.get_path("users[1].name"),
            Some(&Value::String("Bob".to_string()))
        );
    }

    #[test]
    fn test_get_path_missing() {
        let value: Value = json!({"name": "Alice"}).into();
        assert_eq!(value.get_path("missing"), None);
        assert_eq!(value.get_path("name.foo"), None);
    }

    #[test]
    fn test_to_output_string() {
        assert_eq!(Value::String("hello".to_string()).to_output_string(), "hello");
        assert_eq!(Value::Number(Number::Integer(42)).to_output_string(), "42");
        assert_eq!(Value::Number(Number::Float(3.14)).to_output_string(), "3.14");
        assert_eq!(Value::Bool(true).to_output_string(), "true");
        assert_eq!(Value::Null.to_output_string(), "");
    }

    #[test]
    fn test_json_conversion() {
        let json = json!({
            "name": "Alice",
            "age": 30,
            "active": true,
            "score": 95.5,
            "tags": ["rust", "python"],
            "metadata": null
        });
        let value: Value = json.into();

        assert_eq!(
            value.get_path("name"),
            Some(&Value::String("Alice".to_string()))
        );
        assert_eq!(
            value.get_path("age"),
            Some(&Value::Number(Number::Integer(30)))
        );
        assert_eq!(value.get_path("active"), Some(&Value::Bool(true)));
        assert_eq!(
            value.get_path("score"),
            Some(&Value::Number(Number::Float(95.5)))
        );
        assert_eq!(value.get_path("metadata"), Some(&Value::Null));
    }

    #[test]
    fn test_length() {
        assert_eq!(Value::String("hello".to_string()).len(), Some(5));
        assert_eq!(Value::Array(vec![Value::Null, Value::Null]).len(), Some(2));
        assert_eq!(Value::Number(Number::Integer(42)).len(), None);
    }
}
