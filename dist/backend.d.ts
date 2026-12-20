/**
 * Backend abstraction for WASM vs NAPI.
 *
 * When running in Node.js CLI environments (e.g., starches-builder), the NAPI
 * backend avoids WASM linear memory limits. In browsers or when NAPI is
 * unavailable, the WASM backend is used.
 *
 * Usage:
 *   import { setBackend, createInstanceWrapper } from './backend';
 *   setBackend('napi');  // before any wrapper creation
 */
import type { ResourceHandle } from "../pkg/alizarin";
import type { StaticGraphMeta as StaticGraphMetaJson } from "./static/data";
import { GraphMeta } from "./static/wrappers";
export type BackendType = 'wasm' | 'napi';
/**
 * Register the loaded WASM module. Called by _wasm.ts after initialization.
 * This avoids require() of ESM packages in factory functions.
 */
export declare function setWasmModule(mod: any): void;
/**
 * Set the active backend. Must be called before creating any instance wrappers.
 */
export declare function setBackend(backend: BackendType): void;
export declare function getBackend(): BackendType;
/**
 * Try to load the NAPI module. Returns null if unavailable.
 */
export declare function getNapiModule(): any;
/**
 * Register a pre-loaded NAPI module (for when require() path resolution
 * doesn't work, e.g., in bundled environments).
 */
export declare function setNapiModule(mod: any): void;
/**
 * Set core's current language (what a plain string is taken as when coerced or
 * assigned) on every loaded backend, and on any loaded later: so it is one
 * value, as Python's `set_current_language` is.
 */
export declare function setCoreLanguage(lang: string): void;
/**
 * Set the languages descriptors are computed in (Arches' `LANGUAGES`;
 * `["en"]` unless set) on every loaded backend, and on any loaded later, as
 * Python's `set_descriptor_languages`. A resource's descriptors in others
 * are computed too, so none is lost.
 */
export declare function setDescriptorLanguages(languages: string[]): void;
/** The languages descriptors are computed in. */
export declare function getDescriptorLanguages(): string[];
/**
 * Safely serialize a value to JSON. NAPI class instances (e.g. GraphHandle)
 * have getter-only properties that are not enumerable, so JSON.stringify produces
 * "{}". This helper detects that case and uses the NAPI object's own toJson/
 * toJsonString method, or throws a clear error instead of silently producing "{}".
 */
export declare function safeStringify(value: any): string;
/**
 * Create an instance wrapper for a resource.
 * Returns either a WASMResourceInstanceWrapper or NapiResourceInstanceWrapper,
 * both of which share the same method interface.
 *
 * If registry is provided in NAPI mode, tiles are loaded directly from Rust
 * (avoids the JS→Rust serialization round-trip for tile data).
 *
 * `modelId` is the model wrapper's `modelId`: the instance then reads through
 * that model (its permissions and prunes); without it, the graph's latest.
 */
export declare function createInstanceWrapperForResource(resource: ResourceHandle, registry?: any, modelId?: string): any;
/**
 * Load tiles onto an instance wrapper from a resource. A resource class
 * (the ResourceHandle on either backend) is read in Rust as it
 * is; on NAPI a plain object goes as its JSON text, on WASM as its tiles.
 */
export declare function loadTilesFromResource(wrapper: any, resource: any, assumeComprehensive?: boolean): void;
/**
 * Load tiles onto an instance wrapper from a tiles array.
 * In NAPI mode, stringifies first for single-pass deserialization in Rust.
 * In WASM mode, passes the JS array directly (serde_wasm_bindgen handles it).
 */
export declare function loadTiles(wrapper: any, tiles: any): void;
/**
 * Create an instance wrapper for a model (no resource data yet).
 *
 * If `resourceId` is provided, a minimal resource metadata is set so the
 * tile-source fast path can look up tiles by resource. `graphId` may be a
 * model wrapper's `modelId`, to read through that model rather than the
 * graph's latest.
 */
export declare function createInstanceWrapperForModel(graphId: string, resourceId?: string): any;
/**
 * Create a resource registry (for staticStore).
 */
export declare function createResourceRegistry(): any;
/**
 * Get or create a backend-appropriate RDM cache.
 * In WASM mode returns WasmRdmCache; in NAPI mode returns NapiRdmCache.
 */
export declare function getRdmCache(): any;
/**
 * Get or create a backend-appropriate node config manager.
 */
export declare function getNodeConfigManager(): any;
/**
 * Register an extension handler for a custom datatype.
 *
 * In WASM mode, the handler (JS object with coerce/renderDisplay/resolveMarkers)
 * is passed to Rust via wasm-bindgen.
 *
 * In NAPI mode, an extension registers itself in Rust through its own native
 * module (e.g. `@alizarin/clm-napi`), which hands its handler to
 * `@alizarin/napi` by pointer; the base crates link no extension. The JS
 * handler object is not used: this call only warns if no handler for
 * `datatype` has been registered (`hasExtensionHandler`), and otherwise does
 * nothing. The hot path stays in Rust, with no FFI boundary crossings.
 */
export declare function registerExtensionHandler(datatype: string, handler: any): void;
/**
 * Register a derive provider for the active backend.
 *
 * - WASM: `provider` is `{ derive(resourceId, tiles, config, lookup) }`, called
 *   synchronously; `lookup(kind, key)` answers from the graph during the call
 *   (0 root, 1 node by alias, 2 node by id, 3 nodegroup by id).
 * - NAPI: `provider` is the extension's `DeriveProviderInfo` pointer, as a
 *   BigInt from its native module; `providerId` is checked against it.
 *
 * As Python's `register_derive_provider`.
 */
export declare function registerDeriveProvider(providerId: string, provider: any): void;
/**
 * Register an extension's graph mutation for the active backend.
 *
 * - WASM: `handler` is `(graph, params) => graph`, over plain objects.
 * - NAPI: `handler` is the extension's `MutationHandlerInfo` pointer, as a
 *   BigInt from its native module; `name` is checked against it.
 *
 * `conformance` is WASM's; a native handler carries its own. As Python's
 * `register_extension_mutation`.
 */
export declare function registerExtensionMutation(name: string, handler: any, conformance?: string): void;
/** Whether an extension mutation is registered under `name` on the active backend. */
export declare function hasExtensionMutation(name: string): boolean;
/** Whether a derive provider is registered under `providerId` on the active backend. */
export declare function hasDeriveProvider(providerId: string): boolean;
/**
 * Whether any value folded into `summary` (a `datatype` fold summary, e.g. an
 * Aggregate node value) could match `predicate`. Conservative: `false` only
 * when certain, so whatever the summary covers (e.g. a Layer) can be skipped.
 * Predicates: `{range: {min, max}}` for number/date/edtf, or a handler's own
 * (geo: `{bbox: [minx, miny, maxx, maxy]}`); anything undecidable is `true`.
 */
export declare function foldMayMatch(datatype: string, summary: unknown, predicate: unknown, config?: unknown): boolean;
/**
 * Create a model wrapper backend (graph schema operations).
 * Returns either a WASMResourceModelWrapper or NapiResourceModelWrapper.
 *
 * In WASM mode, the wkrm is passed to the constructor (WASM stores it).
 * In NAPI mode, only the graph and defaultAllow are needed — wkrm is
 * stored in the TS ResourceModelWrapper directly.
 */
export declare function createResourceModelWrapper(wkrm: WKRM, graph: any, defaultAllow: boolean): any;
/**
 * A WKRM (Well-Known Resource Model): a graph's metadata, and the names the
 * ORM gives its model. The same class on every backend.
 */
export declare class WKRM {
    readonly graphId: string;
    readonly modelName: string;
    readonly modelClassName: string;
    readonly meta: GraphMeta;
    /** From a graph's metadata: a `GraphMeta`, or core's JSON for one. */
    constructor(meta: GraphMeta | StaticGraphMetaJson);
}
/** A WKRM from a graph's metadata: a `GraphMeta`, or core's JSON for one. */
export declare function createWKRM(meta: GraphMeta | StaticGraphMetaJson): WKRM;
/** The WKRM class (for instanceof checks or direct construction). */
export declare function getWKRMClass(): typeof WKRM;
/**
 * Generic factory: a static type built by core from a JS object. On WASM, an
 * instance of the class (StaticNode, StaticResource, ...), a serde wrapper with
 * getters; on NAPI, the plain object core builds (`constructStatic`), except
 * a resource, which is a ResourceHandle held in Rust as on WASM.
 */
export declare function createWasmType(className: string, data: any): any;
/**
 * A static type (`"node"`, `"card"`, ...) built from a JS object by core:
 * core's JSON, defaults filled, on either backend. The wrappers' `create`.
 */
export declare function constructStatic(kind: string, data: unknown): any;
/** The summaries of a business data file's resources, without reading their
 *  tiles, as core's JSON: core's reading on either backend. */
export declare function summariesFromBusinessDataJson(json: string): any[];
export declare function createStaticGraphMeta(data: any): any;
export declare function createStaticGraph(data: any): any;
export declare function createStaticNode(data: any): any;
export declare function createStaticTile(data: any): any;
export declare function createStaticEdge(data: any): any;
export declare function createStaticResource(data: any): any;
/**
 * The metadata header for a summary (core's JSON, a `ResourceSummary`, or
 * anything with core's JSON as `toJSON()`), as core's JSON.
 */
export declare function summaryToMetadata(summary: any): any;
/**
 * Lightweight resource with no tiles, from a registry summary.
 */
/** A resource handle without tiles from a summary: core's JSON for one, a
 *  `ResourceSummary`, or anything else with core's JSON as `toJSON()`. */
export declare function createStaticResourceFromSummary(summary: any): any;
export declare function createStaticNodegroup(data: any): any;
export declare function createStaticCard(data: any): any;
export declare function createStaticPublication(data: any): any;
export declare function createStaticCardsXNodesXWidgets(data: any): any;
export declare function createStaticTranslatableString(data: any): any;
/**
 * Parse a JSON string into a StaticGraph.
 * In WASM mode uses the Rust parser; in NAPI mode just JSON.parse (NAPI
 * stringifies again when it needs the data in Rust).
 */
export declare function parseStaticGraph(jsonText: string): any;
/**
 * Apply a core mutation request (JSON) to a graph of the active backend,
 * giving a new graph of the same kind. Core does the work on every backend.
 */
export declare function applyGraphMutations(graph: any, mutationsJson: string): any;
/**
 * A new graph of the active backend from a core mutation request (JSON)
 * whose first mutation is `CreateGraph`. Core does the work on every backend.
 */
export declare function applyGraphMutationsCreate(mutationsJson: string): any;
/**
 * Registered graphs (all, or `graphIds`) as prebuild files, by core on either
 * backend: `{graphFiles, referenceDataFiles, businessDataFiles}`, each a list
 * of `{relativePath, content}`.
 */
export declare function buildPrebuildExport(baseUri: string, graphIds?: string[] | null): any;
/**
 * How the ORM names a field, and a field's group, by core on either backend:
 * `"<model> - <node name>"` / `"<model> - <nodegroup name>"`, the node name
 * alone without a model, a list's in brackets.
 */
export declare function describeField(modelName: string | null, nodeName: string, list: boolean): string;
export declare function describeFieldGroup(modelName: string | null, nodeName: string, nodegroupName: string | null, list: boolean): string;
/**
 * An EDTF value's days since 1970-01-01 (`upper` inclusive, `null` for an open
 * end) and qualifiers, or `null` if it can't be read: core's, on either backend.
 */
export declare function quantizeEdtf(value: string): {
    lower: number | null;
    upper: number | null;
    approximate: boolean;
    uncertain: boolean;
} | null;
/** The markdown renderers' markup for one value (`{kind, ...}`): core's, on either backend. */
export declare function renderMarkdownFragment(input: {
    [key: string]: any;
}): {
    text: string;
    clean: string;
};
/**
 * Trees to tiles, and resource merging, by core on either backend, against
 * registered graph `graphId` (`registerGraph`), with the arguments and
 * defaults every binding has (fromCamel false, strict true, randomIds false,
 * resolveMarkers true, skipExtensions false). Concept values resolve against
 * the global RDM cache (a cache's own `treeToTiles` / `batchTreesToTiles` uses
 * that cache first). Each returns core's JSON: `{business_data: {resources}}`;
 * batch adds `errors`, `error_count`, `warnings`, `warning_count`; merges give
 * `{resource, warnings}` / `{resources, warnings}`.
 */
export declare function treeToTiles(treeJson: string, graphId: string, resourceId?: string | null, idKey?: string | null, fromCamel?: boolean | null, strict?: boolean | null, randomIds?: boolean | null, scopes?: string | null, tileNamespace?: string | null): any;
export declare function batchTreesToTiles(treesJson: string, graphId: string, idKeys?: string[] | null, fromCamel?: boolean | null, strict?: boolean | null, randomIds?: boolean | null, resolveMarkers?: boolean | null, scopes?: string | null, skipExtensions?: boolean | null, tileNamespace?: string | null): any;
export declare function mergeResources(resourcesJson: string): any;
export declare function batchMergeResources(batchesJson: string, recomputeDescriptors?: boolean, strict?: boolean): any;
/**
 * Whether two nodes (StaticNodes or plain, possibly partial, objects) are the
 * same apart from their ids, by core on either backend: `"same"`,
 * `"same_ids_partial"`, `"nodeid_conflict"`, `"nodegroup_id_conflict"`,
 * `"graph_id_conflict"` or `"different"`.
 */
export declare function compareNodes(a: any, b: any): string;
/**
 * Parse a business_data JSON string into resources held in Rust, by core on
 * either backend (the ResourceHandle).
 */
export declare function parseStaticResources(jsonText: string): any[];
/**
 * Build a mapping from node alias to collection ID based on graph definition.
 * Backend-aware: calls WASM or NAPI implementation.
 */
export declare function buildAliasToCollectionMap(graphJson: string, resolvableDatatypes: string[], configKeys: string[]): Record<string, string>;
/**
 * Scan a JSON tree to find which collections are needed for resolution.
 * Backend-aware: calls WASM or NAPI implementation.
 */
export declare function findNeededCollections(treeJson: string, aliasToCollection: Record<string, string>): string[];
/**
 * The collections a tree's values are looked up in, against registered graph
 * `graphId` (extension datatypes included), sorted: core's, on either backend.
 */
export declare function collectionsForTree(treeJson: string, graphId: string): string[];
/** Whether core's global RDM cache, which tree to tiles reads, holds a collection. */
export declare function globalRdmHasCollection(collectionId: string): boolean;
/**
 * Add collections in Alizarin's collection JSON (one or an array, as core's
 * SkosCollection reads it) to core's global RDM cache: their ids.
 */
export declare function addToGlobalRdmCacheFromSkosJson(json: string): string[];
/**
 * Check if a string is a valid UUID.
 * Backend-aware: calls WASM or NAPI implementation.
 */
export declare function isValidUuid(s: string): boolean;
/**
 * Set the global RDM namespace (UUID or http(s) URL) for deterministic IDs;
 * the string itself is the base URI for SKOS collections read from XML.
 * Backend-aware: calls WASM or NAPI implementation.
 */
export declare function setRdmNamespace(namespace: string): void;
/**
 * The string the global RDM namespace was set from, or null if not set.
 * Backend-aware: calls WASM or NAPI implementation.
 */
export declare function getRdmNamespaceRaw(): string | null;
/**
 * One resource's JSON (a StaticResource, or flat `{resourceinstanceid,
 * graph_id, tiles}`) as a node tree, against the registered graph the
 * resource names (registered when a `ResourceModelWrapper` is made for it, or
 * with `registerGraph`). Core does the work, on either backend.
 */
export declare function tilesToTree(resourceJson: string): any;
/**
 * One resource's JSON as a card tree (`{resourceinstance, cards}`), as for
 * `tilesToTree`.
 */
export declare function cardsToTree(resourceJson: string): any;
/**
 * Each resource of a JSON array as a node tree, as for `tilesToTree`:
 * `{success, results, count, errors, error_count}`. Strict (the default), the
 * first failure throws.
 */
export declare function batchTilesToTrees(resourcesJson: string, strict?: boolean | null): any;
/**
 * Get the default resolvable datatypes.
 * Backend-aware: calls WASM or NAPI implementation.
 */
export declare function getDefaultResolvableDatatypes(): string[];
/**
 * Get the default config keys for collection IDs.
 * Backend-aware: calls WASM or NAPI implementation.
 */
export declare function getDefaultConfigKeys(): string[];
export interface RegistryStats {
    total: number;
    full_count: number;
    summary_count: number;
    total_tiles: number;
    cache_entries: number;
    cache_bytes_est: number;
    tile_bytes_est: number;
}
export interface MemoryUsage {
    backend: BackendType;
    /** V8 JS heap used, in bytes */
    jsHeapUsed: number;
    /** V8 JS heap total allocated, in bytes */
    jsHeapTotal: number;
    /** WASM linear memory size in bytes (WASM only, 0 for NAPI) */
    wasmMemory: number;
    /** Process resident set size in bytes (Node.js only, 0 in browser) */
    rss: number;
    /** Estimated native/Rust memory: rss - jsHeapTotal - wasmMemory (Node.js only) */
    nativeEstimate: number;
    /** Registry breakdown stats (if available) */
    registry?: RegistryStats;
}
/**
 * Get memory usage broken down by JS heap, WASM linear memory, and native (Rust) allocation.
 *
 * For WASM backend: arrayBuffers from process.memoryUsage() captures WASM linear memory.
 * For NAPI backend: native Rust memory is estimated as RSS minus JS heap minus arrayBuffers.
 *
 * Pass a registry (staticStore.registry) to include Rust-side registry breakdown stats.
 *
 * Note: on Node.js, process.memoryUsage().arrayBuffers includes WASM linear memory
 * since V8 tracks it as an external ArrayBuffer.
 */
export declare function getMemoryUsage(registry?: any): MemoryUsage;
/**
 * Format memory usage as a compact human-readable string.
 * Pass a registry (staticStore.registry) to include registry breakdown.
 */
export declare function formatMemoryUsage(memOrRegistry?: MemoryUsage | any): string;
/**
 * Auto-detect the best backend for the current environment.
 * Prefers NAPI in Node.js when available, falls back to WASM.
 */
export declare function autoDetectBackend(): BackendType;
