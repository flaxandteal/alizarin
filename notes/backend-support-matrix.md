# Backend support matrix

Alizarin ships three bindings over one Rust core (`alizarin-core`). They are
**not** identical surfaces — each exposes the capabilities its deployment target
needs. This is a deliberate, supported contract as of 2.0, not partial work.

| Capability | WASM (browser) | Python (notebooks/ETL) | NAPI (Node ETL/builder) |
|---|:--:|:--:|:--:|
| Instance / viewmodel wrapper | ✓ | ✓ | ✓ |
| Static types: JS's wrappers (`Graph`, `Node`, `Tile`, `Resource`, ... over core's JSON or a handle), Python's dataclasses; `Graph.new` / `StaticGraph.new` | ✓ | ✓ | ✓ |
| Resource registry (`getFull`/`getSummary`) | ✓ | ✓ | ✓ |
| Registry calls behind `StaticStore` (`getAllFullForGraph`/`mergeFromResources`/`insert`) | ✓ | ✓ | ✓ |
| Graph / prebuild export | ✓ | ✓ | ✓ |
| Graph registry and builders (`registerGraph`, `getGraphJson`, `getGraphSchema`, `overrideDescriptorTemplate`, `buildGraphFromCsv`, `buildGraphFromInstructions`, `validateModelCsvs`) | ✓ | ✓ | ✓ |
| Per-language descriptors (`setDescriptorLanguages`/`getDescriptorLanguages`; a descriptor read is a `DescriptorString`, a String/`str` in the current language holding every language) | ✓ | ✓ | ✓ |
| SKOS / RDM parse | ✓ | ✓ | ✓ |
| RDM cache lookups, global RDM cache | ✓ | ✓ | ✓ |
| RDM collection editing / label search, on a cache and the global cache (`updateCollection(Nested)`, `lookupByLabel`, `searchAll`, `addCollection`/`getCollection`, compositions) | ✓ | ✓ | ✓ |
| Extension coerce / render / resolve | ✓ | ✓ | ✓ |
| Extension derive providers (geo's `utm`), derived values coerced by the host | ✓ | ✓ | ✓ |
| Core's renderers: a render tree (`toRenderJson`), `renderMarkdown` / `renderFlatMarkdown` / `renderValue` with URL templates (a leaf's own `url` first), `renderMarkdownTree` / `renderFlatMarkdownTree` over a serialised (and edited) tree, `markup` leaves; custom elements (`renderElements`, `renderElementsTree`, `format: "elements"`); `renderResource` over a resource's JSON and a registered graph; extensions' batched render leaves (ABI 13: clm, filelist) | ✓ | ✓ | ✓ |
| `resourceIdForKey`: a record's id from its key, as conversion and the CSV loader give it | ✓ | ✓ | ✓ |
| `resourceLinks`: a resource's links with their resolved properties (WASM's registry argument required; the TS wrapper supplies an empty one) | ✓ | ✓ | ✓ |
| SKOS concepts' `definitions` and every scope note (`SkosConcept`, the RDM cache's `scopeNotes` / `definitions`, read leniently from JSON); Python's `RustRdmConcept.scope_notes` / `definitions` getters (JS reads the JSON) | ✓ | ✓ | ✓ |
| `readSkosCollectionJson`: SKOS collection JSON as core reads it, with the fields dropped; an RDM cache's `loadCollectionJson` returning them; the TS clients' collection files read through it (Python has no client: its collections come into core's cache) | ✓ | ✓ | ✓ |
| `load_collections_reporting` / `load_collections_from_dir_reporting`: skipped files and dropped fields returned (Rust only, as the loaders: no binding loads a collection directory) | — | — | — |
| `releaseModel` / `registeredModelCount`: release a replaced core model, which the graph managers do on re-registration, and count them | ✓ | ✓ | ✓ |
| `free()` on `Graph` and `Resource` (and an instance wrapper's `release()`, which has it on every binding, now freeing the WASM wrapper too): release the backend's copy now (ecosystem: the JS collector doesn't count WASM memory; NAPI's handles are counted, so it's a no-op; Python's are refcounted, so it has none) | ✓ | — | no-op |
| Value cache (`__cache`: related resources, used concepts, extensions' entries by store and key; an instance wrapper's `valueCache`, `populateCaches`, a registry's `relatedEntry`, `cachedConceptValue`, `extensionCacheEntry`, `clearLoadedValueCaches`; a handler's `indexSpec` / `cacheEntries`) | ✓ | ✓ | ✓ |
| Extension graph mutations (`registerExtensionMutation`, `applyMutationsWithExtensions`; clm's `reference_change_collection`) | ✓ | ✓ | ✓ |
| Ontology-validated mutation and realignment (JS: `applyMutationsWithOntology`, `planRealignmentWithOntology`; Python: an `ontology_validator` keyword on `apply_mutations_with_extensions` and `plan_realignment`, as wasm-bindgen can't take an optional object) | ✓ | ✓ | ✓ |
| Realignment (`planRealignment`, `applyTileTransform`, `undecidedValues`) | ✓ | ✓ | ✓ |
| Node and graft identity (`addedNodeId`, `graftedId`, `nodeDefinition`, `nodeDefinitionFingerprint`) | ✓ | ✓ | ✓ |
| clm base URI (`setClmBaseUri`, from `@alizarin/clm` / `alizarin_clm`) | ✓ | ✓ | ✓ |
| Layer composition (`composeResourceLayers`) | ✓ | ✓ | ✓ |
| Layered graph registration (`registerLayeredGraph`, strict by default about node configs the layers set differently, merged by their datatype (ABI 14: linked-text unions `models`); `layeredGraphWarnings`, `getGraphMeta`, a model wrapper for a registered graph: `forRegisteredGraph` / Python's constructor, node configs' `loadRegisteredGraph`; ORM: `graphManager.registerLayeredGraph`, `ResourceModelWrapper.fromGraphId`) | ✓ | ✓ | ✓ |
| Resource lifecycle state / transitions | ✓ | ✓ | ✓ |
| CSV → business_data (`buildResourcesFromBusinessCsv`) | ✓ | ✓ | ✓ |
| `batch_trees_to_tiles` / `batch_tiles_to_trees` | ✓ | ✓ | ✓ |
| Batch conversion into a C-ABI row sink (`batch_trees_to_row_sink`, for alizarin-pg) | — | ✓ | — |
| `coerce*` value family (standalone) | — | — | — |
| Card-display serialization (standalone fn) | ✓ | ✓ | —¹ |

¹ NAPI renders displays through the **instance-wrapper** (`forJson` /
`forDisplayJson` on `NapiResourceInstanceWrapper`); it simply lacks the
*standalone* `serialize_card` entry point.

Full resources are classes held in Rust on both (`ResourceHandle`, the same
name on each, as are `GraphHandle`, `TileHandle` and `RegistryHandle`), with
the same members. Python's one handle is the registry, `RegistryHandle` too,
which the package exports as `alizarin.ResourceRegistry` (JS's wrapper's
name); its graphs, resources and tiles are dataclasses over core's JSON. A
registry's summaries are classes on WASM and plain JSON objects on NAPI; the
ORM hands out `ResourceSummary` wrappers over core's JSON on both. The free
functions `summaryToMetadata` and `staticResourceFromSummary` take core's
JSON for a summary on every binding (WASM's `toMetadata()` method aside; its
`fromSummary()` static is gone).

## Extensions

Each extension's package on each binding, and what importing it registers
with the host (the same on every binding). Generated: regenerate with
`python3 scripts/guards/extension_matrix.py`, which CI checks.

<!-- extension rows: generated by scripts/guards/extension_matrix.py -->

| Extension | WASM (browser) | Python (notebooks/ETL) | NAPI (Node ETL/builder) | Registers on import |
|---|:--:|:--:|:--:|---|
| clm | `@alizarin/clm` | `alizarin-clm` | `@alizarin/clm-napi` | datatype `reference` (a list); mutation `clm.reference_change_collection`; widgets for `reference`, `reference-list` |
| datetime | `@alizarin/datetime` | `alizarin-datetime` | `@alizarin/datetime-napi` | datatype `duration`; datatype `relative-time` |
| filelist | `@alizarin/filelist` | `alizarin-filelist` | `@alizarin/filelist-napi` | datatype `file-list` (a list) |
| geo | `@alizarin/geo` | `alizarin-geo` | `@alizarin/geo-napi` | datatype `geojson-feature-collection`; derive provider `utm` |
| linked-text | `@alizarin/linked-text` | `alizarin-linked-text` | `@alizarin/linked-text-napi` | datatype `linked-text`; derive provider `linked-text` |
| pg | — | `alizarin-pg` | — | nothing (no datatype) |

- **pg: no WASM or NAPI package.** PostgreSQL COPY output for ETL, written through the C-ABI row sink (`batch_trees_to_row_sink`), which only Python exposes.

<!-- end of extension rows -->

## Why the surfaces differ (by design)

- **WASM — browser.** Conversion, coercion, card display, viewmodels and CSV
  ingestion (from strings; no filesystem) are all present.
- **NAPI — Node ETL / builder.** Its consumer (e.g. starches-builder) ingests
  via **CSV → business_data** and edits through the instance-wrapper (the ORM's
  `$commit()` over core `ResourceEdit`), then exports. (Batch tree conversion
  is exposed, as on the other two.)
- **Standalone `coerce*`: on no binding.** Every binding coerces through core
  as values are assigned and edits committed, and as the CSV loaders read.
  WASM and Python had the per-value functions; nothing outside alizarin's own
  tests called them, so they were removed rather than added to NAPI, keeping
  the three aligned. Core's `type_coercion` keeps them, tested there.
- **Python — notebooks / interactive ETL.** The fullest surface, because
  notebook users need every primitive directly. It alone takes a row sink,
  since alizarin-pg, its only user, ships for Python only.
- **Caches on the display methods.** `toDisplayJson` takes no RDM cache on
  any binding: core's `display_tree` labels concepts through its global RDM
  cache, as the renderers do (the ORM's `forDisplayJson` fills it from RDM
  first). WASM still takes its node configs and registry required, NAPI its
  node configs. WASM's `serializeCardDisplay`, `serializeRootCardsDisplay` and
  `getValueToResourcesIndex` take their caches and registry as required
  arguments, as wasm-bindgen can't take an optional object (no `Option<&T>`;
  checked at 0.2.104). NAPI takes the caches required; Python reads the global
  RDM cache. The ORM passes the global caches on every backend, so only a
  caller of the raw WASM classes meets the difference (decided 13 Dec 2026).
  An instance wrapper's `valueCache` is the same: WASM's existing cache is
  required (null for none), NAPI's and Python's optional.

## The shared-layer guarantee

The backend-agnostic TypeScript layer (`js/`) works on **both** WASM and NAPI. It
depends only on capabilities present in **all** backends it runs on — the
instance-wrapper, registry, export, and extension APIs (top four rows). It does
**not** call the conversion/coerce/card-display group, so NAPI's leaner surface
does not limit it. `tests/dual-backend/staticStoreRegistry.test.ts` runs the
`StaticStore` and `all()` → `getRootViewModel` → `toSnapshot` path on both.

## One output: what every backend writes

Surfaces differ; output does not. Wherever two backends both hand out a value,
they hand out the same JSON, byte for byte, because core's serde is the only
definition of it:

- **Core serialises; bindings don't.** No binding builds a `toJSON`/`to_dict` by
  hand. WASM goes through `js_json::to_value`, NAPI through `json_arg::to_js` (or
  a `serde_json::Value` return), and Python's dataclass `to_dict`s through
  `alizarin.canonical_static`. Each route goes via `serde_json::Value`, so JS objects
  are plain (no `Map`s) and keys come in its sorted order.
- **Empty is `null`, never `undefined`.** An absent optional result is `null`
  on every backend: WASM getters and functions return `JsValue` typed `T | null`
  (`js_json::or_null`), never `Option<T>` (which wasm-bindgen makes `undefined`,
  and `JSON.stringify` drops).
- **Which empty fields are written is core's choice, and follows Arches' shape.**
  A tile always writes `tileid`, `parenttile_id` and `sortorder` (`null` when
  empty), because Arches' business-data importer indexes them directly, and
  leaves out an empty `provisionaledits`, which it doesn't read. A publication
  always writes `notes`. Elsewhere a field core marks `skip_serializing_if` is
  left out when empty, on every backend alike.
- **Serialisation is byte-stable.** A `HashMap` field of a serialisable core
  struct either is a `BTreeMap` (small, hot maps such as a tile's `data`) or is
  written through `crate::sorted_serde::sorted_map`/`sorted_opt_map` (public
  fields whose Rust type stays). Otherwise a struct serialised straight to a
  string would come out in hash order, different on each run.

Checked by: `crates/alizarin-core/tests/output_parity_test.rs` (core writes
`tests/data/output-parity/expected.json`; byte-stability), which
`tests/dual-backend/outputParity.test.ts` (WASM, NAPI: every route, plus getters)
and `crates/alizarin-python/tests/test_output_parity.py` hold each binding to,
and `tests/sourceParity.test.ts`, which lints the sources for the rules above. A
deliberate change to the output regenerates the golden file
(`ALIZARIN_UPDATE_GOLDEN=1`), and the diff is the review.

## Addable on demand

The NAPI gaps are **thin wrappers over existing shared core** —
`alizarin_core::batch_convert_trees`, `alizarin_core::type_coercion::*`,
`alizarin_core::card_traversal::serialize_card`. If a future NAPI consumer needs
them, exposing them is a mechanical binding change (mirroring the WASM/Python
wrappers), not new core work. They are omitted today because shipping unused
public surface in a stable release is a liability, not a feature.

## 2.0 statement

For 2.0, the committed surface is the matrix above. New features land on all
three backends with parity tests (see "Backend parity is mandatory" in
`CLAUDE.md`); the NAPI gaps above are the remaining written-down exceptions.
Consumers should target the backend matching their environment (browser → WASM,
Node ETL → NAPI, notebooks → Python).
