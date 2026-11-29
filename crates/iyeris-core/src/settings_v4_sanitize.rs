//! Value sanitizers shared by the typed v4 settings and home settings.
//!
//! These mirror `src/shared.ts` and the numeric helpers in `src/settings.ts`
//! so imported v3 values behave the same way.

use serde_json::{Map, Value};

pub(crate) const MAX_STRING_ITEM: usize = 4096;
pub(crate) const MAX_STRING_TOTAL: usize = 2 * 1024 * 1024;

pub(crate) fn is_reserved_key(key: &str) -> bool {
    matches!(key, "__proto__" | "constructor" | "prototype")
}

/// JavaScript string length uses UTF-16 code units; v3 limits count those.
pub(crate) fn utf16_len(value: &str) -> usize {
    value.encode_utf16().count()
}

/// Mirrors `String.prototype.slice(0, max)`, but never splits a code point.
pub(crate) fn truncate_utf16(value: &str, max_units: usize) -> String {
    let mut units = 0;
    value
        .chars()
        .take_while(|character| {
            units += character.len_utf16();
            units <= max_units
        })
        .collect()
}

/// v3 `sanitizeNumber`: finite JSON numbers or numeric strings only.
pub(crate) fn sanitize_number(value: &Value) -> Option<f64> {
    let numeric = match value {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) if !text.trim().is_empty() => text.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    numeric.is_finite().then_some(numeric)
}

/// v3 `sanitizeInt`: truncate toward zero, then enforce bounds.
pub(crate) fn sanitize_int(
    value: Option<&Value>,
    min: Option<i64>,
    max: Option<i64>,
) -> Option<i64> {
    let numeric = sanitize_number(value?)?.trunc();
    if min.is_some_and(|min| numeric < min as f64) {
        return None;
    }
    if max.is_some_and(|max| numeric > max as f64) {
        return None;
    }
    Some(numeric as i64)
}

/// v3 `sanitizeStringArray`: drop non-strings and oversized items, stop at the
/// total-length budget.
pub(crate) fn sanitize_string_array(
    value: &Value,
    max_item_length: usize,
    max_total_length: usize,
) -> Vec<String> {
    let Value::Array(items) = value else {
        return Vec::new();
    };
    let mut result = Vec::new();
    let mut total = 0usize;
    for item in items {
        let Some(text) = item.as_str() else {
            continue;
        };
        let length = utf16_len(text);
        if length > max_item_length {
            continue;
        }
        if total.saturating_add(length) > max_total_length {
            break;
        }
        result.push(text.to_string());
        total += length;
    }
    result
}

pub(crate) fn apply_bool(map: &Map<String, Value>, key: &str, target: &mut bool) {
    if let Some(value) = map.get(key).and_then(Value::as_bool) {
        *target = value;
    }
}

pub(crate) fn apply_string_array(
    map: &Map<String, Value>,
    key: &str,
    max_items: usize,
    target: &mut Vec<String>,
) {
    if let Some(value) = map.get(key) {
        if value.is_array() {
            let mut values = sanitize_string_array(value, MAX_STRING_ITEM, MAX_STRING_TOTAL);
            values.truncate(max_items);
            *target = values;
        }
    }
}

/// v3 keeps `_revision` only when it is a non-negative safe integer.
pub(crate) fn sanitize_revision(value: Option<&Value>) -> Option<u64> {
    const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;
    let numeric = value?.as_f64()?;
    if !numeric.is_finite()
        || numeric.fract() != 0.0
        || !(0.0..=MAX_SAFE_INTEGER).contains(&numeric)
    {
        return None;
    }
    Some(numeric as u64)
}

/// v3 keeps `_timestamp` only when it is a finite JSON number.
pub(crate) fn sanitize_timestamp(value: Option<&Value>) -> Option<f64> {
    value?.as_f64().filter(|numeric| numeric.is_finite())
}
