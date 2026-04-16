//! Array filters for templates.

use std::collections::HashSet;

use crate::error::{Result, TemplateError};
use crate::value::{Number, Value};

/// Get first element
pub fn first(value: Value) -> Result<Value> {
    let arr = value_to_array(&value)?;
    arr.first()
        .cloned()
        .ok_or_else(|| TemplateError::filter_error("first", "array is empty"))
}

/// Get last element
pub fn last(value: Value) -> Result<Value> {
    let arr = value_to_array(&value)?;
    arr.last()
        .cloned()
        .ok_or_else(|| TemplateError::filter_error("last", "array is empty"))
}

/// Join array elements into a string
pub fn join(value: Value, args: Vec<Value>) -> Result<Value> {
    let arr = value_to_array(&value)?;
    let separator = args
        .first()
        .and_then(|v| v.as_str())
        .unwrap_or(", ");

    let joined: String = arr
        .iter()
        .map(|v| v.to_output_string())
        .collect::<Vec<_>>()
        .join(separator);

    Ok(Value::String(joined))
}

/// Sort array
pub fn sort(value: Value, args: Vec<Value>) -> Result<Value> {
    let mut arr = value_to_array(&value)?.clone();
    let key = args.first().and_then(|v| v.as_str());

    if let Some(key) = key {
        // Sort by key
        arr.sort_by(|a, b| {
            let a_val = a.get_path(key);
            let b_val = b.get_path(key);
            compare_values(a_val, b_val)
        });
    } else {
        // Sort directly
        arr.sort_by(|a, b| compare_values(Some(a), Some(b)));
    }

    Ok(Value::Array(arr))
}

/// Remove duplicates
pub fn unique(value: Value) -> Result<Value> {
    let arr = value_to_array(&value)?;
    let mut seen: HashSet<String> = HashSet::new();
    let mut result = Vec::new();

    for item in arr {
        let key = item.to_output_string();
        if !seen.contains(&key) {
            seen.insert(key);
            result.push(item.clone());
        }
    }

    Ok(Value::Array(result))
}

/// Sum numbers in array
pub fn sum(value: Value) -> Result<Value> {
    let arr = value_to_array(&value)?;
    let mut total = 0.0;
    let mut has_float = false;

    for item in arr {
        match item {
            Value::Number(Number::Integer(i)) => total += *i as f64,
            Value::Number(Number::Float(f)) => {
                total += f;
                has_float = true;
            }
            _ => {} // Skip non-numbers
        }
    }

    if has_float {
        Ok(Value::Number(Number::Float(total)))
    } else {
        Ok(Value::Number(Number::Integer(total as i64)))
    }
}

/// Average of numbers in array
pub fn avg(value: Value) -> Result<Value> {
    let arr = value_to_array(&value)?;
    if arr.is_empty() {
        return Ok(Value::Number(Number::Float(f64::NAN)));
    }

    let mut total = 0.0;
    let mut count = 0;

    for item in arr {
        match item {
            Value::Number(Number::Integer(i)) => {
                total += *i as f64;
                count += 1;
            }
            Value::Number(Number::Float(f)) => {
                total += f;
                count += 1;
            }
            _ => {} // Skip non-numbers
        }
    }

    if count == 0 {
        return Ok(Value::Number(Number::Float(f64::NAN)));
    }

    Ok(Value::Number(Number::Float(total / count as f64)))
}

/// Minimum value in array
pub fn min_filter(value: Value) -> Result<Value> {
    let arr = value_to_array(&value)?;
    if arr.is_empty() {
        return Err(TemplateError::filter_error("min", "array is empty"));
    }

    let mut min: Option<&Value> = None;

    for item in arr {
        match min {
            None => min = Some(item),
            Some(current) => {
                if compare_values(Some(item), Some(current)) == std::cmp::Ordering::Less {
                    min = Some(item);
                }
            }
        }
    }

    Ok(min.cloned().unwrap_or(Value::Null))
}

/// Maximum value in array
pub fn max_filter(value: Value) -> Result<Value> {
    let arr = value_to_array(&value)?;
    if arr.is_empty() {
        return Err(TemplateError::filter_error("max", "array is empty"));
    }

    let mut max: Option<&Value> = None;

    for item in arr {
        match max {
            None => max = Some(item),
            Some(current) => {
                if compare_values(Some(item), Some(current)) == std::cmp::Ordering::Greater {
                    max = Some(item);
                }
            }
        }
    }

    Ok(max.cloned().unwrap_or(Value::Null))
}

/// Extract a key from each element
pub fn map_filter(value: Value, args: Vec<Value>) -> Result<Value> {
    let arr = value_to_array(&value)?;
    let key = args
        .first()
        .and_then(|v| v.as_str())
        .ok_or_else(|| TemplateError::filter_error("map", "expected key argument"))?;

    let result: Vec<Value> = arr
        .iter()
        .filter_map(|item| item.get_path(key).cloned())
        .collect();

    Ok(Value::Array(result))
}

/// Keep elements where key is truthy
pub fn filter_filter(value: Value, args: Vec<Value>) -> Result<Value> {
    let arr = value_to_array(&value)?;
    let key = args
        .first()
        .and_then(|v| v.as_str())
        .ok_or_else(|| TemplateError::filter_error("filter", "expected key argument"))?;

    let result: Vec<Value> = arr
        .iter()
        .filter(|item| {
            item.get_path(key)
                .map(|v| v.is_truthy())
                .unwrap_or(false)
        })
        .cloned()
        .collect();

    Ok(Value::Array(result))
}

/// Remove elements where key is truthy
pub fn reject_filter(value: Value, args: Vec<Value>) -> Result<Value> {
    let arr = value_to_array(&value)?;
    let key = args
        .first()
        .and_then(|v| v.as_str())
        .ok_or_else(|| TemplateError::filter_error("reject", "expected key argument"))?;

    let result: Vec<Value> = arr
        .iter()
        .filter(|item| {
            !item
                .get_path(key)
                .map(|v| v.is_truthy())
                .unwrap_or(false)
        })
        .cloned()
        .collect();

    Ok(Value::Array(result))
}

/// Slice array
pub fn slice(value: Value, args: Vec<Value>) -> Result<Value> {
    let arr = value_to_array(&value)?;
    let len = arr.len() as i64;

    let start = args
        .first()
        .and_then(|v| v.as_i64())
        .ok_or_else(|| TemplateError::filter_error("slice", "expected start argument"))?;

    let end = args.get(1).and_then(|v| v.as_i64());

    // Handle negative indices
    let start_idx = if start < 0 {
        (len + start).max(0) as usize
    } else {
        (start as usize).min(arr.len())
    };

    let end_idx = match end {
        Some(e) if e < 0 => (len + e).max(0) as usize,
        Some(e) => (e as usize).min(arr.len()),
        None => arr.len(),
    };

    let result: Vec<Value> = arr[start_idx..end_idx.max(start_idx)].to_vec();
    Ok(Value::Array(result))
}

/// Convert value to array reference
fn value_to_array(value: &Value) -> Result<&Vec<Value>> {
    match value {
        Value::Array(arr) => Ok(arr),
        _ => Err(TemplateError::type_error("array", value.type_name(), "array filter")),
    }
}

/// Compare two optional values
fn compare_values(a: Option<&Value>, b: Option<&Value>) -> std::cmp::Ordering {
    match (a, b) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, Some(_)) => std::cmp::Ordering::Less,
        (Some(_), None) => std::cmp::Ordering::Greater,
        (Some(a), Some(b)) => compare_value(a, b),
    }
}

/// Compare two values
fn compare_value(a: &Value, b: &Value) -> std::cmp::Ordering {
    match (a, b) {
        (Value::Number(na), Value::Number(nb)) => {
            let fa = match na {
                Number::Integer(i) => *i as f64,
                Number::Float(f) => *f,
            };
            let fb = match nb {
                Number::Integer(i) => *i as f64,
                Number::Float(f) => *f,
            };
            fa.partial_cmp(&fb).unwrap_or(std::cmp::Ordering::Equal)
        }
        (Value::String(sa), Value::String(sb)) => sa.cmp(sb),
        (Value::Bool(ba), Value::Bool(bb)) => ba.cmp(bb),
        _ => {
            // Fall back to string comparison
            a.to_output_string().cmp(&b.to_output_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_array(items: Vec<i64>) -> Value {
        Value::Array(items.into_iter().map(|i| Value::Number(Number::Integer(i))).collect())
    }

    fn make_string_array(items: Vec<&str>) -> Value {
        Value::Array(items.into_iter().map(|s| Value::String(s.to_string())).collect())
    }

    #[test]
    fn test_first() {
        let arr = make_array(vec![1, 2, 3]);
        assert_eq!(first(arr).unwrap(), Value::Number(Number::Integer(1)));
    }

    #[test]
    fn test_first_empty() {
        let arr = Value::Array(vec![]);
        assert!(first(arr).is_err());
    }

    #[test]
    fn test_last() {
        let arr = make_array(vec![1, 2, 3]);
        assert_eq!(last(arr).unwrap(), Value::Number(Number::Integer(3)));
    }

    #[test]
    fn test_join() {
        let arr = make_string_array(vec!["a", "b", "c"]);
        let result = join(arr, vec![Value::String(", ".to_string())]).unwrap();
        assert_eq!(result, Value::String("a, b, c".to_string()));
    }

    #[test]
    fn test_join_empty() {
        let arr = Value::Array(vec![]);
        let result = join(arr, vec![Value::String(", ".to_string())]).unwrap();
        assert_eq!(result, Value::String("".to_string()));
    }

    #[test]
    fn test_sort_numbers() {
        let arr = make_array(vec![3, 1, 2]);
        let result = sort(arr, vec![]).unwrap();
        assert_eq!(result, make_array(vec![1, 2, 3]));
    }

    #[test]
    fn test_sort_strings() {
        let arr = make_string_array(vec!["c", "a", "b"]);
        let result = sort(arr, vec![]).unwrap();
        assert_eq!(result, make_string_array(vec!["a", "b", "c"]));
    }

    #[test]
    fn test_unique() {
        let arr = make_array(vec![1, 2, 2, 3, 3, 3]);
        let result = unique(arr).unwrap();
        assert_eq!(result, make_array(vec![1, 2, 3]));
    }

    #[test]
    fn test_unique_preserves_order() {
        let arr = make_array(vec![3, 1, 2, 1]);
        let result = unique(arr).unwrap();
        assert_eq!(result, make_array(vec![3, 1, 2]));
    }

    #[test]
    fn test_sum() {
        let arr = make_array(vec![1, 2, 3, 4]);
        let result = sum(arr).unwrap();
        assert_eq!(result, Value::Number(Number::Integer(10)));
    }

    #[test]
    fn test_sum_empty() {
        let arr = Value::Array(vec![]);
        let result = sum(arr).unwrap();
        assert_eq!(result, Value::Number(Number::Integer(0)));
    }

    #[test]
    fn test_avg() {
        let arr = make_array(vec![1, 2, 3, 4]);
        let result = avg(arr).unwrap();
        assert_eq!(result, Value::Number(Number::Float(2.5)));
    }

    #[test]
    fn test_min() {
        let arr = make_array(vec![3, 1, 2]);
        let result = min_filter(arr).unwrap();
        assert_eq!(result, Value::Number(Number::Integer(1)));
    }

    #[test]
    fn test_max() {
        let arr = make_array(vec![3, 1, 2]);
        let result = max_filter(arr).unwrap();
        assert_eq!(result, Value::Number(Number::Integer(3)));
    }

    #[test]
    fn test_slice_basic() {
        let arr = make_array(vec![1, 2, 3, 4, 5]);
        let result = slice(
            arr,
            vec![
                Value::Number(Number::Integer(1)),
                Value::Number(Number::Integer(4)),
            ],
        )
        .unwrap();
        assert_eq!(result, make_array(vec![2, 3, 4]));
    }

    #[test]
    fn test_slice_no_end() {
        let arr = make_array(vec![1, 2, 3, 4, 5]);
        let result = slice(arr, vec![Value::Number(Number::Integer(2))]).unwrap();
        assert_eq!(result, make_array(vec![3, 4, 5]));
    }

    #[test]
    fn test_slice_negative() {
        let arr = make_array(vec![1, 2, 3, 4, 5]);
        let result = slice(arr, vec![Value::Number(Number::Integer(-2))]).unwrap();
        assert_eq!(result, make_array(vec![4, 5]));
    }
}
