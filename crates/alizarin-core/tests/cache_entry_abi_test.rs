//! An extension's value cache entries across the C ABI (ABI 11): the host
//! hands it lookups for related resources (each found is cached with core's),
//! takes its entries by store and key, and once they are loaded gives them
//! back through the extension API's `host` helpers. Its own test binary, as
//! registering a handler replaces the process's extension registry.

use std::ffi::c_void;

use alizarin_core::label_resolution::ConceptSources;
use alizarin_core::{CacheLookups, RelatedResourceEntry, ResourceLookup};
use alizarin_extension_api::{
    alizarin_free_coerce_result, alizarin_set_host, CacheEntriesResult, CoerceResult,
    HostCacheLookups, IndexSpecResult, TypeHandlerInfo,
};
use serde_json::{json, Value};

unsafe extern "C" fn coerce(
    value_ptr: *const u8,
    value_len: usize,
    _config_ptr: *const u8,
    _config_len: usize,
) -> CoerceResult {
    CoerceResult::success_same(std::slice::from_raw_parts(value_ptr, value_len).to_vec())
}

/// A styled map: `{styleId, near}`. Its style is kept by id, with the title
/// of the resource it is near, if held.
unsafe extern "C" fn cache_entries(
    value_ptr: *const c_void,
    _config_ptr: *const c_void,
    lookups: *const HostCacheLookups,
) -> CacheEntriesResult {
    let value = &*(value_ptr as *const Value);
    let near = value["near"]
        .as_str()
        .and_then(|id| (*lookups).resource(id))
        .map(|entry| entry["title"].clone());
    let style = value["styleId"].as_str().unwrap();
    let entries = json!({"abi.styles": {style: {"basemap": "osm", "near": near}}});
    IndexSpecResult::success(serde_json::to_vec(&entries).unwrap())
}

unsafe extern "C" fn free_cache_entries(result: CacheEntriesResult) {
    for (ptr, len) in [
        (result.json_ptr, result.json_len),
        (result.error_ptr, result.error_len),
    ] {
        if !ptr.is_null() {
            drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)));
        }
    }
}

struct Held;
impl ResourceLookup for Held {
    fn related_entry(&self, id: &str) -> Option<RelatedResourceEntry> {
        (id == "known").then(|| RelatedResourceEntry {
            datatype: "resource-instance".into(),
            id: id.into(),
            resource_type: "Place".into(),
            graph_id: "places".into(),
            title: Some("Known".into()),
            descriptors: None,
            meta: None,
        })
    }
}

#[test]
fn an_extension_caches_and_reads_back_its_entries_across_the_c_abi() {
    let mut info = TypeHandlerInfo::new("abi-styled-map", coerce, alizarin_free_coerce_result);
    info.cache_entries_fn = Some(cache_entries);
    info.free_cache_entries_fn = Some(free_cache_entries);
    info.set_host_fn = Some(alizarin_set_host);
    let name = unsafe { alizarin_core::register_handler_from_ptr(&info) }.unwrap();
    assert_eq!(name, "abi-styled-map");

    let registry = alizarin_core::get_global_extension_registry().unwrap();
    let concepts = ConceptSources::new(None, None);
    let lookups = CacheLookups::new(&Held, &concepts);
    let entries = registry
        .cache_entries(
            "abi-styled-map",
            &json!({"styleId": "s1", "near": "known"}),
            None,
            &lookups,
        )
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::to_value(&entries).unwrap(),
        json!({"abi.styles": {"s1": {"basemap": "osm", "near": "Known"}}})
    );

    // Not loaded yet: nothing to read back. Loaded, the extension finds it.
    assert_eq!(
        alizarin_extension_api::host::extension_cache_entry("abi.styles", "s1"),
        None
    );
    let cache = alizarin_core::ValueCache {
        extensions: entries,
        ..Default::default()
    };
    alizarin_core::value_cache::load_value_cache(&cache);
    assert_eq!(
        alizarin_extension_api::host::extension_cache_entry("abi.styles", "s1"),
        Some(json!({"basemap": "osm", "near": "Known"}))
    );
    alizarin_core::value_cache::clear_loaded_value_caches();
}
