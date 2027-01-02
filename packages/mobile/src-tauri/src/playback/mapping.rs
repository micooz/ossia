use serde_json::Value;

/// Produce the same bank fingerprint in the build script and at runtime.
/// The website's JSON.stringify writes 3.0 as 3. Normalize only exact safe
/// integers and object ordering, preserving every field and sample order.
pub(super) fn canonicalize(bank: &mut Value) {
    bank.sort_all_objects();
    normalize_integers(bank);
}

fn normalize_integers(value: &mut Value) {
    match value {
        Value::Object(fields) => fields.values_mut().for_each(normalize_integers),
        Value::Array(items) => items.iter_mut().for_each(normalize_integers),
        Value::Number(number) if number.is_f64() => {
            if let Some(n) = number.as_f64()
                && n.fract() == 0.
                && n.abs() <= 9_007_199_254_740_991.
            {
                *value = Value::from(n as i64);
            }
        }
        _ => {}
    }
}
