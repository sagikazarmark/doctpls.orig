//! Date filters

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, TimeZone, Timelike, Utc};

use crate::error::TemplateError;
use crate::value::{Number, Value};

pub fn filter_date(value: Value, args: &[Value]) -> Result<Value, TemplateError> {
    let format = args
        .first()
        .map(|v| v.to_output_string())
        .unwrap_or_else(|| "%Y-%m-%d".to_string());

    let dt = parse_datetime(&value)?;
    let formatted = format_datetime(&dt, &format);

    Ok(Value::String(formatted))
}

pub fn filter_date_add(value: Value, args: &[Value]) -> Result<Value, TemplateError> {
    if args.len() < 2 {
        return Err(TemplateError::FilterError {
            filter: "date_add".to_string(),
            message: "date_add requires two arguments: amount, unit".to_string(),
        });
    }

    let amount = match &args[0] {
        Value::Number(Number::Integer(n)) => *n,
        _ => {
            return Err(TemplateError::FilterError {
                filter: "date_add".to_string(),
                message: "Amount must be an integer".to_string(),
            })
        }
    };

    let unit = args[1].to_output_string();
    let dt = parse_datetime(&value)?;
    let new_dt = add_duration(dt, amount, &unit)?;

    Ok(Value::String(new_dt.format("%Y-%m-%dT%H:%M:%SZ").to_string()))
}

pub fn filter_date_sub(value: Value, args: &[Value]) -> Result<Value, TemplateError> {
    if args.len() < 2 {
        return Err(TemplateError::FilterError {
            filter: "date_sub".to_string(),
            message: "date_sub requires two arguments: amount, unit".to_string(),
        });
    }

    let amount = match &args[0] {
        Value::Number(Number::Integer(n)) => -*n,
        _ => {
            return Err(TemplateError::FilterError {
                filter: "date_sub".to_string(),
                message: "Amount must be an integer".to_string(),
            })
        }
    };

    let unit = args[1].to_output_string();
    let dt = parse_datetime(&value)?;
    let new_dt = add_duration(dt, amount, &unit)?;

    Ok(Value::String(new_dt.format("%Y-%m-%dT%H:%M:%SZ").to_string()))
}

fn parse_datetime(value: &Value) -> Result<DateTime<Utc>, TemplateError> {
    match value {
        Value::String(s) => {
            // Try ISO 8601 with timezone
            if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
                return Ok(dt.with_timezone(&Utc));
            }

            // Try ISO 8601 without timezone
            if let Ok(dt) = NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S") {
                return Ok(Utc.from_utc_datetime(&dt));
            }

            // Try date only
            if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
                let dt = d.and_hms_opt(0, 0, 0).unwrap();
                return Ok(Utc.from_utc_datetime(&dt));
            }

            Err(TemplateError::FilterError {
                filter: "date".to_string(),
                message: format!("Cannot parse date: {}", s),
            })
        }
        Value::Number(Number::Integer(ts)) => {
            // Unix timestamp
            Ok(DateTime::from_timestamp(*ts, 0)
                .ok_or_else(|| TemplateError::FilterError {
                    filter: "date".to_string(),
                    message: format!("Invalid timestamp: {}", ts),
                })?)
        }
        _ => Err(TemplateError::FilterError {
            filter: "date".to_string(),
            message: "Expected string or number for date".to_string(),
        }),
    }
}

fn format_datetime(dt: &DateTime<Utc>, format: &str) -> String {
    dt.format(format).to_string()
}

fn add_duration(dt: DateTime<Utc>, amount: i64, unit: &str) -> Result<DateTime<Utc>, TemplateError> {
    let result = match unit.to_lowercase().as_str() {
        "second" | "seconds" => dt + Duration::seconds(amount),
        "minute" | "minutes" => dt + Duration::minutes(amount),
        "hour" | "hours" => dt + Duration::hours(amount),
        "day" | "days" => dt + Duration::days(amount),
        "week" | "weeks" => dt + Duration::weeks(amount),
        "month" | "months" => {
            // Handle months specially
            let months = amount as i32;
            let new_month = dt.month() as i32 + months;
            let years_offset = (new_month - 1).div_euclid(12);
            let month = ((new_month - 1).rem_euclid(12) + 1) as u32;
            let year = dt.year() + years_offset;

            // Handle day overflow (e.g., Jan 31 + 1 month = Feb 28/29)
            let max_day = days_in_month(year, month);
            let day = dt.day().min(max_day);

            // Create new date directly to avoid intermediate invalid states
            let new_date = NaiveDate::from_ymd_opt(year, month, day)
                .ok_or_else(|| TemplateError::FilterError {
                    filter: "date_add".to_string(),
                    message: "Invalid date result".to_string(),
                })?;
            let new_dt = new_date.and_hms_opt(dt.hour(), dt.minute(), dt.second())
                .ok_or_else(|| TemplateError::FilterError {
                    filter: "date_add".to_string(),
                    message: "Invalid time result".to_string(),
                })?;
            Utc.from_utc_datetime(&new_dt)
        }
        "year" | "years" => {
            let years = amount as i32;
            let new_year = dt.year() + years;

            // Handle Feb 29 in non-leap years
            let max_day = days_in_month(new_year, dt.month());
            let day = dt.day().min(max_day);

            // Create new date directly to avoid intermediate invalid states
            let new_date = NaiveDate::from_ymd_opt(new_year, dt.month(), day)
                .ok_or_else(|| TemplateError::FilterError {
                    filter: "date_add".to_string(),
                    message: "Invalid date result".to_string(),
                })?;
            let new_dt = new_date.and_hms_opt(dt.hour(), dt.minute(), dt.second())
                .ok_or_else(|| TemplateError::FilterError {
                    filter: "date_add".to_string(),
                    message: "Invalid time result".to_string(),
                })?;
            Utc.from_utc_datetime(&new_dt)
        }
        _ => {
            return Err(TemplateError::FilterError {
                filter: "date_add".to_string(),
                message: format!("Unknown unit: {}", unit),
            })
        }
    };

    Ok(result)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_date_iso() {
        let result = filter_date(
            Value::String("2024-03-15T10:30:00Z".to_string()),
            &[Value::String("%Y-%m-%d".to_string())],
        )
        .unwrap();
        assert_eq!(result, Value::String("2024-03-15".to_string()));
    }

    #[test]
    fn test_date_format() {
        let result = filter_date(
            Value::String("2024-03-15".to_string()),
            &[Value::String("%B %d, %Y".to_string())],
        )
        .unwrap();
        assert_eq!(result, Value::String("March 15, 2024".to_string()));
    }

    #[test]
    fn test_date_add_days() {
        let result = filter_date_add(
            Value::String("2024-03-15".to_string()),
            &[
                Value::Number(Number::Integer(7)),
                Value::String("days".to_string()),
            ],
        )
        .unwrap();
        assert!(result.to_output_string().starts_with("2024-03-22"));
    }

    #[test]
    fn test_date_sub_days() {
        let result = filter_date_sub(
            Value::String("2024-03-15".to_string()),
            &[
                Value::Number(Number::Integer(7)),
                Value::String("days".to_string()),
            ],
        )
        .unwrap();
        assert!(result.to_output_string().starts_with("2024-03-08"));
    }

    #[test]
    fn test_date_add_months() {
        let result = filter_date_add(
            Value::String("2024-01-31".to_string()),
            &[
                Value::Number(Number::Integer(1)),
                Value::String("month".to_string()),
            ],
        )
        .unwrap();
        // Jan 31 + 1 month = Feb 29 (2024 is leap year)
        assert!(result.to_output_string().starts_with("2024-02-29"));
    }

    #[test]
    fn test_date_add_years_leap() {
        let result = filter_date_add(
            Value::String("2024-02-29".to_string()),
            &[
                Value::Number(Number::Integer(1)),
                Value::String("year".to_string()),
            ],
        )
        .unwrap();
        // Feb 29 2024 + 1 year = Feb 28 2025 (not a leap year)
        assert!(result.to_output_string().starts_with("2025-02-28"));
    }
}
