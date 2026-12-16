//! A resource held in Rust, as WASM's `StaticResource` (B-7).
//!
//! Returning resources as plain objects built every one in JS, field by
//! field, and each went back through JSON.stringify when it returned to core
//! (the registry, an instance wrapper): about nine times `JSON.parse` for a
//! business data file. A handle keeps core's resource where core reads it;
//! JS reads a field when it asks for one.

use alizarin_core::StaticResource;
use napi::bindgen_prelude::{ClassInstance, Either};
use napi::Result;
use napi_derive::napi;

use crate::instance_wrapper_napi::TileHandle;
use crate::{JsonArg, JsonOut};

/// A resource as either a handle or a plain object (read through
/// JSON.stringify), for a call that takes either.
pub(crate) type ResourceArg = Either<ClassInstance<ResourceHandle>, JsonArg>;

/// The core resource a [`ResourceArg`] holds: a handle's copy, or the object
/// read as WASM's constructor reads it.
pub(crate) fn resource_from_arg(arg: ResourceArg) -> Result<StaticResource> {
    match arg {
        Either::A(handle) => Ok(handle.inner.clone()),
        Either::B(object) => parse_resource(object.0),
    }
}

fn parse_resource(value: serde_json::Value) -> Result<StaticResource> {
    let mut resource: StaticResource = serde_json::from_value(value)
        .map_err(|e| napi::Error::from_reason(format!("Invalid resource: {e}")))?;
    resource.infer_tiles_loaded();
    Ok(resource)
}

fn to_out<T: serde::Serialize>(value: &T) -> JsonOut {
    JsonOut(serde_json::to_value(value).unwrap_or(serde_json::Value::Null))
}

#[napi]
pub struct ResourceHandle {
    pub(crate) inner: StaticResource,
}

impl ResourceHandle {
    pub(crate) fn from_core(inner: StaticResource) -> Self {
        ResourceHandle { inner }
    }
}

#[napi]
impl ResourceHandle {
    /// A resource from a plain object, `tiles_loaded` inferred, as WASM's
    /// constructor.
    #[napi(constructor)]
    pub fn new(#[napi(ts_arg_type = "any")] data: JsonArg) -> Result<Self> {
        parse_resource(data.0).map(Self::from_core)
    }

    /// A resource from its JSON text, as WASM's `fromJsonString`.
    #[napi(factory, js_name = "fromJsonString")]
    pub fn from_json_string(json_str: String) -> Result<Self> {
        let mut resource: StaticResource = serde_json::from_str(&json_str)
            .map_err(|e| napi::Error::from_reason(format!("Failed to parse resource JSON: {e}")))?;
        resource.infer_tiles_loaded();
        Ok(Self::from_core(resource))
    }

    #[napi]
    pub fn copy(&self) -> Self {
        Self::from_core(self.inner.clone())
    }

    /// The resource's header, as a plain object.
    #[napi(getter)]
    pub fn resourceinstance(&self) -> JsonOut {
        to_out(&self.inner.resourceinstance)
    }

    /// Replace the header with core's JSON for one; anything else throws, as
    /// on WASM.
    #[napi(setter)]
    pub fn set_resourceinstance(
        &mut self,
        #[napi(ts_arg_type = "any")] value: JsonArg,
    ) -> Result<()> {
        self.inner.resourceinstance = serde_json::from_value(value.0)
            .map_err(|e| napi::Error::from_reason(format!("Invalid resourceinstance: {e}")))?;
        Ok(())
    }

    /// Copies of the tiles (null if none are held), as WASM's getter gives:
    /// change them through the instance wrapper, or set `tiles` whole.
    #[napi(getter, ts_return_type = "TileHandle[] | null")]
    pub fn tiles(&self) -> Option<Vec<TileHandle>> {
        self.inner
            .tiles
            .as_ref()
            .map(|tiles| tiles.iter().map(TileHandle::from_static_tile).collect())
    }

    /// Replace the tiles; null (or anything not tiles) unloads them, as on WASM.
    #[napi(setter)]
    pub fn set_tiles(&mut self, #[napi(ts_arg_type = "any")] value: JsonArg) {
        let tiles = match value.0 {
            serde_json::Value::Null => None,
            value => serde_json::from_value(value).ok(),
        };
        self.inner.tiles_loaded = Some(tiles.is_some());
        self.inner.tiles = tiles;
    }

    #[napi(getter)]
    pub fn metadata(&self) -> JsonOut {
        to_out(&self.inner.metadata)
    }

    /// Anything not a string map is ignored, as by WASM's setter.
    #[napi(setter)]
    pub fn set_metadata(&mut self, #[napi(ts_arg_type = "any")] value: JsonArg) {
        if let Ok(metadata) = serde_json::from_value(value.0) {
            self.inner.metadata = metadata;
        }
    }

    #[napi(getter, js_name = "__cache")]
    pub fn get_cache(&self) -> JsonOut {
        JsonOut(self.inner.cache.clone().unwrap_or(serde_json::Value::Null))
    }

    #[napi(setter, js_name = "__cache")]
    pub fn set_cache(&mut self, #[napi(ts_arg_type = "any")] value: JsonArg) {
        self.inner.cache = Some(value.0).filter(|v| !v.is_null());
    }

    #[napi(getter, js_name = "__scopes")]
    pub fn get_scopes(&self) -> JsonOut {
        JsonOut(self.inner.scopes.clone().unwrap_or(serde_json::Value::Null))
    }

    #[napi(setter, js_name = "__scopes")]
    pub fn set_scopes(&mut self, #[napi(ts_arg_type = "any")] value: JsonArg) {
        self.inner.scopes = Some(value.0).filter(|v| !v.is_null());
    }

    #[napi(getter, js_name = "tilesLoaded")]
    pub fn tiles_loaded(&self) -> bool {
        self.inner.tiles_loaded.unwrap_or(false)
    }

    /// Core's serialisation, as WASM's resource gives.
    #[napi(js_name = "toJSON")]
    pub fn to_json(&self) -> JsonOut {
        to_out(&self.inner)
    }
}
