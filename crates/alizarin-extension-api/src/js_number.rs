//! Numbers as JavaScript reads them (B-16).
//!
//! A JS number is an f64, so an integer past 2^53 has no exact JS form. Core
//! keeps such integers exactly (Python returns them exactly), but each JS
//! route answered differently: WASM's serialiser refused them (a whole tile's
//! `toJSON` became `null`), NAPI's `serde_json::Value` returns gave a
//! `BigInt` (on which `JSON.stringify` throws), and NAPI's `JSON.parse`
//! routes a rounded number. Every JS route now gives what `JSON.parse` gives
//! for the same JSON text: the nearest f64.

use serde_json::{Number, Value};

/// The largest integer a JS number holds exactly: 2^53 - 1.
const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

/// Replace each integer outside JS's safe range in `value` with the nearest
/// f64, as `JSON.parse` reads it. Everything else is left as it is.
pub fn round_to_js_numbers(value: &mut Value) {
    match value {
        Value::Number(n) => {
            if let Some(rounded) = js_number(n) {
                *n = rounded;
            }
        }
        Value::Array(items) => items.iter_mut().for_each(round_to_js_numbers),
        Value::Object(entries) => entries.values_mut().for_each(round_to_js_numbers),
        _ => {}
    }
}

/// The f64 a JS number would hold for `n`, if `n` is an integer it can't
/// hold exactly. Rust's `as f64` rounds to nearest, ties to even, as
/// `JSON.parse` does.
fn js_number(n: &Number) -> Option<Number> {
    let rounded = if let Some(u) = n.as_u64() {
        (u > MAX_SAFE_INTEGER).then_some(u as f64)
    } else if let Some(i) = n.as_i64() {
        (i.unsigned_abs() > MAX_SAFE_INTEGER).then_some(i as f64)
    } else {
        None
    }?;
    Number::from_f64(rounded)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rounds_only_integers_past_two_to_the_53() {
        let mut value = json!({
            "safe": 9007199254740991u64,
            "big": 9007199254740993u64,
            "negative": -9007199254740993i64,
            "max": u64::MAX,
            "float": 1.5,
            "nested": [{"id": 1152921504606846976u64}],
        });
        round_to_js_numbers(&mut value);
        assert_eq!(value["safe"], json!(9007199254740991u64));
        assert!(value["safe"].is_u64());
        // JSON.parse("9007199254740993") === 9007199254740992 (ties to even).
        assert_eq!(value["big"].as_f64(), Some(9007199254740992.0));
        assert!(value["big"].is_f64());
        assert_eq!(value["negative"].as_f64(), Some(-9007199254740992.0));
        assert_eq!(value["max"].as_f64(), Some(18446744073709551616.0));
        assert_eq!(value["float"], json!(1.5));
        assert_eq!(
            value["nested"][0]["id"].as_f64(),
            Some(1152921504606846976.0)
        );
    }
}
