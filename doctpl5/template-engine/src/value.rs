//! Runtime value type for template evaluation

use indexmap::IndexMap;
use serde_json::Value as JsonValue;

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

/// Numeric value that preserves integer/float distinction
#[derive(Debug, Clone, PartialEq)]
pub enum Number {
    Integer(i64),
    Float(f64),
}

impl Value {
    /// Check if value is truthy
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(n) => match n {
                Number::Integer(i) => *i != 0,
                Number::Float(f) => *f != 0.0,
            },
            Value::String(s) => !s.is_empty(),
            Value::Array(a) => !a.is_empty(),
            Value::Object(o) => !o.is_empty(),
        }
    }

    /// Convert to string for output
    pub fn to_output_string(&self) -> String {
        match self {
            Value::Null => String::new(),
            Value::Bool(b) => b.to_string(),
            Value::Number(n) => match n {
                Number::Integer(i) => i.to_string(),
                Number::Float(f) => {
                    if f.fract() == 0.0 && f.abs() < 1e15 {
                        format!("{:.1}", f)
                    } else {
                        f.to_string()
                    }
                }
            },
            Value::String(s) => s.clone(),
            Value::Array(a) => {
                let items: Vec<String> = a.iter().map(|v| v.to_output_string()).collect();
                format!("[{}]", items.join(", "))
            }
            Value::Object(o) => {
                let items: Vec<String> = o
                    .iter()
                    .map(|(k, v)| format!("{}: {}", k, v.to_output_string()))
                    .collect();
                format!("{{{}}}", items.join(", "))
            }
        }
    }

    /// Get value by key for objects
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(o) => o.get(key),
            _ => None,
        }
    }

    /// Get value by index for arrays
    pub fn get_index(&self, index: i64) -> Option<&Value> {
        match self {
            Value::Array(a) => {
                let idx = if index < 0 {
                    (a.len() as i64 + index) as usize
                } else {
                    index as usize
                };
                a.get(idx)
            }
            _ => None,
        }
    }
}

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
            JsonValue::Array(a) => Value::Array(a.into_iter().map(Value::from).collect()),
            JsonValue::Object(o) => {
                Value::Object(o.into_iter().map(|(k, v)| (k, Value::from(v))).collect())
            }
        }
    }
}

impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Value::String(s.to_string())
    }
}

impl From<String> for Value {
    fn from(s: String) -> Self {
        Value::String(s)
    }
}

impl From<i64> for Value {
    fn from(i: i64) -> Self {
        Value::Number(Number::Integer(i))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_truthy_true() {
        assert!(Value::Bool(true).is_truthy());
    }

    #[test]
    fn value_truthy_false() {
        assert!(!Value::Bool(false).is_truthy());
    }

    #[test]
    fn value_truthy_null() {
        assert!(!Value::Null.is_truthy());
    }

    #[test]
    fn value_truthy_zero() {
        assert!(!Value::Number(Number::Integer(0)).is_truthy());
    }

    #[test]
    fn value_truthy_nonzero() {
        assert!(Value::Number(Number::Integer(1)).is_truthy());
    }

    #[test]
    fn value_truthy_empty_string() {
        assert!(!Value::String(String::new()).is_truthy());
    }

    #[test]
    fn value_truthy_nonempty_string() {
        assert!(Value::String("x".to_string()).is_truthy());
    }

    #[test]
    fn value_truthy_empty_array() {
        assert!(!Value::Array(vec![]).is_truthy());
    }

    #[test]
    fn value_truthy_nonempty_array() {
        assert!(Value::Array(vec![Value::Null]).is_truthy());
    }

    #[test]
    fn value_truthy_empty_object() {
        assert!(!Value::Object(IndexMap::new()).is_truthy());
    }

    #[test]
    fn value_truthy_nonempty_object() {
        let mut obj = IndexMap::new();
        obj.insert("a".to_string(), Value::Null);
        assert!(Value::Object(obj).is_truthy());
    }

    #[test]
    fn value_to_string_string() {
        assert_eq!(Value::String("hi".to_string()).to_output_string(), "hi");
    }

    #[test]
    fn value_to_string_int() {
        assert_eq!(
            Value::Number(Number::Integer(42)).to_output_string(),
            "42"
        );
    }

    #[test]
    fn value_to_string_bool() {
        assert_eq!(Value::Bool(true).to_output_string(), "true");
    }

    #[test]
    fn value_to_string_null() {
        assert_eq!(Value::Null.to_output_string(), "");
    }

    #[test]
    fn value_from_json_string() {
        let json: JsonValue = serde_json::json!("hello");
        assert_eq!(Value::from(json), Value::String("hello".to_string()));
    }

    #[test]
    fn value_from_json_number() {
        let json: JsonValue = serde_json::json!(42);
        assert_eq!(Value::from(json), Value::Number(Number::Integer(42)));
    }

    #[test]
    fn value_from_json_float() {
        let json: JsonValue = serde_json::json!(3.14);
        assert_eq!(Value::from(json), Value::Number(Number::Float(3.14)));
    }

    #[test]
    fn value_get_index_positive() {
        let arr = Value::Array(vec![
            Value::from("a"),
            Value::from("b"),
            Value::from("c"),
        ]);
        assert_eq!(arr.get_index(0), Some(&Value::from("a")));
        assert_eq!(arr.get_index(2), Some(&Value::from("c")));
    }

    #[test]
    fn value_get_index_negative() {
        let arr = Value::Array(vec![
            Value::from("a"),
            Value::from("b"),
            Value::from("c"),
        ]);
        assert_eq!(arr.get_index(-1), Some(&Value::from("c")));
        assert_eq!(arr.get_index(-3), Some(&Value::from("a")));
    }
}
