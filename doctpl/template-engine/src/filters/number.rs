//! Number filters

use crate::error::TemplateError;
use crate::value::{Number, Value};

pub fn filter_abs(value: Value) -> Result<Value, TemplateError> {
    match value {
        Value::Number(Number::Integer(i)) => Ok(Value::Number(Number::Integer(i.abs()))),
        Value::Number(Number::Float(f)) => Ok(Value::Number(Number::Float(f.abs()))),
        _ => Err(TemplateError::FilterError {
            filter: "abs".to_string(),
            message: "abs requires a number".to_string(),
        }),
    }
}

pub fn filter_round(value: Value, args: &[Value]) -> Result<Value, TemplateError> {
    let f = to_float(&value)?;

    let precision = args
        .first()
        .map(|v| match v {
            Value::Number(Number::Integer(n)) => Ok(*n as i32),
            _ => Err(TemplateError::FilterError {
                filter: "round".to_string(),
                message: "Precision must be an integer".to_string(),
            }),
        })
        .transpose()?
        .unwrap_or(0);

    if precision == 0 {
        Ok(Value::Number(Number::Float(f.round())))
    } else {
        let multiplier = 10_f64.powi(precision);
        let rounded = (f * multiplier).round() / multiplier;
        Ok(Value::Number(Number::Float(rounded)))
    }
}

pub fn filter_floor(value: Value) -> Result<Value, TemplateError> {
    let f = to_float(&value)?;
    Ok(Value::Number(Number::Float(f.floor())))
}

pub fn filter_ceil(value: Value) -> Result<Value, TemplateError> {
    let f = to_float(&value)?;
    Ok(Value::Number(Number::Float(f.ceil())))
}

pub fn filter_format_number(value: Value, args: &[Value]) -> Result<Value, TemplateError> {
    let f = to_float(&value)?;

    let precision = args
        .first()
        .map(|v| match v {
            Value::Number(Number::Integer(n)) => Ok(*n as usize),
            _ => Err(TemplateError::FilterError {
                filter: "format_number".to_string(),
                message: "Precision must be an integer".to_string(),
            }),
        })
        .transpose()?;

    // Format with thousands separator
    let formatted = if let Some(prec) = precision {
        format_with_thousands(f, prec)
    } else {
        // No decimal places specified - format as integer if whole number
        if f.fract() == 0.0 {
            format_with_thousands(f, 0)
        } else {
            format_with_thousands(f, 2)
        }
    };

    Ok(Value::String(formatted))
}

fn to_float(value: &Value) -> Result<f64, TemplateError> {
    match value {
        Value::Number(Number::Integer(i)) => Ok(*i as f64),
        Value::Number(Number::Float(f)) => Ok(*f),
        _ => Err(TemplateError::FilterError {
            filter: "number".to_string(),
            message: "Expected a number".to_string(),
        }),
    }
}

fn format_with_thousands(num: f64, decimal_places: usize) -> String {
    let formatted = format!("{:.prec$}", num, prec = decimal_places);
    let parts: Vec<&str> = formatted.split('.').collect();
    let integer_part = parts[0];
    let decimal_part = parts.get(1);

    // Add thousands separators to integer part
    let negative = integer_part.starts_with('-');
    let digits: Vec<char> = integer_part.chars().filter(|c| c.is_ascii_digit()).collect();

    // Build string with commas from right to left
    let mut with_commas = String::new();
    for (i, c) in digits.iter().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            with_commas.push(',');
        }
        with_commas.push(*c);
    }
    let with_commas: String = with_commas.chars().rev().collect();

    let result = if negative {
        format!("-{}", with_commas)
    } else {
        with_commas
    };

    if let Some(dec) = decimal_part {
        format!("{}.{}", result, dec)
    } else {
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_abs_negative() {
        let result = filter_abs(Value::Number(Number::Integer(-5))).unwrap();
        assert_eq!(result, Value::Number(Number::Integer(5)));
    }

    #[test]
    fn test_abs_positive() {
        let result = filter_abs(Value::Number(Number::Integer(5))).unwrap();
        assert_eq!(result, Value::Number(Number::Integer(5)));
    }

    #[test]
    fn test_abs_float() {
        let result = filter_abs(Value::Number(Number::Float(-3.14))).unwrap();
        if let Value::Number(Number::Float(f)) = result {
            assert!((f - 3.14).abs() < 0.001);
        } else {
            panic!("Expected float");
        }
    }

    #[test]
    fn test_round() {
        let result = filter_round(Value::Number(Number::Float(3.6)), &[]).unwrap();
        if let Value::Number(Number::Float(f)) = result {
            assert!((f - 4.0).abs() < 0.001);
        } else {
            panic!("Expected float");
        }
    }

    #[test]
    fn test_round_precision() {
        let result = filter_round(
            Value::Number(Number::Float(3.567)),
            &[Value::Number(Number::Integer(2))],
        )
        .unwrap();
        if let Value::Number(Number::Float(f)) = result {
            assert!((f - 3.57).abs() < 0.001);
        } else {
            panic!("Expected float");
        }
    }

    #[test]
    fn test_floor() {
        let result = filter_floor(Value::Number(Number::Float(3.9))).unwrap();
        if let Value::Number(Number::Float(f)) = result {
            assert!((f - 3.0).abs() < 0.001);
        } else {
            panic!("Expected float");
        }
    }

    #[test]
    fn test_ceil() {
        let result = filter_ceil(Value::Number(Number::Float(3.1))).unwrap();
        if let Value::Number(Number::Float(f)) = result {
            assert!((f - 4.0).abs() < 0.001);
        } else {
            panic!("Expected float");
        }
    }

    #[test]
    fn test_format_number_thousands() {
        let result = filter_format_number(Value::Number(Number::Integer(1234567)), &[]).unwrap();
        assert_eq!(result, Value::String("1,234,567".to_string()));
    }

    #[test]
    fn test_format_number_precision() {
        let result = filter_format_number(
            Value::Number(Number::Float(1234.5)),
            &[Value::Number(Number::Integer(2))],
        )
        .unwrap();
        assert_eq!(result, Value::String("1,234.50".to_string()));
    }

    #[test]
    fn test_format_number_small() {
        let result = filter_format_number(Value::Number(Number::Integer(42)), &[]).unwrap();
        assert_eq!(result, Value::String("42".to_string()));
    }
}
