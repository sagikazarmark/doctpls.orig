//! Number filters for templates.

use crate::error::{Result, TemplateError};
use crate::value::{Number, Value};

/// Get absolute value
pub fn abs(value: Value) -> Result<Value> {
    match value {
        Value::Number(Number::Integer(i)) => Ok(Value::Number(Number::Integer(i.abs()))),
        Value::Number(Number::Float(f)) => Ok(Value::Number(Number::Float(f.abs()))),
        _ => Err(TemplateError::type_error("number", value.type_name(), "abs")),
    }
}

/// Round to integer or specified precision
pub fn round(value: Value, args: Vec<Value>) -> Result<Value> {
    let f = value_to_float(&value)?;
    let precision = args.first().and_then(|v| v.as_i64()).unwrap_or(0) as i32;

    if precision == 0 {
        Ok(Value::Number(Number::Float(f.round())))
    } else {
        let multiplier = 10f64.powi(precision);
        let rounded = (f * multiplier).round() / multiplier;
        Ok(Value::Number(Number::Float(rounded)))
    }
}

/// Round down (floor)
pub fn floor(value: Value) -> Result<Value> {
    let f = value_to_float(&value)?;
    Ok(Value::Number(Number::Float(f.floor())))
}

/// Round up (ceiling)
pub fn ceil(value: Value) -> Result<Value> {
    let f = value_to_float(&value)?;
    Ok(Value::Number(Number::Float(f.ceil())))
}

/// Format number with thousands separators and optional precision
pub fn format_number(value: Value, args: Vec<Value>) -> Result<Value> {
    let f = value_to_float(&value)?;
    let precision = args.first().and_then(|v| v.as_i64());

    // Format with precision if specified
    let formatted = if let Some(prec) = precision {
        format!("{:.prec$}", f, prec = prec as usize)
    } else if f.fract() == 0.0 {
        format!("{:.0}", f)
    } else {
        format!("{}", f)
    };

    // Add thousands separators
    let result = add_thousands_separators(&formatted);
    Ok(Value::String(result))
}

/// Add thousands separators to a formatted number string
fn add_thousands_separators(s: &str) -> String {
    let parts: Vec<&str> = s.split('.').collect();
    let integer_part = parts[0];
    let decimal_part = parts.get(1);

    // Handle negative numbers
    let (sign, digits) = if integer_part.starts_with('-') {
        ("-", &integer_part[1..])
    } else {
        ("", integer_part)
    };

    // Add commas to integer part (working from right to left)
    let chars: Vec<char> = digits.chars().collect();
    let mut result = String::new();
    for (i, c) in chars.iter().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.push(',');
        }
        result.push(*c);
    }
    let with_commas: String = result.chars().rev().collect();

    match decimal_part {
        Some(dec) => format!("{}{}.{}", sign, with_commas, dec),
        None => format!("{}{}", sign, with_commas),
    }
}

/// Convert value to f64
fn value_to_float(value: &Value) -> Result<f64> {
    match value {
        Value::Number(Number::Integer(i)) => Ok(*i as f64),
        Value::Number(Number::Float(f)) => Ok(*f),
        _ => Err(TemplateError::type_error("number", value.type_name(), "number filter")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_abs() {
        assert_eq!(
            abs(Value::Number(Number::Integer(-5))).unwrap(),
            Value::Number(Number::Integer(5))
        );
        assert_eq!(
            abs(Value::Number(Number::Integer(5))).unwrap(),
            Value::Number(Number::Integer(5))
        );
        assert_eq!(
            abs(Value::Number(Number::Float(-3.14))).unwrap(),
            Value::Number(Number::Float(3.14))
        );
    }

    #[test]
    fn test_round() {
        // Round to integer
        assert_eq!(
            round(Value::Number(Number::Float(3.6)), vec![]).unwrap(),
            Value::Number(Number::Float(4.0))
        );
        assert_eq!(
            round(Value::Number(Number::Float(3.4)), vec![]).unwrap(),
            Value::Number(Number::Float(3.0))
        );
        assert_eq!(
            round(Value::Number(Number::Float(3.5)), vec![]).unwrap(),
            Value::Number(Number::Float(4.0))
        );

        // Round to precision
        let result = round(
            Value::Number(Number::Float(3.567)),
            vec![Value::Number(Number::Integer(2))],
        )
        .unwrap();
        if let Value::Number(Number::Float(f)) = result {
            assert!((f - 3.57).abs() < 0.001);
        } else {
            panic!("expected float");
        }
    }

    #[test]
    fn test_floor() {
        assert_eq!(
            floor(Value::Number(Number::Float(3.9))).unwrap(),
            Value::Number(Number::Float(3.0))
        );
        assert_eq!(
            floor(Value::Number(Number::Float(-3.1))).unwrap(),
            Value::Number(Number::Float(-4.0))
        );
    }

    #[test]
    fn test_ceil() {
        assert_eq!(
            ceil(Value::Number(Number::Float(3.1))).unwrap(),
            Value::Number(Number::Float(4.0))
        );
        assert_eq!(
            ceil(Value::Number(Number::Float(-3.9))).unwrap(),
            Value::Number(Number::Float(-3.0))
        );
    }

    #[test]
    fn test_format_number() {
        assert_eq!(
            format_number(Value::Number(Number::Integer(1234567)), vec![]).unwrap(),
            Value::String("1,234,567".to_string())
        );
        assert_eq!(
            format_number(
                Value::Number(Number::Float(1234.5)),
                vec![Value::Number(Number::Integer(2))]
            )
            .unwrap(),
            Value::String("1,234.50".to_string())
        );
        assert_eq!(
            format_number(Value::Number(Number::Integer(42)), vec![]).unwrap(),
            Value::String("42".to_string())
        );
    }

    #[test]
    fn test_add_thousands_separators() {
        assert_eq!(add_thousands_separators("1234567"), "1,234,567");
        assert_eq!(add_thousands_separators("123"), "123");
        assert_eq!(add_thousands_separators("1234.56"), "1,234.56");
        assert_eq!(add_thousands_separators("-1234567"), "-1,234,567");
    }
}
