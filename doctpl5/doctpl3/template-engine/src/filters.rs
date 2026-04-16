//! Custom filters for the template engine.
//!
//! These filters extend MiniJinja's built-in filters with additional
//! functionality for date/time formatting, number formatting, and string utilities.

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use minijinja::{Environment, Error, ErrorKind, Value};

/// Register all custom filters with the MiniJinja environment.
pub fn register_custom_filters(env: &mut Environment) {
    env.add_filter("format_date", filter_format_date);
    env.add_filter("format_datetime", filter_format_datetime);
    env.add_filter("format_number", filter_format_number);
    env.add_filter("format_currency", filter_format_currency);
    env.add_filter("pad_start", filter_pad_start);
    env.add_filter("pad_end", filter_pad_end);
}

/// Format a date string using the given format.
///
/// # Arguments
/// * `value` - A date string (ISO 8601 format: YYYY-MM-DD)
/// * `format` - A chrono format string (e.g., "%B %d, %Y" for "January 15, 2024")
///
/// # Example
/// ```jinja
/// {{ "2024-01-15" | format_date("%B %d, %Y") }}
/// ```
fn filter_format_date(value: &str, format: &str) -> Result<String, Error> {
    // Try to parse as ISO date (YYYY-MM-DD)
    match NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        Ok(date) => Ok(date.format(format).to_string()),
        Err(_) => {
            // Try other common formats
            for input_format in &["%Y/%m/%d", "%d-%m-%Y", "%d/%m/%Y", "%m/%d/%Y"] {
                if let Ok(date) = NaiveDate::parse_from_str(value, input_format) {
                    return Ok(date.format(format).to_string());
                }
            }
            Err(Error::new(
                ErrorKind::InvalidOperation,
                format!("Cannot parse date: {}", value),
            ))
        }
    }
}

/// Format a datetime string using the given format.
///
/// # Arguments
/// * `value` - A datetime string (ISO 8601 format)
/// * `format` - A chrono format string
///
/// # Example
/// ```jinja
/// {{ "2024-01-15T10:30:00" | format_datetime("%B %d, %Y at %I:%M %p") }}
/// ```
fn filter_format_datetime(value: &str, format: &str) -> Result<String, Error> {
    // Try to parse as ISO datetime with timezone
    if let Ok(dt) = DateTime::parse_from_rfc3339(value) {
        return Ok(dt.format(format).to_string());
    }

    // Try to parse as naive datetime
    for input_format in &[
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S%.f",
    ] {
        if let Ok(dt) = NaiveDateTime::parse_from_str(value, input_format) {
            return Ok(dt.format(format).to_string());
        }
    }

    // Try parsing as UTC datetime
    if let Ok(dt) = value.parse::<DateTime<Utc>>() {
        return Ok(dt.format(format).to_string());
    }

    Err(Error::new(
        ErrorKind::InvalidOperation,
        format!("Cannot parse datetime: {}", value),
    ))
}

/// Format a number with optional decimal places.
///
/// # Arguments
/// * `value` - The number to format
/// * `decimals` - Optional number of decimal places (default: 2)
///
/// # Example
/// ```jinja
/// {{ 1234.5678 | format_number(2) }}  {# outputs "1,234.57" #}
/// ```
fn filter_format_number(value: Value, decimals: Option<i32>) -> Result<String, Error> {
    let num = value.as_f64().ok_or_else(|| {
        Error::new(
            ErrorKind::InvalidOperation,
            format!("Cannot convert to number: {}", value),
        )
    })?;

    let decimals = decimals.unwrap_or(2) as usize;

    // Format with thousands separators
    let formatted = format!("{:.prec$}", num, prec = decimals);

    // Add thousands separators
    let parts: Vec<&str> = formatted.split('.').collect();
    let integer_part = parts[0];
    let decimal_part = parts.get(1);

    let with_separators = add_thousands_separator(integer_part);

    match decimal_part {
        Some(dec) => Ok(format!("{}.{}", with_separators, dec)),
        None => Ok(with_separators),
    }
}

/// Add thousands separators to an integer string.
fn add_thousands_separator(s: &str) -> String {
    let negative = s.starts_with('-');
    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();

    let mut result = String::new();
    for (i, c) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.push(',');
        }
        result.push(c);
    }

    let formatted: String = result.chars().rev().collect();
    if negative {
        format!("-{}", formatted)
    } else {
        formatted
    }
}

/// Format a number as currency.
///
/// # Arguments
/// * `value` - The number to format
/// * `currency` - The currency symbol or code (e.g., "$", "EUR", "USD")
///
/// # Example
/// ```jinja
/// {{ 1234.56 | format_currency("$") }}  {# outputs "$1,234.56" #}
/// ```
fn filter_format_currency(value: Value, currency: &str) -> Result<String, Error> {
    let num = value.as_f64().ok_or_else(|| {
        Error::new(
            ErrorKind::InvalidOperation,
            format!("Cannot convert to number: {}", value),
        )
    })?;

    let formatted = filter_format_number(Value::from(num), Some(2))?;

    // Handle common currency symbols and codes
    match currency.to_uppercase().as_str() {
        "$" | "USD" => Ok(format!("${}", formatted)),
        "€" | "EUR" => Ok(format!("€{}", formatted)),
        "£" | "GBP" => Ok(format!("£{}", formatted)),
        "¥" | "JPY" | "CNY" => Ok(format!("¥{}", formatted)),
        _ => Ok(format!("{} {}", currency, formatted)),
    }
}

/// Pad a string at the start to reach the specified length.
///
/// # Arguments
/// * `value` - The string to pad
/// * `length` - The target length
/// * `char` - The character to pad with (default: space)
///
/// # Example
/// ```jinja
/// {{ "42" | pad_start(5, "0") }}  {# outputs "00042" #}
/// ```
fn filter_pad_start(value: &str, length: usize, char: Option<&str>) -> String {
    let pad_char = char.and_then(|s| s.chars().next()).unwrap_or(' ');
    let current_len = value.chars().count();

    if current_len >= length {
        value.to_string()
    } else {
        let padding: String = std::iter::repeat(pad_char).take(length - current_len).collect();
        format!("{}{}", padding, value)
    }
}

/// Pad a string at the end to reach the specified length.
///
/// # Arguments
/// * `value` - The string to pad
/// * `length` - The target length
/// * `char` - The character to pad with (default: space)
///
/// # Example
/// ```jinja
/// {{ "Hello" | pad_end(10, ".") }}  {# outputs "Hello....." #}
/// ```
fn filter_pad_end(value: &str, length: usize, char: Option<&str>) -> String {
    let pad_char = char.and_then(|s| s.chars().next()).unwrap_or(' ');
    let current_len = value.chars().count();

    if current_len >= length {
        value.to_string()
    } else {
        let padding: String = std::iter::repeat(pad_char).take(length - current_len).collect();
        format!("{}{}", value, padding)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_date() {
        assert_eq!(
            filter_format_date("2024-01-15", "%B %d, %Y").unwrap(),
            "January 15, 2024"
        );
        assert_eq!(
            filter_format_date("2024-01-15", "%m/%d/%Y").unwrap(),
            "01/15/2024"
        );
    }

    #[test]
    fn test_format_date_alternate_formats() {
        assert_eq!(
            filter_format_date("2024/01/15", "%Y-%m-%d").unwrap(),
            "2024-01-15"
        );
    }

    #[test]
    fn test_format_date_invalid() {
        assert!(filter_format_date("invalid", "%Y-%m-%d").is_err());
    }

    #[test]
    fn test_format_datetime() {
        assert_eq!(
            filter_format_datetime("2024-01-15T10:30:00", "%B %d, %Y %H:%M").unwrap(),
            "January 15, 2024 10:30"
        );
    }

    #[test]
    fn test_format_number() {
        assert_eq!(
            filter_format_number(Value::from(1234.5678), Some(2)).unwrap(),
            "1,234.57"
        );
        assert_eq!(
            filter_format_number(Value::from(1234567.89), Some(2)).unwrap(),
            "1,234,567.89"
        );
        assert_eq!(
            filter_format_number(Value::from(123.0), Some(0)).unwrap(),
            "123"
        );
    }

    #[test]
    fn test_format_number_negative() {
        assert_eq!(
            filter_format_number(Value::from(-1234.56), Some(2)).unwrap(),
            "-1,234.56"
        );
    }

    #[test]
    fn test_format_currency() {
        assert_eq!(
            filter_format_currency(Value::from(1234.56), "$").unwrap(),
            "$1,234.56"
        );
        assert_eq!(
            filter_format_currency(Value::from(1234.56), "EUR").unwrap(),
            "€1,234.56"
        );
        assert_eq!(
            filter_format_currency(Value::from(1234.56), "£").unwrap(),
            "£1,234.56"
        );
    }

    #[test]
    fn test_pad_start() {
        assert_eq!(filter_pad_start("42", 5, Some("0")), "00042");
        assert_eq!(filter_pad_start("42", 5, None), "   42");
        assert_eq!(filter_pad_start("hello", 3, Some("0")), "hello");
    }

    #[test]
    fn test_pad_end() {
        assert_eq!(filter_pad_end("Hello", 10, Some(".")), "Hello.....");
        assert_eq!(filter_pad_end("Hello", 10, None), "Hello     ");
        assert_eq!(filter_pad_end("Hello World", 5, Some(".")), "Hello World");
    }

    #[test]
    fn test_add_thousands_separator() {
        assert_eq!(add_thousands_separator("1234567"), "1,234,567");
        assert_eq!(add_thousands_separator("123"), "123");
        assert_eq!(add_thousands_separator("12"), "12");
        assert_eq!(add_thousands_separator("-1234567"), "-1,234,567");
    }
}
