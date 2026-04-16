//! Date filters for templates.

use chrono::{DateTime, Duration, Months, NaiveDate, NaiveDateTime, TimeZone, Utc};

use crate::error::{Result, TemplateError};
use crate::value::{Number, Value};

/// Format a date
pub fn date_format(value: Value, args: Vec<Value>) -> Result<Value> {
    let format_str = args
        .first()
        .and_then(|v| v.as_str())
        .ok_or_else(|| TemplateError::filter_error("date", "expected format argument"))?;

    let datetime = parse_datetime(&value)?;
    let formatted = datetime.format(format_str).to_string();
    Ok(Value::String(formatted))
}

/// Add time to a date
pub fn date_add(value: Value, args: Vec<Value>) -> Result<Value> {
    if args.len() < 2 {
        return Err(TemplateError::filter_error(
            "date_add",
            "expected amount and unit arguments",
        ));
    }

    let amount = args[0]
        .as_i64()
        .ok_or_else(|| TemplateError::filter_error("date_add", "amount must be a number"))?;
    let unit = args[1]
        .as_str()
        .ok_or_else(|| TemplateError::filter_error("date_add", "unit must be a string"))?;

    let datetime = parse_datetime(&value)?;
    let result = add_duration(datetime, amount, unit)?;
    Ok(Value::String(result.format("%Y-%m-%d").to_string()))
}

/// Subtract time from a date
pub fn date_sub(value: Value, args: Vec<Value>) -> Result<Value> {
    if args.len() < 2 {
        return Err(TemplateError::filter_error(
            "date_sub",
            "expected amount and unit arguments",
        ));
    }

    let amount = args[0]
        .as_i64()
        .ok_or_else(|| TemplateError::filter_error("date_sub", "amount must be a number"))?;
    let unit = args[1]
        .as_str()
        .ok_or_else(|| TemplateError::filter_error("date_sub", "unit must be a string"))?;

    let datetime = parse_datetime(&value)?;
    let result = add_duration(datetime, -amount, unit)?;
    Ok(Value::String(result.format("%Y-%m-%d").to_string()))
}

/// Parse a value as a datetime
fn parse_datetime(value: &Value) -> Result<DateTime<Utc>> {
    match value {
        Value::Number(Number::Integer(timestamp)) => {
            // Unix timestamp
            DateTime::from_timestamp(*timestamp, 0)
                .ok_or_else(|| TemplateError::filter_error("date", "invalid unix timestamp"))
        }
        Value::Number(Number::Float(timestamp)) => {
            // Unix timestamp as float
            let secs = *timestamp as i64;
            let nsecs = ((*timestamp - secs as f64) * 1_000_000_000.0) as u32;
            DateTime::from_timestamp(secs, nsecs)
                .ok_or_else(|| TemplateError::filter_error("date", "invalid unix timestamp"))
        }
        Value::String(s) => parse_date_string(s),
        _ => Err(TemplateError::type_error(
            "date string or timestamp",
            value.type_name(),
            "date",
        )),
    }
}

/// Parse a date string in various formats
fn parse_date_string(s: &str) -> Result<DateTime<Utc>> {
    // Try ISO 8601 with timezone
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Ok(dt.with_timezone(&Utc));
    }

    // Try ISO 8601 without timezone
    if let Ok(dt) = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S") {
        return Ok(Utc.from_utc_datetime(&dt));
    }

    // Try date only
    if let Ok(date) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        let datetime = date.and_hms_opt(0, 0, 0).unwrap();
        return Ok(Utc.from_utc_datetime(&datetime));
    }

    // Try common US format
    if let Ok(date) = NaiveDate::parse_from_str(s, "%m/%d/%Y") {
        let datetime = date.and_hms_opt(0, 0, 0).unwrap();
        return Ok(Utc.from_utc_datetime(&datetime));
    }

    Err(TemplateError::filter_error(
        "date",
        format!("unable to parse date: {}", s),
    ))
}

/// Add a duration to a datetime
fn add_duration(datetime: DateTime<Utc>, amount: i64, unit: &str) -> Result<DateTime<Utc>> {
    match unit {
        "seconds" | "second" => Ok(datetime + Duration::seconds(amount)),
        "minutes" | "minute" => Ok(datetime + Duration::minutes(amount)),
        "hours" | "hour" => Ok(datetime + Duration::hours(amount)),
        "days" | "day" => Ok(datetime + Duration::days(amount)),
        "weeks" | "week" => Ok(datetime + Duration::weeks(amount)),
        "months" | "month" => {
            if amount >= 0 {
                datetime
                    .checked_add_months(Months::new(amount as u32))
                    .ok_or_else(|| TemplateError::filter_error("date_add", "date overflow"))
            } else {
                datetime
                    .checked_sub_months(Months::new((-amount) as u32))
                    .ok_or_else(|| TemplateError::filter_error("date_sub", "date underflow"))
            }
        }
        "years" | "year" => {
            // Add years by adding 12 months per year
            let months = amount * 12;
            if months >= 0 {
                datetime
                    .checked_add_months(Months::new(months as u32))
                    .ok_or_else(|| TemplateError::filter_error("date_add", "date overflow"))
            } else {
                datetime
                    .checked_sub_months(Months::new((-months) as u32))
                    .ok_or_else(|| TemplateError::filter_error("date_sub", "date underflow"))
            }
        }
        _ => Err(TemplateError::filter_error(
            "date_add",
            format!("unknown time unit: {}", unit),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_date_format_iso() {
        let result = date_format(
            Value::String("2024-03-15T10:30:00Z".to_string()),
            vec![Value::String("%Y-%m-%d".to_string())],
        )
        .unwrap();
        assert_eq!(result, Value::String("2024-03-15".to_string()));
    }

    #[test]
    fn test_date_format_full() {
        let result = date_format(
            Value::String("2024-03-15".to_string()),
            vec![Value::String("%B %d, %Y".to_string())],
        )
        .unwrap();
        assert_eq!(result, Value::String("March 15, 2024".to_string()));
    }

    #[test]
    fn test_date_format_time() {
        let result = date_format(
            Value::String("2024-03-15T14:30:00Z".to_string()),
            vec![Value::String("%H:%M".to_string())],
        )
        .unwrap();
        assert_eq!(result, Value::String("14:30".to_string()));
    }

    #[test]
    fn test_date_add_days() {
        let result = date_add(
            Value::String("2024-03-15".to_string()),
            vec![
                Value::Number(Number::Integer(7)),
                Value::String("days".to_string()),
            ],
        )
        .unwrap();
        assert_eq!(result, Value::String("2024-03-22".to_string()));
    }

    #[test]
    fn test_date_sub_days() {
        let result = date_sub(
            Value::String("2024-03-15".to_string()),
            vec![
                Value::Number(Number::Integer(7)),
                Value::String("days".to_string()),
            ],
        )
        .unwrap();
        assert_eq!(result, Value::String("2024-03-08".to_string()));
    }

    #[test]
    fn test_date_add_months() {
        let result = date_add(
            Value::String("2024-01-31".to_string()),
            vec![
                Value::Number(Number::Integer(1)),
                Value::String("month".to_string()),
            ],
        )
        .unwrap();
        // January 31 + 1 month = February 29 (2024 is a leap year)
        assert_eq!(result, Value::String("2024-02-29".to_string()));
    }

    #[test]
    fn test_date_from_timestamp() {
        // Timestamp for 2024-03-15 00:00:00 UTC
        let timestamp = 1710460800i64;
        let result = date_format(
            Value::Number(Number::Integer(timestamp)),
            vec![Value::String("%Y-%m-%d".to_string())],
        )
        .unwrap();
        assert_eq!(result, Value::String("2024-03-15".to_string()));
    }
}
