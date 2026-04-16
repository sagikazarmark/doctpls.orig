//! Template filters (formatters).

mod string;
mod number;
mod date;
mod array;

pub use string::*;
pub use number::*;
pub use date::*;
pub use array::*;

use crate::error::{Result, TemplateError};
use crate::value::Value;

/// Filter registry and execution
pub struct FilterRegistry;

impl FilterRegistry {
    /// Apply a filter to a value with arguments
    pub fn apply(name: &str, value: Value, args: Vec<Value>) -> Result<Value> {
        match name {
            // String filters
            "lower" => string::lower(value),
            "upper" => string::upper(value),
            "capitalize" => string::capitalize(value),
            "title" => string::title(value),
            "trim" => string::trim(value),
            "trim_start" => string::trim_start(value),
            "trim_end" => string::trim_end(value),
            "truncate" => string::truncate(value, args),
            "replace" => string::replace(value, args),
            "split" => string::split(value, args),
            "default" => string::default(value, args),
            "length" => string::length(value),
            "reverse" => string::reverse_filter(value),
            "escape" | "e" => string::escape(value),
            "escape_xml" => string::escape_xml(value),
            "raw" => Ok(value), // raw just passes through
            "nl2br" => string::nl2br(value),
            "pad_start" => string::pad_start(value, args),
            "pad_end" => string::pad_end(value, args),

            // Number filters
            "abs" => number::abs(value),
            "round" => number::round(value, args),
            "floor" => number::floor(value),
            "ceil" => number::ceil(value),
            "format_number" => number::format_number(value, args),

            // Date filters
            "date" => date::date_format(value, args),
            "date_add" => date::date_add(value, args),
            "date_sub" => date::date_sub(value, args),

            // Array filters
            "first" => array::first(value),
            "last" => array::last(value),
            "join" => array::join(value, args),
            "sort" => array::sort(value, args),
            "unique" => array::unique(value),
            "sum" => array::sum(value),
            "avg" => array::avg(value),
            "min" => array::min_filter(value),
            "max" => array::max_filter(value),
            "map" => array::map_filter(value, args),
            "filter" => array::filter_filter(value, args),
            "reject" => array::reject_filter(value, args),
            "slice" => array::slice(value, args),

            _ => Err(TemplateError::UnknownFilter { name: name.to_string() }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unknown_filter() {
        let result = FilterRegistry::apply("nonexistent", Value::Null, vec![]);
        assert!(matches!(result, Err(TemplateError::UnknownFilter { .. })));
    }
}
