//! A JSON argument from JavaScript, converted through V8's own JSON.stringify.
//!
//! napi-rs converts a `serde_json::Value` argument by walking the object
//! property by property, with no cycle check: a cyclic object (a view model
//! pointing back at its pseudo, say) recursed until the native stack
//! overflowed and V8 aborted the whole process. JSON.stringify throws a
//! TypeError on a cycle instead, as on WASM (a RangeError) and Python (a
//! ValueError), and is one native call rather than one per property.

use napi::bindgen_prelude::{FromNapiValue, ToNapiValue, TypeName, ValidateNapiValue};
use napi::{sys, Env, JsFunction, JsObject, JsUnknown, NapiRaw, NapiValue, ValueType};

/// A JSON value passed from JavaScript: what JSON.stringify gives it (an
/// `undefined` is null). Take this, not `serde_json::Value`, for any argument
/// built by callers.
pub struct JsonArg(pub serde_json::Value);

impl TypeName for JsonArg {
    fn type_name() -> &'static str {
        "any"
    }

    fn value_type() -> ValueType {
        ValueType::Unknown
    }
}

impl ValidateNapiValue for JsonArg {}

/// What JSON.stringify gives `napi_val`: None for `undefined` (and anything
/// else it won't stringify).
unsafe fn stringify(env: sys::napi_env, napi_val: sys::napi_value) -> napi::Result<Option<String>> {
    let env = Env::from_raw(env);
    let json: JsObject = env.get_global()?.get_named_property("JSON")?;
    let stringify: JsFunction = json.get_named_property("stringify")?;
    let value = JsUnknown::from_raw_unchecked(env.raw(), napi_val);
    // Throws (TypeError: circular structure) back to the caller on a cycle.
    let text = stringify.call(Some(&json), &[value])?;
    if text.get_type()? != ValueType::String {
        return Ok(None);
    }
    Ok(Some(text.coerce_to_string()?.into_utf8()?.into_owned()?))
}

/// The number serde reads from JSON.stringify's text for `n`: no finite
/// value is null; an integral one under 1e21 (printed as digits) is an
/// integer if it fits, so `-0` is `0`; anything else is the same f64.
fn json_number(n: f64) -> serde_json::Value {
    if !n.is_finite() {
        return serde_json::Value::Null;
    }
    if n.trunc() == n && n.abs() < 1e21 {
        if (0.0..18_446_744_073_709_551_616.0).contains(&n) {
            return serde_json::Value::from(n as u64);
        }
        if (-9_223_372_036_854_775_808.0..0.0).contains(&n) {
            return serde_json::Value::from(n as i64);
        }
    }
    serde_json::Number::from_f64(n)
        .map(serde_json::Value::Number)
        .unwrap_or(serde_json::Value::Null)
}

impl FromNapiValue for JsonArg {
    unsafe fn from_napi_value(env: sys::napi_env, napi_val: sys::napi_value) -> napi::Result<Self> {
        // A primitive converts directly, as JSON.stringify then serde would
        // read it, without the call (most of a small argument's cost).
        let value = JsUnknown::from_raw_unchecked(env, napi_val);
        match value.get_type()? {
            ValueType::Null | ValueType::Undefined => return Ok(JsonArg(serde_json::Value::Null)),
            ValueType::Boolean => return Ok(JsonArg(bool::from_napi_value(env, napi_val)?.into())),
            ValueType::String => {
                return Ok(JsonArg(String::from_napi_value(env, napi_val)?.into()))
            }
            ValueType::Number => {
                return Ok(JsonArg(json_number(f64::from_napi_value(env, napi_val)?)))
            }
            _ => {}
        }
        let Some(text) = stringify(env, napi_val)? else {
            return Ok(JsonArg(serde_json::Value::Null));
        };
        serde_json::from_str(&text)
            .map(JsonArg)
            .map_err(|e| napi::Error::from_reason(format!("Invalid JSON value: {e}")))
    }
}

/// A JSON argument kept as JSON.stringify's text (`null` for `undefined`), for
/// a reader that needs its object keys in order: [`JsonArg`]'s
/// `serde_json::Value` sorts them.
pub struct JsonText(pub String);

impl TypeName for JsonText {
    fn type_name() -> &'static str {
        "any"
    }

    fn value_type() -> ValueType {
        ValueType::Unknown
    }
}

impl ValidateNapiValue for JsonText {}

impl FromNapiValue for JsonText {
    unsafe fn from_napi_value(env: sys::napi_env, napi_val: sys::napi_value) -> napi::Result<Self> {
        Ok(JsonText(
            stringify(env, napi_val)?.unwrap_or_else(|| "null".to_string()),
        ))
    }
}

/// A JSON value returned to JavaScript through V8's own JSON.parse, the mirror
/// of [`JsonArg`]: one native call, where napi-rs's `serde_json::Value` return
/// makes one per property (about ten times slower on a large business data
/// file, with a far higher peak). Keys keep `serde_json::Value`'s sorted order,
/// so the result stringifies as a `serde_json::Value` return does.
pub struct JsonOut(pub serde_json::Value);

impl TypeName for JsonOut {
    fn type_name() -> &'static str {
        "any"
    }

    fn value_type() -> ValueType {
        ValueType::Unknown
    }
}

impl ToNapiValue for JsonOut {
    unsafe fn to_napi_value(env: sys::napi_env, val: Self) -> napi::Result<sys::napi_value> {
        let env = Env::from_raw(env);
        let text = serde_json::to_string(&val.0)
            .map_err(|e| napi::Error::from_reason(format!("Serialization failed: {e}")))?;
        drop(val);
        let json: JsObject = env.get_global()?.get_named_property("JSON")?;
        let parse: JsFunction = json.get_named_property("parse")?;
        let parsed = parse.call(Some(&json), &[env.create_string_from_std(text)?])?;
        Ok(parsed.raw())
    }
}

/// The JSON value a binding returns: `crate::js::Value`.
pub mod js {
    use napi::bindgen_prelude::{ToNapiValue, TypeName};
    use napi::{sys, ValueType};

    /// A JSON value returned to JavaScript property by property, as napi-rs
    /// converts a `serde_json::Value`, but with each integer past 2^53 the
    /// nearest f64, as [`super::JsonOut`] and WASM give it (B-16). A bare
    /// `serde_json::Value` return gives those a `BigInt`, on which
    /// `JSON.stringify` throws. Named `Value` because napi-rs types a return
    /// by its last path segment, and `Value` is its `any`.
    pub struct Value(pub serde_json::Value);

    impl TypeName for Value {
        fn type_name() -> &'static str {
            "any"
        }

        fn value_type() -> ValueType {
            ValueType::Unknown
        }
    }

    impl ToNapiValue for Value {
        unsafe fn to_napi_value(env: sys::napi_env, val: Self) -> napi::Result<sys::napi_value> {
            let mut value = val.0;
            alizarin_extension_api::js_number::round_to_js_numbers(&mut value);
            serde_json::Value::to_napi_value(env, value)
        }
    }
}

/// A Rust value as a JS value, through `serde_json::Value`: keys in its sorted
/// order, as every `serde_json::Value` return and WASM's `js_json::to_value`
/// give. `env.to_js_value` on a struct writes field order instead, so the same
/// value stringified differently by route. `tests/dual-backend/outputParity.test.ts`
/// holds every route to it.
pub(crate) fn to_js<T: serde::Serialize + ?Sized>(env: &Env, value: &T) -> napi::Result<JsUnknown> {
    let mut json =
        serde_json::to_value(value).map_err(|e| napi::Error::from_reason(e.to_string()))?;
    alizarin_extension_api::js_number::round_to_js_numbers(&mut json);
    env.to_js_value(&json)
}
