//! Filter implementations for the template engine

mod array;
mod date;
mod number;
mod string;

use crate::error::TemplateError;
use crate::value::Value;

pub use array::*;
pub use date::*;
pub use number::*;
pub use string::*;

/// Apply a filter to a value
pub fn apply_filter(name: &str, value: Value, args: &[Value]) -> Result<Value, TemplateError> {
    match name {
        // String filters
        "lower" => filter_lower(value),
        "upper" => filter_upper(value),
        "capitalize" => filter_capitalize(value),
        "title" => filter_title(value),
        "trim" => filter_trim(value),
        "trim_start" => filter_trim_start(value),
        "trim_end" => filter_trim_end(value),
        "truncate" => filter_truncate(value, args),
        "replace" => filter_replace(value, args),
        "split" => filter_split(value, args),
        "default" => filter_default(value, args),
        "length" => filter_length(value),
        "escape" | "e" => filter_escape(value),
        "escape_xml" => filter_escape_xml(value),
        "raw" => Ok(value), // raw filter is a no-op, handled by renderer

        // Number filters
        "abs" => filter_abs(value),
        "round" => filter_round(value, args),
        "floor" => filter_floor(value),
        "ceil" => filter_ceil(value),
        "format_number" => filter_format_number(value, args),

        // Date filters
        "date" => filter_date(value, args),
        "date_add" => filter_date_add(value, args),
        "date_sub" => filter_date_sub(value, args),

        // Array filters
        "first" => filter_first(value),
        "last" => filter_last(value),
        "join" => filter_join(value, args),
        "reverse" => filter_reverse(value),
        "sort" => filter_sort(value, args),
        "unique" => filter_unique(value),
        "sum" => filter_sum(value),
        "avg" => filter_avg(value),
        "min" => filter_min(value),
        "max" => filter_max(value),
        "map" => filter_map(value, args),
        "filter" => filter_filter(value, args),
        "reject" => filter_reject(value, args),
        "slice" => filter_slice(value, args),

        _ => Err(TemplateError::FilterError {
            filter: name.to_string(),
            message: format!("Unknown filter: {}", name),
        }),
    }
}
