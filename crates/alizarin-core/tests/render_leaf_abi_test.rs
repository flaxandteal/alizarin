//! An extension's render leaves across the C ABI (ABI 13): a node's values
//! go by pointer as one batch, with its config and the language, the leaves
//! come back as one JSON array, and the render tree uses them in place of the
//! display text. Its own test binary, as registering a handler replaces the
//! process's extension registry.

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

use alizarin_core::type_serialization::render::RenderLeaves;
use alizarin_core::type_serialization::{serialize_value, SerializationContext};
use alizarin_core::SerializationOptions;
use alizarin_extension_api::{
    alizarin_free_coerce_result, CoerceResult, RenderLeavesResult, TypeHandlerInfo,
};
use serde_json::{json, Value};

static CALLS: AtomicUsize = AtomicUsize::new(0);

unsafe extern "C" fn coerce(value_ptr: *const c_void, _config_ptr: *const c_void) -> CoerceResult {
    let value = &*(value_ptr as *const Value);
    CoerceResult::success_same(serde_json::to_vec(value).unwrap())
}

/// Each value `{id}` as a concept leaf naming its config's `list` and the
/// language; `null` for any other value.
unsafe extern "C" fn render_leaves(
    values_ptr: *const *const c_void,
    values_len: usize,
    config_ptr: *const c_void,
    lang_ptr: *const u8,
    lang_len: usize,
) -> RenderLeavesResult {
    CALLS.fetch_add(1, Ordering::Relaxed);
    let values = std::slice::from_raw_parts(values_ptr, values_len);
    let config = (!config_ptr.is_null()).then(|| &*(config_ptr as *const Value));
    let lang = std::str::from_utf8(std::slice::from_raw_parts(lang_ptr, lang_len)).unwrap();
    let leaves: Vec<Option<Value>> = values
        .iter()
        .map(|ptr| {
            let value = &*(*ptr as *const Value);
            let source = config.map(|c| c["list"].clone()).unwrap_or(Value::Null);
            value["id"].as_str().map(|id| leaf(id, source, lang))
        })
        .collect();
    RenderLeavesResult::success(serde_json::to_vec(&leaves).unwrap())
}

unsafe extern "C" fn free_render_leaves(result: RenderLeavesResult) {
    for (ptr, len) in [
        (result.json_ptr, result.json_len),
        (result.error_ptr, result.error_len),
    ] {
        if !ptr.is_null() {
            drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)));
        }
    }
}

fn leaf(id: &str, source: Value, lang: &str) -> Value {
    json!({"@kind": "concept_value", "id": id, "concept_id": id,
           "concept_source": source, "text": format!("{id} ({lang})")})
}

#[test]
fn an_extension_gives_its_render_leaves_across_the_c_abi() {
    let mut info = TypeHandlerInfo::new("abi-leaf", coerce, alizarin_free_coerce_result);
    info.render_leaves_fn = Some(render_leaves);
    info.free_render_leaves_fn = Some(free_render_leaves);
    unsafe { alizarin_core::register_handler_from_ptr(&info) }.unwrap();

    let registry = alizarin_core::get_global_extension_registry().unwrap();
    let handler = registry.get("abi-leaf").unwrap();
    assert!(handler.can_render_leaves());
    let config = json!({"list": "l1"});
    assert_eq!(
        handler
            .render_leaves(&[&json!({"id": "i1"}), &json!("x")], "ga", Some(&config))
            .unwrap(),
        vec![Some(leaf("i1", json!("l1"), "ga")), None]
    );

    // A render's batch: one call for the node, each distinct value once.
    CALLS.store(0, Ordering::Relaxed);
    let (a, b) = (json!({"id": "a"}), json!({"id": "b"}));
    let values = [
        ("n1", "abi-leaf", &a),
        ("n1", "abi-leaf", &b),
        ("n1", "abi-leaf", &a),
    ];
    let leaves = RenderLeaves::collect(values, "en", &registry, |_| Some(&config));
    assert_eq!(CALLS.load(Ordering::Relaxed), 1);
    assert_eq!(
        leaves.get("n1", &b),
        Some(Some(&leaf("b", json!("l1"), "en")))
    );

    // A value met alone, in the render tree.
    let ctx = SerializationContext {
        extension_registry: Some(&registry),
        ..SerializationContext::empty()
    };
    let alone = serialize_value(
        "abi-leaf",
        &json!({"id": "i2"}),
        &SerializationOptions::render("en"),
        Some(&ctx),
    )
    .unwrap();
    assert_eq!(alone, leaf("i2", Value::Null, "en"));
}
