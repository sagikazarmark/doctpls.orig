//! Custom MiniJinja filters for document templates.

use minijinja::{Environment, Error, ErrorKind, Value};

/// Registers all custom filters with the MiniJinja environment.
pub fn register_filters(env: &mut Environment) {
    env.add_filter("format_date", format_date);
    env.add_filter("format_number", format_number);
    env.add_filter("format_currency", format_currency);
    env.add_filter("pluralize", pluralize);
    env.add_filter("titlecase", titlecase);
    env.add_filter("nl2br", nl2br);
    env.add_filter("default_if_none", default_if_none);
    env.add_filter("yesno", yesno);
}

/// Formats a date string with a given format.
///
/// Usage: `{{ date | format_date("%Y-%m-%d") }}`
/// Usage: `{{ date | format_date("%B %d, %Y") }}`
fn format_date(value: Value, format: Option<&str>) -> Result<String, Error> {
    let date_str = value
        .as_str()
        .ok_or_else(|| Error::new(ErrorKind::InvalidOperation, "format_date requires a string"))?;

    let format = format.unwrap_or("%Y-%m-%d");

    // Simple date parsing - supports ISO format YYYY-MM-DD
    let parts: Vec<&str> = date_str.split('-').collect();
    if parts.len() != 3 {
        return Ok(date_str.to_string());
    }

    let year: i32 = parts[0].parse().unwrap_or(0);
    let month: u32 = parts[1].parse().unwrap_or(1);
    let day: u32 = parts[2]
        .split('T')
        .next()
        .unwrap_or("1")
        .parse()
        .unwrap_or(1);

    let month_names = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let month_abbr = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    let month_idx = (month.saturating_sub(1) as usize).min(11);

    let result = format
        .replace("%Y", &year.to_string())
        .replace("%m", &format!("{:02}", month))
        .replace("%d", &format!("{:02}", day))
        .replace("%B", month_names[month_idx])
        .replace("%b", month_abbr[month_idx])
        .replace("%-d", &day.to_string())
        .replace("%-m", &month.to_string());

    Ok(result)
}

/// Formats a number with thousands separators and decimal places.
///
/// Usage: `{{ amount | format_number(2) }}`
fn format_number(value: Value, decimals: Option<u32>) -> Result<String, Error> {
    let num = if value.is_undefined() || value.is_none() {
        return Ok(String::new());
    } else if let Some(n) = value.as_i64() {
        n as f64
    } else if let Ok(n) = f64::try_from(value.clone()) {
        n
    } else {
        return Err(Error::new(
            ErrorKind::InvalidOperation,
            "format_number requires a number",
        ));
    };

    let decimals = decimals.unwrap_or(0) as usize;

    // Format with fixed decimals
    let formatted = if decimals > 0 {
        format!("{:.1$}", num, decimals)
    } else {
        format!("{}", num as i64)
    };

    // Add thousands separators
    let parts: Vec<&str> = formatted.split('.').collect();
    let int_part = parts[0];
    let dec_part = parts.get(1);

    let int_with_sep: String = int_part
        .chars()
        .rev()
        .enumerate()
        .fold(String::new(), |mut acc, (i, c)| {
            if i > 0 && i % 3 == 0 && c != '-' {
                acc.push(',');
            }
            acc.push(c);
            acc
        })
        .chars()
        .rev()
        .collect();

    match dec_part {
        Some(d) => Ok(format!("{}.{}", int_with_sep, d)),
        None => Ok(int_with_sep),
    }
}

/// Formats a number as currency.
///
/// Usage: `{{ price | format_currency("$", 2) }}`
fn format_currency(
    value: Value,
    symbol: Option<&str>,
    decimals: Option<u32>,
) -> Result<String, Error> {
    let formatted = format_number(value, decimals.or(Some(2)))?;
    let symbol = symbol.unwrap_or("$");
    Ok(format!("{}{}", symbol, formatted))
}

/// Pluralizes a word based on count.
///
/// Usage: `{{ count }} item{{ count | pluralize }}`
/// Usage: `{{ count }} {{ count | pluralize("person", "people") }}`
fn pluralize(value: Value, singular: Option<&str>, plural: Option<&str>) -> Result<String, Error> {
    let count = value.as_i64().unwrap_or(0);

    let (sing, plur) = match (singular, plural) {
        (Some(s), Some(p)) => (s, p),
        (Some(s), None) => (s, "s"),
        (None, Some(p)) => ("", p),
        (None, None) => ("", "s"),
    };

    if count == 1 {
        Ok(sing.to_string())
    } else {
        Ok(plur.to_string())
    }
}

/// Converts text to title case.
///
/// Usage: `{{ name | titlecase }}`
fn titlecase(value: Value) -> Result<String, Error> {
    let s = value.as_str().unwrap_or_default();
    Ok(s.split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => {
                    first.to_uppercase().collect::<String>()
                        + chars.as_str().to_lowercase().as_str()
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" "))
}

/// Converts newlines to XML line breaks (for Word).
///
/// Usage: `{{ notes | nl2br }}`
fn nl2br(value: Value) -> Result<String, Error> {
    let s = value.as_str().unwrap_or_default();
    // In Word XML, line breaks are represented by <w:br/>
    Ok(s.replace('\n', "</w:t><w:br/><w:t>"))
}

/// Returns the value if not None/undefined, otherwise returns the default.
///
/// Usage: `{{ value | default_if_none("N/A") }}`
fn default_if_none(value: Value, default: Option<Value>) -> Result<Value, Error> {
    if value.is_undefined() || value.is_none() {
        Ok(default.unwrap_or_else(|| Value::from("")))
    } else {
        Ok(value)
    }
}

/// Returns different strings based on boolean value.
///
/// Usage: `{{ active | yesno("Active", "Inactive") }}`
fn yesno(value: Value, yes: Option<&str>, no: Option<&str>) -> Result<String, Error> {
    let is_true = value.is_true();
    let yes = yes.unwrap_or("Yes");
    let no = no.unwrap_or("No");

    if is_true {
        Ok(yes.to_string())
    } else {
        Ok(no.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_date() {
        assert_eq!(
            format_date(Value::from("2024-01-15"), Some("%B %d, %Y")).unwrap(),
            "January 15, 2024"
        );
        assert_eq!(
            format_date(Value::from("2024-12-25"), Some("%Y-%m-%d")).unwrap(),
            "2024-12-25"
        );
    }

    #[test]
    fn test_format_number() {
        assert_eq!(
            format_number(Value::from(1234567), Some(0)).unwrap(),
            "1,234,567"
        );
        assert_eq!(
            format_number(Value::from(1234.56), Some(2)).unwrap(),
            "1,234.56"
        );
    }

    #[test]
    fn test_format_currency() {
        assert_eq!(
            format_currency(Value::from(99.99), Some("$"), Some(2)).unwrap(),
            "$99.99"
        );
        assert_eq!(
            format_currency(Value::from(1234.5), Some("€"), Some(2)).unwrap(),
            "€1,234.50"
        );
    }

    #[test]
    fn test_pluralize() {
        assert_eq!(pluralize(Value::from(1), None, None).unwrap(), "");
        assert_eq!(pluralize(Value::from(2), None, None).unwrap(), "s");
        assert_eq!(
            pluralize(Value::from(1), Some("person"), Some("people")).unwrap(),
            "person"
        );
        assert_eq!(
            pluralize(Value::from(5), Some("person"), Some("people")).unwrap(),
            "people"
        );
    }

    #[test]
    fn test_titlecase() {
        assert_eq!(
            titlecase(Value::from("hello world")).unwrap(),
            "Hello World"
        );
        assert_eq!(
            titlecase(Value::from("HELLO WORLD")).unwrap(),
            "Hello World"
        );
    }

    #[test]
    fn test_yesno() {
        assert_eq!(yesno(Value::from(true), None, None).unwrap(), "Yes");
        assert_eq!(yesno(Value::from(false), None, None).unwrap(), "No");
        assert_eq!(
            yesno(Value::from(true), Some("Active"), Some("Inactive")).unwrap(),
            "Active"
        );
    }
}
