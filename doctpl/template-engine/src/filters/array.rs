//! Array filters

use std::collections::HashSet;

use crate::error::TemplateError;
use crate::value::{Number, Value};

pub fn filter_first(value: Value) -> Result<Value, TemplateError> {
    match value {
        Value::Array(arr) => arr.into_iter().next().ok_or_else(|| TemplateError::FilterError {
            filter: "first".to_string(),
            message: "Cannot get first element of empty array".to_string(),
        }),
        Value::String(s) => s
            .chars()
            .next()
            .map(|c| Value::String(c.to_string()))
            .ok_or_else(|| TemplateError::FilterError {
                filter: "first".to_string(),
                message: "Cannot get first character of empty string".to_string(),
            }),
        _ => Err(TemplateError::FilterError {
            filter: "first".to_string(),
            message: "first requires an array or string".to_string(),
        }),
    }
}

pub fn filter_last(value: Value) -> Result<Value, TemplateError> {
    match value {
        Value::Array(arr) => arr.into_iter().last().ok_or_else(|| TemplateError::FilterError {
            filter: "last".to_string(),
            message: "Cannot get last element of empty array".to_string(),
        }),
        Value::String(s) => s
            .chars()
            .last()
            .map(|c| Value::String(c.to_string()))
            .ok_or_else(|| TemplateError::FilterError {
                filter: "last".to_string(),
                message: "Cannot get last character of empty string".to_string(),
            }),
        _ => Err(TemplateError::FilterError {
            filter: "last".to_string(),
            message: "last requires an array or string".to_string(),
        }),
    }
}

pub fn filter_join(value: Value, args: &[Value]) -> Result<Value, TemplateError> {
    let separator = args
        .first()
        .map(|v| v.to_output_string())
        .unwrap_or_else(|| "".to_string());

    match value {
        Value::Array(arr) => {
            let strings: Vec<String> = arr.into_iter().map(|v| v.to_output_string()).collect();
            Ok(Value::String(strings.join(&separator)))
        }
        _ => Err(TemplateError::FilterError {
            filter: "join".to_string(),
            message: "join requires an array".to_string(),
        }),
    }
}

pub fn filter_reverse(value: Value) -> Result<Value, TemplateError> {
    match value {
        Value::Array(mut arr) => {
            arr.reverse();
            Ok(Value::Array(arr))
        }
        Value::String(s) => Ok(Value::String(s.chars().rev().collect())),
        _ => Err(TemplateError::FilterError {
            filter: "reverse".to_string(),
            message: "reverse requires an array or string".to_string(),
        }),
    }
}

pub fn filter_sort(value: Value, args: &[Value]) -> Result<Value, TemplateError> {
    let key = args.first().map(|v| v.to_output_string());

    match value {
        Value::Array(mut arr) => {
            if let Some(key) = key {
                // Sort by key
                arr.sort_by(|a, b| {
                    let a_val = a.get(&key).map(|v| v.to_output_string()).unwrap_or_default();
                    let b_val = b.get(&key).map(|v| v.to_output_string()).unwrap_or_default();
                    a_val.cmp(&b_val)
                });
            } else {
                // Sort by value
                arr.sort_by(|a, b| {
                    let a_str = a.to_output_string();
                    let b_str = b.to_output_string();
                    // Try numeric comparison first
                    match (a_str.parse::<f64>(), b_str.parse::<f64>()) {
                        (Ok(a_num), Ok(b_num)) => {
                            a_num.partial_cmp(&b_num).unwrap_or(std::cmp::Ordering::Equal)
                        }
                        _ => a_str.cmp(&b_str),
                    }
                });
            }
            Ok(Value::Array(arr))
        }
        _ => Err(TemplateError::FilterError {
            filter: "sort".to_string(),
            message: "sort requires an array".to_string(),
        }),
    }
}

pub fn filter_unique(value: Value) -> Result<Value, TemplateError> {
    match value {
        Value::Array(arr) => {
            let mut seen = HashSet::new();
            let mut result = Vec::new();

            for item in arr {
                let key = item.to_output_string();
                if seen.insert(key) {
                    result.push(item);
                }
            }

            Ok(Value::Array(result))
        }
        _ => Err(TemplateError::FilterError {
            filter: "unique".to_string(),
            message: "unique requires an array".to_string(),
        }),
    }
}

pub fn filter_sum(value: Value) -> Result<Value, TemplateError> {
    match value {
        Value::Array(arr) => {
            let mut total = 0.0;
            let mut is_float = false;

            for item in arr {
                match item {
                    Value::Number(Number::Integer(i)) => total += i as f64,
                    Value::Number(Number::Float(f)) => {
                        total += f;
                        is_float = true;
                    }
                    _ => {}
                }
            }

            if is_float {
                Ok(Value::Number(Number::Float(total)))
            } else {
                Ok(Value::Number(Number::Integer(total as i64)))
            }
        }
        _ => Err(TemplateError::FilterError {
            filter: "sum".to_string(),
            message: "sum requires an array".to_string(),
        }),
    }
}

pub fn filter_avg(value: Value) -> Result<Value, TemplateError> {
    match value {
        Value::Array(arr) => {
            if arr.is_empty() {
                return Ok(Value::Number(Number::Float(f64::NAN)));
            }

            let mut total = 0.0;
            let mut count = 0;

            for item in arr {
                match item {
                    Value::Number(Number::Integer(i)) => {
                        total += i as f64;
                        count += 1;
                    }
                    Value::Number(Number::Float(f)) => {
                        total += f;
                        count += 1;
                    }
                    _ => {}
                }
            }

            if count == 0 {
                Ok(Value::Number(Number::Float(f64::NAN)))
            } else {
                Ok(Value::Number(Number::Float(total / count as f64)))
            }
        }
        _ => Err(TemplateError::FilterError {
            filter: "avg".to_string(),
            message: "avg requires an array".to_string(),
        }),
    }
}

pub fn filter_min(value: Value) -> Result<Value, TemplateError> {
    match value {
        Value::Array(arr) => {
            let mut min_val: Option<f64> = None;
            let mut min_item: Option<Value> = None;

            for item in arr {
                let num = match &item {
                    Value::Number(Number::Integer(i)) => Some(*i as f64),
                    Value::Number(Number::Float(f)) => Some(*f),
                    _ => None,
                };

                if let Some(n) = num {
                    if min_val.map_or(true, |m| n < m) {
                        min_val = Some(n);
                        min_item = Some(item);
                    }
                }
            }

            min_item.ok_or_else(|| TemplateError::FilterError {
                filter: "min".to_string(),
                message: "Cannot find minimum of empty or non-numeric array".to_string(),
            })
        }
        _ => Err(TemplateError::FilterError {
            filter: "min".to_string(),
            message: "min requires an array".to_string(),
        }),
    }
}

pub fn filter_max(value: Value) -> Result<Value, TemplateError> {
    match value {
        Value::Array(arr) => {
            let mut max_val: Option<f64> = None;
            let mut max_item: Option<Value> = None;

            for item in arr {
                let num = match &item {
                    Value::Number(Number::Integer(i)) => Some(*i as f64),
                    Value::Number(Number::Float(f)) => Some(*f),
                    _ => None,
                };

                if let Some(n) = num {
                    if max_val.map_or(true, |m| n > m) {
                        max_val = Some(n);
                        max_item = Some(item);
                    }
                }
            }

            max_item.ok_or_else(|| TemplateError::FilterError {
                filter: "max".to_string(),
                message: "Cannot find maximum of empty or non-numeric array".to_string(),
            })
        }
        _ => Err(TemplateError::FilterError {
            filter: "max".to_string(),
            message: "max requires an array".to_string(),
        }),
    }
}

pub fn filter_map(value: Value, args: &[Value]) -> Result<Value, TemplateError> {
    let key = args.first().ok_or_else(|| TemplateError::FilterError {
        filter: "map".to_string(),
        message: "map requires a key argument".to_string(),
    })?;

    let key_str = key.to_output_string();

    match value {
        Value::Array(arr) => {
            let mapped: Vec<Value> = arr
                .into_iter()
                .filter_map(|item| item.get(&key_str).cloned())
                .collect();
            Ok(Value::Array(mapped))
        }
        _ => Err(TemplateError::FilterError {
            filter: "map".to_string(),
            message: "map requires an array".to_string(),
        }),
    }
}

pub fn filter_filter(value: Value, args: &[Value]) -> Result<Value, TemplateError> {
    let key = args.first().ok_or_else(|| TemplateError::FilterError {
        filter: "filter".to_string(),
        message: "filter requires a key argument".to_string(),
    })?;

    let key_str = key.to_output_string();

    match value {
        Value::Array(arr) => {
            let filtered: Vec<Value> = arr
                .into_iter()
                .filter(|item| {
                    item.get(&key_str)
                        .map(|v| v.is_truthy())
                        .unwrap_or(false)
                })
                .collect();
            Ok(Value::Array(filtered))
        }
        _ => Err(TemplateError::FilterError {
            filter: "filter".to_string(),
            message: "filter requires an array".to_string(),
        }),
    }
}

pub fn filter_reject(value: Value, args: &[Value]) -> Result<Value, TemplateError> {
    let key = args.first().ok_or_else(|| TemplateError::FilterError {
        filter: "reject".to_string(),
        message: "reject requires a key argument".to_string(),
    })?;

    let key_str = key.to_output_string();

    match value {
        Value::Array(arr) => {
            let filtered: Vec<Value> = arr
                .into_iter()
                .filter(|item| {
                    !item
                        .get(&key_str)
                        .map(|v| v.is_truthy())
                        .unwrap_or(false)
                })
                .collect();
            Ok(Value::Array(filtered))
        }
        _ => Err(TemplateError::FilterError {
            filter: "reject".to_string(),
            message: "reject requires an array".to_string(),
        }),
    }
}

pub fn filter_slice(value: Value, args: &[Value]) -> Result<Value, TemplateError> {
    let start = args
        .first()
        .and_then(|v| match v {
            Value::Number(Number::Integer(n)) => Some(*n),
            _ => None,
        })
        .unwrap_or(0);

    let end = args.get(1).and_then(|v| match v {
        Value::Number(Number::Integer(n)) => Some(*n),
        _ => None,
    });

    match value {
        Value::Array(arr) => {
            let len = arr.len() as i64;

            let start_idx = if start < 0 {
                (len + start).max(0) as usize
            } else {
                start.min(len) as usize
            };

            let end_idx = if let Some(e) = end {
                if e < 0 {
                    (len + e).max(0) as usize
                } else {
                    e.min(len) as usize
                }
            } else {
                len as usize
            };

            let sliced: Vec<Value> = arr
                .into_iter()
                .skip(start_idx)
                .take(end_idx.saturating_sub(start_idx))
                .collect();

            Ok(Value::Array(sliced))
        }
        Value::String(s) => {
            let chars: Vec<char> = s.chars().collect();
            let len = chars.len() as i64;

            let start_idx = if start < 0 {
                (len + start).max(0) as usize
            } else {
                start.min(len) as usize
            };

            let end_idx = if let Some(e) = end {
                if e < 0 {
                    (len + e).max(0) as usize
                } else {
                    e.min(len) as usize
                }
            } else {
                len as usize
            };

            let sliced: String = chars
                .into_iter()
                .skip(start_idx)
                .take(end_idx.saturating_sub(start_idx))
                .collect();

            Ok(Value::String(sliced))
        }
        _ => Err(TemplateError::FilterError {
            filter: "slice".to_string(),
            message: "slice requires an array or string".to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_first() {
        let arr = Value::Array(vec![
            Value::Number(Number::Integer(1)),
            Value::Number(Number::Integer(2)),
            Value::Number(Number::Integer(3)),
        ]);
        let result = filter_first(arr).unwrap();
        assert_eq!(result, Value::Number(Number::Integer(1)));
    }

    #[test]
    fn test_first_empty() {
        let arr = Value::Array(vec![]);
        let result = filter_first(arr);
        assert!(result.is_err());
    }

    #[test]
    fn test_last() {
        let arr = Value::Array(vec![
            Value::Number(Number::Integer(1)),
            Value::Number(Number::Integer(2)),
            Value::Number(Number::Integer(3)),
        ]);
        let result = filter_last(arr).unwrap();
        assert_eq!(result, Value::Number(Number::Integer(3)));
    }

    #[test]
    fn test_join() {
        let arr = Value::Array(vec![
            Value::String("a".to_string()),
            Value::String("b".to_string()),
            Value::String("c".to_string()),
        ]);
        let result = filter_join(arr, &[Value::String(", ".to_string())]).unwrap();
        assert_eq!(result, Value::String("a, b, c".to_string()));
    }

    #[test]
    fn test_reverse_array() {
        let arr = Value::Array(vec![
            Value::Number(Number::Integer(1)),
            Value::Number(Number::Integer(2)),
            Value::Number(Number::Integer(3)),
        ]);
        let result = filter_reverse(arr).unwrap();
        assert_eq!(
            result,
            Value::Array(vec![
                Value::Number(Number::Integer(3)),
                Value::Number(Number::Integer(2)),
                Value::Number(Number::Integer(1)),
            ])
        );
    }

    #[test]
    fn test_reverse_string() {
        let result = filter_reverse(Value::String("hello".to_string())).unwrap();
        assert_eq!(result, Value::String("olleh".to_string()));
    }

    #[test]
    fn test_sort() {
        let arr = Value::Array(vec![
            Value::Number(Number::Integer(3)),
            Value::Number(Number::Integer(1)),
            Value::Number(Number::Integer(2)),
        ]);
        let result = filter_sort(arr, &[]).unwrap();
        assert_eq!(
            result,
            Value::Array(vec![
                Value::Number(Number::Integer(1)),
                Value::Number(Number::Integer(2)),
                Value::Number(Number::Integer(3)),
            ])
        );
    }

    #[test]
    fn test_unique() {
        let arr = Value::Array(vec![
            Value::Number(Number::Integer(1)),
            Value::Number(Number::Integer(2)),
            Value::Number(Number::Integer(2)),
            Value::Number(Number::Integer(3)),
        ]);
        let result = filter_unique(arr).unwrap();
        assert_eq!(
            result,
            Value::Array(vec![
                Value::Number(Number::Integer(1)),
                Value::Number(Number::Integer(2)),
                Value::Number(Number::Integer(3)),
            ])
        );
    }

    #[test]
    fn test_sum() {
        let arr = Value::Array(vec![
            Value::Number(Number::Integer(1)),
            Value::Number(Number::Integer(2)),
            Value::Number(Number::Integer(3)),
            Value::Number(Number::Integer(4)),
        ]);
        let result = filter_sum(arr).unwrap();
        assert_eq!(result, Value::Number(Number::Integer(10)));
    }

    #[test]
    fn test_avg() {
        let arr = Value::Array(vec![
            Value::Number(Number::Integer(1)),
            Value::Number(Number::Integer(2)),
            Value::Number(Number::Integer(3)),
            Value::Number(Number::Integer(4)),
        ]);
        let result = filter_avg(arr).unwrap();
        if let Value::Number(Number::Float(f)) = result {
            assert!((f - 2.5).abs() < 0.001);
        } else {
            panic!("Expected float");
        }
    }

    #[test]
    fn test_min() {
        let arr = Value::Array(vec![
            Value::Number(Number::Integer(3)),
            Value::Number(Number::Integer(1)),
            Value::Number(Number::Integer(2)),
        ]);
        let result = filter_min(arr).unwrap();
        assert_eq!(result, Value::Number(Number::Integer(1)));
    }

    #[test]
    fn test_max() {
        let arr = Value::Array(vec![
            Value::Number(Number::Integer(3)),
            Value::Number(Number::Integer(1)),
            Value::Number(Number::Integer(2)),
        ]);
        let result = filter_max(arr).unwrap();
        assert_eq!(result, Value::Number(Number::Integer(3)));
    }

    #[test]
    fn test_slice() {
        let arr = Value::Array(vec![
            Value::Number(Number::Integer(1)),
            Value::Number(Number::Integer(2)),
            Value::Number(Number::Integer(3)),
            Value::Number(Number::Integer(4)),
            Value::Number(Number::Integer(5)),
        ]);
        let result = filter_slice(
            arr,
            &[
                Value::Number(Number::Integer(1)),
                Value::Number(Number::Integer(4)),
            ],
        )
        .unwrap();
        assert_eq!(
            result,
            Value::Array(vec![
                Value::Number(Number::Integer(2)),
                Value::Number(Number::Integer(3)),
                Value::Number(Number::Integer(4)),
            ])
        );
    }

    #[test]
    fn test_slice_negative() {
        let arr = Value::Array(vec![
            Value::Number(Number::Integer(1)),
            Value::Number(Number::Integer(2)),
            Value::Number(Number::Integer(3)),
            Value::Number(Number::Integer(4)),
            Value::Number(Number::Integer(5)),
        ]);
        let result = filter_slice(arr, &[Value::Number(Number::Integer(-2))]).unwrap();
        assert_eq!(
            result,
            Value::Array(vec![
                Value::Number(Number::Integer(4)),
                Value::Number(Number::Integer(5)),
            ])
        );
    }
}
