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
import type { StaticGraphMeta as StaticGraphMetaJson, StaticResourceReference } from "./static/data";
import type { RenderRequest, RenderFormat, ResourceLink } from "./interfaces";
import { GraphMeta } from "./static/wrappers";

export type BackendType = 'wasm' | 'napi';

let _backend: BackendType = 'wasm';
let _napiModule: any = null;
let _wasmModule: any = null;

/**
 * Register the loaded WASM module. Called by _wasm.ts after initialization.
 * This avoids require() of ESM packages in factory functions.
 */
export function setWasmModule(mod: any) {
  _wasmModule = mod;
  installTileData(mod.TileHandle);
  applyCoreLanguage();
}

/** The WASM module's linear memory, once initialised (its init's output). */
let _wasmMemory: WebAssembly.Memory | null = null;

/** Note the WASM module's linear memory, for getMemoryUsage. */
export function setWasmMemory(memory: WebAssembly.Memory | null | undefined) {
  _wasmMemory = memory ?? null;
}

// ============================================================================
// tile.data: one write-through Map per tile, on either backend
// ============================================================================

/** Core's key order (a byte-wise sort of UTF-8, which is code-point order). */
function compareKeys(a: string, b: string): number {
  const ai = a[Symbol.iterator]();
  const bi = b[Symbol.iterator]();
  for (;;) {
    const x = ai.next();
    const y = bi.next();
    if (x.done || y.done) return x.done === y.done ? 0 : x.done ? -1 : 1;
    const d = x.value.codePointAt(0)! - y.value.codePointAt(0)!;
    if (d !== 0) return d;
  }
}

/**
 * A tile's data as a Map that writes through: `set`, `delete` and `clear`
 * also change the native tile, one entry at a time, so `tile.data.set(k, v)`
 * persists on WASM and NAPI alike. Reads are plain Map reads. Iteration is in
 * core's key order, as the tile serialises them: a new key is appended and
 * the order restored at the next iteration, so adding keys stays O(1).
 */
class TileDataMap extends Map<string, any> {
  #tile: any;
  #unsorted = false;

  constructor(tile: any, entries: Iterable<[string, any]>) {
    super();
    this.#tile = tile;
    for (const [key, value] of entries) super.set(key, value);
  }

  #sort(): void {
    if (!this.#unsorted) return;
    const entries = [...super.entries()].sort((a, b) => compareKeys(a[0], b[0]));
    super.clear();
    for (const [k, v] of entries) super.set(k, v);
    this.#unsorted = false;
  }

  set(key: string, value: any): this {
    this.#tile.setDataEntry(key, value);
    if (!super.has(key)) this.#unsorted = true;
    super.set(key, value);
    return this;
  }

  entries(): MapIterator<[string, any]> {
    this.#sort();
    return super.entries();
  }

  keys(): MapIterator<string> {
    this.#sort();
    return super.keys();
  }

  values(): MapIterator<any> {
    this.#sort();
    return super.values();
  }

  forEach(callback: (value: any, key: string, map: Map<string, any>) => void, thisArg?: any): void {
    this.#sort();
    super.forEach(callback, thisArg);
  }

  [Symbol.iterator](): MapIterator<[string, any]> {
    return this.entries();
  }

  delete(key: string): boolean {
    this.#tile.deleteDataEntry(key);
    return super.delete(key);
  }

  clear(): void {
    for (const key of [...this.keys()]) this.#tile.deleteDataEntry(key);
    super.clear();
  }
}

const _tileDataMaps = new WeakMap<object, TileDataMap>();
const _tileDataInstalled = Symbol('alizarin.tileData');

/**
 * Give a native tile class (the TileHandle on WASM and NAPI) the
 * write-through `data` Map, in place of its own `data`, which returns a copy.
 * Assigning `tile.data` (a Map or a plain object) still replaces it all.
 */
function installTileData(TileClass: any): void {
  if (!TileClass || TileClass.prototype[_tileDataInstalled]) return;
  const native = Object.getOwnPropertyDescriptor(TileClass.prototype, 'data');
  if (!native?.get || !native.set) return;
  Object.defineProperty(TileClass.prototype, 'data', {
    configurable: true,
    enumerable: native.enumerable,
    get(this: any) {
      let map = _tileDataMaps.get(this);
      if (!map) {
        const copy = native.get!.call(this);
        map = new TileDataMap(this, copy instanceof Map ? copy : Object.entries(copy ?? {}));
        _tileDataMaps.set(this, map);
      }
      return map;
    },
    set(this: any, value: any) {
      native.set!.call(this, value instanceof Map ? Object.fromEntries(value) : value);
      _tileDataMaps.delete(this);
    },
  });
  TileClass.prototype[_tileDataInstalled] = true;
}

function getWasmModule(): any {
  if (!_wasmModule) {
    throw new Error('WASM module not loaded. Call initWasm() first, or use setBackend("napi").');
  }
  return _wasmModule;
}

/**
 * Set the active backend. Must be called before creating any instance wrappers.
 */
export function setBackend(backend: BackendType) {
  _backend = backend;
  if (backend === 'napi') {
    _napiModule = getNapiModule();
  }
}

export function getBackend(): BackendType {
  return _backend;
}

/**
 * Try to load the NAPI module. Returns null if unavailable.
 */
export function getNapiModule(): any {
  if (_napiModule) return _napiModule;
  // Check globalThis in case setNapiModule was called from another module instance
  if ((globalThis as any).__alizarin_napi) {
    _napiModule = (globalThis as any).__alizarin_napi;
    installTileData(_napiModule.TileHandle);
    return _napiModule;
  }
  return null;
}

/**
 * Register a pre-loaded NAPI module (for when require() path resolution
 * doesn't work, e.g., in bundled environments).
 */
export function setNapiModule(mod: any) {
  _napiModule = mod;
  _backend = 'napi';
  installTileData(mod.TileHandle);
  // Expose for modules that can't import backend.ts without circular deps
  (globalThis as any).__alizarin_napi = mod;
  applyCoreLanguage();
}

// ============================================================================
// Current language
// ============================================================================

let _coreLanguage: string | undefined;

/**
 * Set core's current language (what a plain string is taken as when coerced or
 * assigned) on every loaded backend, and on any loaded later: so it is one
 * value, as Python's `set_current_language` is.
 */
export function setCoreLanguage(lang: string): void {
  _coreLanguage = lang;
  applyCoreLanguage();
}

function applyCoreLanguage(): void {
  for (const mod of [_wasmModule, getNapiModule()]) {
    if (_coreLanguage !== undefined && mod && typeof mod.setCurrentLanguage === 'function') {
      mod.setCurrentLanguage(_coreLanguage);
    }
    if (_descriptorLanguages !== undefined && mod && typeof mod.setDescriptorLanguages === 'function') {
      mod.setDescriptorLanguages(_descriptorLanguages);
    }
  }
}

let _descriptorLanguages: string[] | undefined;

/**
 * Set the languages descriptors are computed in (Arches' `LANGUAGES`;
 * `["en"]` unless set) on every loaded backend, and on any loaded later, as
 * Python's `set_descriptor_languages`. A resource's descriptors in others
 * are computed too, so none is lost.
 */
export function setDescriptorLanguages(languages: string[]): void {
  if (languages.length === 0 || languages.some((l) => !l.trim() || l === 'slug' || l === 'point')) {
    throw new Error(`Not languages descriptors can be kept in: ${JSON.stringify(languages)}`);
  }
  _descriptorLanguages = [...languages];
  applyCoreLanguage();
}

/** The languages descriptors are computed in. */
export function getDescriptorLanguages(): string[] {
  return _descriptorLanguages ? [..._descriptorLanguages] : ['en'];
}

// ============================================================================
// Safe serialization for NAPI objects
// ============================================================================

/**
 * Safely serialize a value to JSON. NAPI class instances (e.g. GraphHandle)
 * have getter-only properties that are not enumerable, so JSON.stringify produces
 * "{}". This helper detects that case and uses the NAPI object's own toJson/
 * toJsonString method, or throws a clear error instead of silently producing "{}".
 */
export function safeStringify(value: any): string {
  if (value === null || value === undefined) return JSON.stringify(value);
  if (typeof value === 'string') return value;
  // NAPI objects have a constructor from the native module — plain objects have Object
  const isNapiObject = value.constructor &&
    value.constructor.name !== 'Object' &&
    value.constructor.name !== 'Array' &&
    JSON.stringify(value) === '{}';
  if (isNapiObject) {
    throw new Error(
      `Cannot JSON.stringify a ${value.constructor.name} instance — ` +
      `NAPI class getters are not enumerable. Use a direct method instead.`
    );
  }
  return JSON.stringify(value);
}

// ============================================================================
// Instance wrapper factories
// ============================================================================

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
export function createInstanceWrapperForResource(resource: ResourceHandle, registry?: any, modelId?: string): any {
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
    const wrapper = new napi.NapiResourceInstanceWrapper(modelId ?? resource.resourceinstance.graph_id);
    // Try direct registry load (avoids re-serializing all tile data through JS)
    const resourceId = resource.resourceinstance.resourceinstanceid;
    if (registry && typeof wrapper.loadFromRegistry === 'function') {
      const loaded = wrapper.loadFromRegistry(resourceId, registry);
      if (!loaded) {
        // Fallback to JSON string pass-through
        loadTilesFromResource(wrapper, resource);
      }
    } else {
      loadTilesFromResource(wrapper, resource);
    }
    return wrapper;
  }
  const { newWASMResourceInstanceWrapperForResource } = getWasmModule();
  return newWASMResourceInstanceWrapperForResource(resource, modelId ?? null);
}

/**
 * Load tiles onto an instance wrapper from a resource. A resource class
 * (the ResourceHandle on either backend) is read in Rust as it
 * is; on NAPI a plain object goes as its JSON text, on WASM as its tiles.
 */
export function loadTilesFromResource(wrapper: any, resource: any, assumeComprehensive?: boolean): void {
  if (_backend === 'napi') {
    const isHandle = resource instanceof getNapiModule().ResourceHandle;
    wrapper.loadTilesFromResource(isHandle ? resource : JSON.stringify(resource), assumeComprehensive);
  } else if (resource instanceof getWasmModule().ResourceHandle) {
    // WASM class instance — pass reference directly (no serialization)
    wrapper.loadTilesFromResource(resource, assumeComprehensive);
  } else {
    // Plain JS object — use loadTiles with the tiles array
    wrapper.loadTiles(resource.tiles || []);
  }
}

/**
 * Load tiles onto an instance wrapper from a tiles array.
 * In NAPI mode, stringifies first for single-pass deserialization in Rust.
 * In WASM mode, passes the JS array directly (serde_wasm_bindgen handles it).
 */
export function loadTiles(wrapper: any, tiles: any): void {
  if (_backend === 'napi') {
    wrapper.loadTiles(JSON.stringify(tiles));
  } else {
    wrapper.loadTiles(tiles);
  }
}

/**
 * Create an instance wrapper for a model (no resource data yet).
 *
 * If `resourceId` is provided, a minimal resource metadata is set so the
 * tile-source fast path can look up tiles by resource. `graphId` may be a
 * model wrapper's `modelId`, to read through that model rather than the
 * graph's latest.
 */
export function createInstanceWrapperForModel(graphId: string, resourceId?: string): any {
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
    return new napi.NapiResourceInstanceWrapper(graphId, resourceId ?? null);
  }
  const { newWASMResourceInstanceWrapperForModel } = getWasmModule();
  return newWASMResourceInstanceWrapperForModel(graphId, resourceId ?? null);
}

// ============================================================================
// Resource registry factory
// ============================================================================

/**
 * Create a resource registry (for staticStore).
 */
export function createResourceRegistry(): any {
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
    return new napi.RegistryHandle();
  }
  return new (getWasmModule().RegistryHandle)();
}

// ============================================================================
// RDM cache factory
// ============================================================================

// One RDM cache per backend. Everything that fills or reads vocabularies
// (StaticCollection, RDM.clear, forDisplayJson, ensureWasmRdmCache) uses it,
// so a collection loaded through any of them is seen by all.
const _rdmCaches: { wasm?: any; napi?: any } = {};

/**
 * The active backend's RDM cache: a WasmRdmCache on WASM, a NapiRdmCache on
 * NAPI. One per backend, so switching backend doesn't hand back the other's.
 */
export function getRdmCache(): any {
  if (_backend === 'napi') {
    if (!_rdmCaches.napi) {
      const napi = getNapiModule();
      if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
      _rdmCaches.napi = new napi.NapiRdmCache();
    }
    return _rdmCaches.napi;
  }
  return getWasmRdmCache();
}

/**
 * The WASM backend's RDM cache, whichever backend is active: the one
 * `getRdmCache()` returns on WASM. Throws before the WASM module is loaded.
 */
export function getWasmRdmCache(): any {
  if (!_rdmCaches.wasm) {
    const { WasmRdmCache } = getWasmModule();
    _rdmCaches.wasm = new WasmRdmCache();
  }
  return _rdmCaches.wasm;
}

/** Whether the WASM backend's RDM cache has been created. */
export function hasWasmRdmCache(): boolean {
  return _rdmCaches.wasm !== undefined;
}

let _nodeConfigManager: any = null;

/**
 * Get or create a backend-appropriate node config manager.
 */
export function getNodeConfigManager(): any {
  if (_nodeConfigManager) return _nodeConfigManager;
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
    _nodeConfigManager = new napi.NapiNodeConfigManager();
  } else {
    const { WasmNodeConfigManager } = getWasmModule();
    _nodeConfigManager = new WasmNodeConfigManager();
  }
  return _nodeConfigManager;
}

// ============================================================================
// Extension handler registration
// ============================================================================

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
export function registerExtensionHandler(datatype: string, handler: any): void {
  if (_backend === 'napi') {
    // NAPI: the extension's own native module registered it. Verify it's known.
    const napi = getNapiModule();
    if (napi && typeof napi.hasExtensionHandler === 'function') {
      if (!napi.hasExtensionHandler(datatype)) {
        console.warn(`[alizarin] Extension handler for '${datatype}' not found in NAPI binary`);
      }
    }
    return;
  }
  // WASM: register JS handler callbacks into Rust via wasm-bindgen
  const mod = getWasmModule();
  mod.registerExtensionHandler(datatype, handler);
}

/**
 * Register a derive provider for the active backend.
 *
 * - WASM: `provider` is `{ derive(resourceId, tiles, config, lookup) }`, called
 *   synchronously; `lookup(kind, key)` answers from the graph during the call
 *   (0 root, 1 node by alias, 2 node by id, 3 nodegroup by id). Optionally
 *   `mergeDeclarations(configs)`: the declarations a layered graph's layers
 *   make of one of its functions (topmost first) merged into the one that
 *   runs, throwing if they can't be; without it the topmost runs.
 * - NAPI: `provider` is the extension's `DeriveProviderInfo` pointer, as a
 *   BigInt from its native module; `providerId` is checked against it.
 *
 * As Python's `register_derive_provider`.
 */
export function registerDeriveProvider(providerId: string, provider: any): void {
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (typeof provider !== 'bigint') {
      throw new Error(`On the NAPI backend, register ${providerId} with its native module's pointer`);
    }
    const registered = napi.registerDeriveProvider(provider);
    if (registered !== providerId) {
      throw new Error(`Expected derive provider ${providerId}, the native module provides ${registered}`);
    }
    return;
  }
  getWasmModule().registerDeriveProvider(providerId, provider);
}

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
export function registerExtensionMutation(name: string, handler: any, conformance?: string): void {
  if (_backend === 'napi') {
    if (typeof handler !== 'bigint') {
      throw new Error(`On the NAPI backend, register ${name} with its native module's pointer`);
    }
    const registered = getNapiModule().registerExtensionMutation(handler);
    if (registered !== name) {
      throw new Error(`Expected extension mutation ${name}, the native module provides ${registered}`);
    }
    return;
  }
  getWasmModule().registerExtensionMutation(name, handler, conformance);
}

/**
 * The SKOS collection JSON in `json` (one, or an array) as core reads it on
 * the active backend: each label and note in core's shape (`{id, value}`)
 * whatever shape it was written in, and each field core could not read, as
 * `concept <id>: <field>`. As Python's `read_skos_collection_json`.
 */
export function readSkosCollectionJson(json: string): { collections: any[]; dropped: string[] } {
  const mod = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return mod.readSkosCollectionJson(json);
}

/** Whether an extension mutation is registered under `name` on the active backend. */
export function hasExtensionMutation(name: string): boolean {
  const mod = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return mod.hasExtensionMutation(name);
}

/** Whether a derive provider is registered under `providerId` on the active backend. */
export function hasDeriveProvider(providerId: string): boolean {
  const mod = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return mod.hasDeriveProvider(providerId);
}

/**
 * Whether any value folded into `summary` (a `datatype` fold summary, e.g. an
 * Aggregate node value) could match `predicate`. Conservative: `false` only
 * when certain, so whatever the summary covers (e.g. a Layer) can be skipped.
 * Predicates: `{range: {min, max}}` for number/date/edtf, or a handler's own
 * (geo: `{bbox: [minx, miny, maxx, maxy]}`); anything undecidable is `true`.
 */
export function foldMayMatch(
  datatype: string,
  summary: unknown,
  predicate: unknown,
  config?: unknown,
): boolean {
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
    return napi.foldMayMatch(datatype, summary ?? null, predicate, config ?? null);
  }
  return getWasmModule().foldMayMatch(datatype, summary ?? null, predicate, config ?? null);
}

// ============================================================================
// Model wrapper factory
// ============================================================================

/**
 * Create a model wrapper backend (graph schema operations).
 * Returns either a WASMResourceModelWrapper or NapiResourceModelWrapper.
 *
 * In WASM mode, the wkrm is passed to the constructor (WASM stores it).
 * In NAPI mode, only the graph and defaultAllow are needed — wkrm is
 * stored in the TS ResourceModelWrapper directly.
 */
export function createResourceModelWrapper(wkrm: WKRM, graph: any, defaultAllow: boolean): any {
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
    // Prefer fromGraph when graph is already a GraphHandle
    if (napi.GraphHandle && graph instanceof napi.GraphHandle && napi.NapiResourceModelWrapper.fromGraph) {
      return napi.NapiResourceModelWrapper.fromGraph(graph, defaultAllow);
    }
    const graphJson = typeof graph === 'string' ? graph : safeStringify(graph);
    return new napi.NapiResourceModelWrapper(graphJson, defaultAllow);
  }
  // WASM's model wrapper registers its own WKRM, read from the same metadata.
  const { WASMResourceModelWrapper, WKRM: WasmWKRM } = getWasmModule();
  return new WASMResourceModelWrapper(new WasmWKRM(wkrm.meta.toJSON()), graph, defaultAllow);
}

/**
 * A model wrapper backend over the graph registered under `graphId`, plain
 * or layered, without registering it again (`createResourceModelWrapper`
 * registers the graph it is given, which would replace a layered one).
 */
export function createResourceModelWrapperForRegisteredGraph(graphId: string, defaultAllow: boolean): any {
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
    return napi.NapiResourceModelWrapper.forRegisteredGraph(graphId, defaultAllow);
  }
  return getWasmModule().WASMResourceModelWrapper.forRegisteredGraph(graphId, defaultAllow);
}

/**
 * Register a base graph and its overlays (lowest first), as JSON, as one
 * layered graph under the base's id, replacing what was registered there:
 * the base's id. Core does the work, on either backend.
 */
export function registerLayeredGraph(baseJson: string, overlaysJson: string): string {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.registerLayeredGraph(baseJson, overlaysJson);
}

/** A registered graph's metadata (a layered graph's base's, with the merged
 *  counts): core's, on either backend. */
export function getGraphMeta(graphId: string): StaticGraphMetaJson {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.getGraphMeta(graphId);
}

// ============================================================================
// WKRM factory
// ============================================================================

/**
 * A WKRM (Well-Known Resource Model): a graph's metadata, and the names the
 * ORM gives its model. The same class on every backend.
 */
export class WKRM {
  readonly graphId: string;
  readonly modelName: string;
  readonly modelClassName: string;
  readonly meta: GraphMeta;

  /** From a graph's metadata: a `GraphMeta`, or core's JSON for one. */
  constructor(meta: GraphMeta | StaticGraphMetaJson) {
    this.meta = meta instanceof GraphMeta ? meta : GraphMeta.create(meta);
    this.graphId = this.meta.graphId;
    this.modelName = this.meta.name?.toString() || 'Unnamed';
    this.modelClassName = modelClassName(this.meta.slug || null, this.modelName);
  }
}

/** A WKRM from a graph's metadata: a `GraphMeta`, or core's JSON for one. */
export function createWKRM(meta: GraphMeta | StaticGraphMetaJson): WKRM {
  return new WKRM(meta);
}

/** The WKRM class (for instanceof checks or direct construction). */
export function getWKRMClass(): typeof WKRM {
  return WKRM;
}

// ============================================================================
// Static type factories (WASM ↔ plain objects for NAPI)
// ============================================================================

/** Core's name for each static type a factory builds (`constructStatic`).
 * Tiles are left out: on NAPI they are `TileHandle`s (`createStaticTile`). */
const STATIC_KINDS = new Map<string, string>([
  ['StaticGraphMeta', 'graph_meta'],
  ['StaticNode', 'node'],
  ['StaticNodegroup', 'nodegroup'],
  ['StaticEdge', 'edge'],
  ['StaticCard', 'card'],
  ['StaticCardsXNodesXWidgets', 'cards_x_nodes_x_widgets'],
  ['StaticPublication', 'publication'],
]);

/** The native handle classes, by the static type each holds: the same name on
 *  WASM and NAPI (notes/static-wrapper-design.md). */
const HANDLE_NAMES = new Map([
  ['StaticGraph', 'GraphHandle'],
  ['StaticResource', 'ResourceHandle'],
  ['StaticTile', 'TileHandle'],
  ['StaticResourceRegistry', 'RegistryHandle'],
]);

/**
 * Generic factory: a static type built by core from a JS object. On WASM, an
 * instance of the class (StaticNode, StaticResource, ...), a serde wrapper with
 * getters; on NAPI, the plain object core builds (`constructStatic`), except
 * a resource, which is a ResourceHandle held in Rust as on WASM.
 */
export function createWasmType(className: string, data: any): any {
  if (_backend === 'napi') {
    if (className === 'StaticResource') {
      return new (getNapiModule().ResourceHandle)(data);
    }
    const kind = STATIC_KINDS.get(className);
    if (!kind) throw new Error(`Unknown static type: ${className}`);
    return getNapiModule().constructStatic(kind, data);
  }
  const Cls = getWasmModule()[HANDLE_NAMES.get(className) ?? className];
  if (!Cls) throw new Error(`Unknown WASM type: ${className}`);
  return new Cls(data);
}

/**
 * A static type (`"node"`, `"card"`, ...) built from a JS object by core:
 * core's JSON, defaults filled, on either backend. The wrappers' `create`.
 */
export function constructStatic(kind: string, data: unknown): any {
  return (_backend === 'napi' ? getNapiModule() : getWasmModule()).constructStatic(kind, data);
}

/** The summaries of a business data file's resources, without reading their
 *  tiles, as core's JSON: core's reading on either backend. */
export function summariesFromBusinessDataJson(json: string): any[] {
  return (_backend === 'napi' ? getNapiModule() : getWasmModule()).summariesFromBusinessDataJson(json);
}

// Convenience wrappers for commonly-used types:

export function createStaticGraphMeta(data: any): any {
  return createWasmType('StaticGraphMeta', data);
}

export function createStaticGraph(data: any): any {
  if (_backend === 'napi') {
    // Core's graph, as WASM's StaticGraph is; changes go through GraphMutator.
    return getNapiModule().GraphHandle.fromJsonString(JSON.stringify(data));
  }
  return new (getWasmModule().GraphHandle)(data);
}

export function createStaticNode(data: any): any {
  return createWasmType('StaticNode', data);
}

export function createStaticTile(data: any): any {
  if (_backend === 'napi') {
    const napi = getNapiModule();
    const tile = new napi.TileHandle(
      data.nodegroup_id || "",
      data.tileid || null,
      data.sortorder ?? null,
      data.resourceinstance_id || "",
      data.parenttile_id || null,
      data.provisionaledits ?? null,
    );
    // Initial data entries, in one assignment
    if (data.data) {
      tile.data = data.data;
    }
    return tile;
  }
  return createWasmType('StaticTile', data);
}

export function createStaticEdge(data: any): any {
  return createWasmType('StaticEdge', data);
}

export function createStaticResource(data: any): any {
  return createWasmType('StaticResource', data);
}

/**
 * The metadata header for a summary (core's JSON, a `ResourceSummary`, or
 * anything with core's JSON as `toJSON()`), as core's JSON.
 */
export function summaryToMetadata(summary: any): any {
  const json = typeof summary?.toJSON === 'function' ? summary.toJSON() : summary;
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
    return napi.summaryToMetadata(json);
  }
  return getWasmModule().summaryToMetadata(json);
}

/**
 * Lightweight resource with no tiles, from a registry summary.
 */
/** A resource handle without tiles from a summary: core's JSON for one, a
 *  `ResourceSummary`, or anything else with core's JSON as `toJSON()`. */
export function createStaticResourceFromSummary(summary: any): any {
  const json = typeof summary?.toJSON === 'function' ? summary.toJSON() : summary;
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
    return napi.staticResourceFromSummary(json);
  }
  return getWasmModule().staticResourceFromSummary(json);
}

export function createStaticNodegroup(data: any): any {
  return createWasmType('StaticNodegroup', data);
}

export function createStaticCard(data: any): any {
  return createWasmType('StaticCard', data);
}

export function createStaticPublication(data: any): any {
  return createWasmType('StaticPublication', data);
}

export function createStaticCardsXNodesXWidgets(data: any): any {
  return createWasmType('StaticCardsXNodesXWidgets', data);
}

export function createStaticTranslatableString(data: any): any {
  if (_backend === 'napi') {
    // Plain object or string — mimic the interface consumers expect
    if (typeof data === 'string') {
      return { en: data, toString() { return data; }, toJSON() { return data; }, toStringDefault() { return data; } };
    }
    if (typeof data === 'object' && data !== null) {
      const first = Object.values(data)[0] as string || '';
      return { ...data, toString() { return (data as any)[Object.keys(data)[0]] || ''; }, toJSON() { return data; }, toStringDefault() { return first; } };
    }
    return { toString() { return String(data ?? ''); }, toJSON() { return data; }, toStringDefault() { return String(data ?? ''); } };
  }
  const { StaticTranslatableString } = getWasmModule();
  return new StaticTranslatableString(data);
}

/**
 * Parse a JSON string into a StaticGraph.
 * In WASM mode uses the Rust parser; in NAPI mode just JSON.parse (NAPI
 * stringifies again when it needs the data in Rust).
 */
export function parseStaticGraph(jsonText: string): any {
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (napi?.GraphHandle?.fromJsonString) {
      return napi.GraphHandle.fromJsonString(jsonText);
    }
    // Fallback: plain object (pre-setDescriptorTemplate NAPI)
    const parsed = JSON.parse(jsonText);
    if (parsed.graph && Array.isArray(parsed.graph) && parsed.graph.length === 1) {
      return parsed.graph[0];
    }
    return parsed;
  }
  return getWasmModule().GraphHandle.fromJsonString(jsonText);
}

/**
 * Apply a core mutation request (JSON) to a graph of the active backend,
 * giving a new graph of the same kind. Core does the work on every backend.
 */
export function applyGraphMutations(graph: any, mutationsJson: string): any {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.applyMutationsFromJson(graph, mutationsJson);
}

/**
 * A new graph of the active backend from a core mutation request (JSON)
 * whose first mutation is `CreateGraph`. Core does the work on every backend.
 */
export function applyGraphMutationsCreate(mutationsJson: string): any {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.applyMutationsCreate(mutationsJson, null);
}

/**
 * Registered graphs (all, or `graphIds`) as prebuild files, by core on either
 * backend: `{graphFiles, referenceDataFiles, businessDataFiles}`, each a list
 * of `{relativePath, content}`.
 */
export function buildPrebuildExport(baseUri: string, graphIds?: string[] | null): any {
  const native = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return native.buildPrebuildExport(baseUri, graphIds ?? null);
}

/**
 * How the ORM names a field, and a field's group, by core on either backend:
 * `"<model> - <node name>"` / `"<model> - <nodegroup name>"`, the node name
 * alone without a model, a list's in brackets.
 */
export function describeField(modelName: string | null, nodeName: string, list: boolean): string {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.describeField(modelName, nodeName, list);
}

export function describeFieldGroup(
  modelName: string | null, nodeName: string, nodegroupName: string | null, list: boolean,
): string {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.describeFieldGroup(modelName, nodeName, nodegroupName, list);
}

/**
 * An EDTF value's days since 1970-01-01 (`upper` inclusive, `null` for an open
 * end) and qualifiers, or `null` if it can't be read: core's, on either backend.
 */
export function quantizeEdtf(
  value: string,
): { lower: number | null; upper: number | null; approximate: boolean; uncertain: boolean } | null {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.quantizeEdtf(value);
}

/** The markdown renderers' markup for one value (`{kind, ...}`): core's, on either backend. */
export function renderMarkdownFragment(input: {[key: string]: any}): { text: string; clean: string } {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.renderMarkdownFragment(JSON.stringify(input));
}

/**
 * A render tree (as `toRenderJson` gives it, edited or not) of a resource
 * of registered graph `graphId`, rendered by core on either backend: as
 * markdown in its shape (`{text, clean}` fragments, a node's own value
 * under `"_"`), or `flat` as `FlatMarkdownRenderer`'s one block. `options`
 * is a render request (`node`: the tree's top node; `templates`, ...). A
 * leaf's own `url` wins over its template; a `{"@kind": "markup", text,
 * clean?}` leaf is output as given.
 */
export function renderMarkdownTree(
  tree: object | string,
  graphId: string,
  options: RenderRequest = {},
  flat = false,
): any {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  const treeJson = typeof tree === 'string' ? tree : JSON.stringify(tree);
  const render = flat ? module.renderFlatMarkdownTree : module.renderMarkdownTree;
  return render(treeJson, graphId, options);
}

/**
 * As `renderMarkdownTree`, as custom elements (`<az-resource>`, `<az-node
 * alias name>`, `<az-concept-value id href>`, ...): one string, well-formed
 * XML and HTML both, for web components or XML tools; text and links read
 * without the elements defined. `options.elementPrefix` for another prefix.
 */
export function renderElementsTree(
  tree: object | string,
  graphId: string,
  options: RenderRequest = {},
): string {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  const treeJson = typeof tree === 'string' ? tree : JSON.stringify(tree);
  return module.renderElementsTree(treeJson, graphId, options);
}

/**
 * A resource's JSON (`{resourceinstance, tiles}`) of registered graph
 * `graphId` (plain or layered) rendered by core with no model wrapper, on
 * either backend: `options.format` `tree` (default), `markdown`,
 * `flat_markdown`, `elements` or `value`, the rest a render request. Concepts resolve
 * through core's global RDM cache, related resources' titles through
 * `resourceRegistry` (a registry handle). `renderers.renderResource` fills
 * both in.
 */
export function renderResource(
  resource: object | string,
  graphId: string,
  options: RenderRequest & { format?: RenderFormat },
  resourceRegistry: any,
): any {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  const resourceJson = typeof resource === 'string' ? resource : JSON.stringify(resource);
  return module.renderResource(resourceJson, graphId, options, resourceRegistry);
}

/**
 * The id a resource of `graphId` gets from its key (an `id_key`, a slug):
 * the uuid5 conversion uses, by core on either backend.
 */
export function resourceIdForKey(graphId: string, key: string): string {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.resourceIdForKey(graphId, key);
}

/**
 * A model's class name: its slug, else its name (else `Unnamed`), in studly
 * case (`heritage_asset` → `HeritageAsset`). Core's, as the WKRM's on every
 * backend.
 */
export function modelClassName(slug: string | null, name: string): string {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.modelClassName(slug, name);
}

/**
 * The reference in `language` (default: the current language) of the
 * resource a cache entry (`{datatype, id, type, graphId, title, descriptors,
 * meta}`, plain JSON) is of: core's `StaticResourceReference`, from
 * `registry`'s summary of it if that holds it, else from the entry; `root`
 * null.
 */
export function resourceReference(entry: object, language: string | undefined, registry: any): StaticResourceReference {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.resourceReference(entry, language, registry);
}

/**
 * Release the core model `modelId` names (a model wrapper's `modelId`), as
 * the graph manager does with the model it replaces: its indices and, if
 * nothing else holds it, its graph go. Whether there was one.
 */
export function releaseModel(modelId: string): boolean {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.releaseModel(modelId);
}

/** How many core models are registered. */
export function registeredModelCount(): number {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.registeredModelCount();
}

/**
 * A resource's JSON (`{resourceinstance, tiles}`) of registered graph
 * `graphId` (plain or layered): each link to another resource with its
 * property, by core on either backend. A link's property is its value's own
 * `ontologyProperty`, else the node config's for the target's graph, else
 * the edge into the node's (each direction on its own; an edge has no
 * inverse). Targets' graphs come from `resourceRegistry` if given, then the
 * resource's own `__cache`, then a node config that allows one graph only.
 */
export function resourceLinks(
  resource: object | string,
  graphId: string,
  resourceRegistry?: any,
): ResourceLink[] {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  const resourceJson = typeof resource === 'string' ? resource : JSON.stringify(resource);
  return module.resourceLinks(resourceJson, graphId, resourceRegistry ?? createResourceRegistry());
}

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
export function treeToTiles(
  treeJson: string, graphId: string, resourceId?: string | null, idKey?: string | null,
  fromCamel?: boolean | null, strict?: boolean | null, randomIds?: boolean | null,
  scopes?: string | null, tileNamespace?: string | null,
): any {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.treeToTiles(
    treeJson, graphId, resourceId, idKey, fromCamel, strict, randomIds, scopes, tileNamespace,
  );
}

export function batchTreesToTiles(
  treesJson: string, graphId: string, idKeys?: string[] | null,
  fromCamel?: boolean | null, strict?: boolean | null, randomIds?: boolean | null,
  resolveMarkers?: boolean | null, scopes?: string | null, skipExtensions?: boolean | null,
  tileNamespace?: string | null,
): any {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.batchTreesToTiles(
    treesJson, graphId, idKeys, fromCamel, strict, randomIds, resolveMarkers, scopes, skipExtensions,
    tileNamespace,
  );
}

export function mergeResources(resourcesJson: string): any {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.mergeResources(resourcesJson);
}

export function batchMergeResources(batchesJson: string, recomputeDescriptors?: boolean, strict?: boolean): any {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.batchMergeResources(batchesJson, recomputeDescriptors, strict);
}

/**
 * Whether two nodes (StaticNodes or plain, possibly partial, objects) are the
 * same apart from their ids, by core on either backend: `"same"`,
 * `"same_ids_partial"`, `"nodeid_conflict"`, `"nodegroup_id_conflict"`,
 * `"graph_id_conflict"` or `"different"`.
 */
export function compareNodes(a: any, b: any): string {
  if (_backend === 'napi') {
    return getNapiModule().compareNodes(a, b);
  }
  return getWasmModule().StaticNode.compare(a, b);
}

/**
 * Parse a business_data JSON string into resources held in Rust, by core on
 * either backend (the ResourceHandle).
 */
export function parseStaticResources(jsonText: string): any[] {
  if (_backend === 'napi') {
    return getNapiModule().resourcesFromBusinessDataJson(jsonText);
  }
  return getWasmModule().ResourceHandle.fromBusinessDataJsonString(jsonText);
}

// ============================================================================
// Label resolution utilities
// ============================================================================

/**
 * Build a mapping from node alias to collection ID based on graph definition.
 * Backend-aware: calls WASM or NAPI implementation.
 */
export function buildAliasToCollectionMap(
  graphJson: string,
  resolvableDatatypes: string[],
  configKeys: string[]
): Record<string, string> {
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
    return napi.buildAliasToCollectionMap(graphJson, resolvableDatatypes, configKeys);
  }
  const mod = getWasmModule();
  // WASM returns a Map
  const result = mod.buildAliasToCollectionMap(graphJson, resolvableDatatypes, configKeys);
  if (result instanceof Map) return Object.fromEntries(result);
  return result;
}

/**
 * Scan a JSON tree to find which collections are needed for resolution.
 * Backend-aware: calls WASM or NAPI implementation.
 */
export function findNeededCollections(
  treeJson: string,
  aliasToCollection: Record<string, string>
): string[] {
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
    return napi.findNeededCollections(treeJson, aliasToCollection);
  }
  const mod = getWasmModule();
  return mod.findNeededCollections(treeJson, aliasToCollection);
}

/**
 * The collections a tree's values are looked up in, against registered graph
 * `graphId` (extension datatypes included), sorted: core's, on either backend.
 */
export function collectionsForTree(treeJson: string, graphId: string): string[] {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.collectionsForTree(treeJson, graphId);
}

/** Whether core's global RDM cache, which tree to tiles reads, holds a collection. */
export function globalRdmHasCollection(collectionId: string): boolean {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.globalRdmHasCollection(collectionId);
}

/**
 * Add collections in Alizarin's collection JSON (one or an array, as core's
 * SkosCollection reads it) to core's global RDM cache: their ids.
 */
export function addToGlobalRdmCacheFromSkosJson(json: string): string[] {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.addToGlobalRdmCacheFromSkosJson(json);
}

/**
 * Check if a string is a valid UUID.
 * Backend-aware: calls WASM or NAPI implementation.
 */
export function isValidUuid(s: string): boolean {
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
    return napi.isValidUuid(s);
  }
  const mod = getWasmModule();
  return mod.isValidUuid(s);
}

/**
 * Set the global RDM namespace (UUID or http(s) URL) for deterministic IDs;
 * the string itself is the base URI for SKOS collections read from XML.
 * Backend-aware: calls WASM or NAPI implementation.
 */
export function setRdmNamespace(namespace: string): void {
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
    napi.setRdmNamespace(namespace);
    return;
  }
  getWasmModule().setRdmNamespace(namespace);
}

/**
 * The string the global RDM namespace was set from, or null if not set.
 * Backend-aware: calls WASM or NAPI implementation.
 */
export function getRdmNamespaceRaw(): string | null {
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
    return napi.getRdmNamespaceRaw();
  }
  return getWasmModule().getRdmNamespaceRaw();
}

/**
 * One resource's JSON (a StaticResource, or flat `{resourceinstanceid,
 * graph_id, tiles}`) as a node tree, against the registered graph the
 * resource names (registered when a `ResourceModelWrapper` is made for it, or
 * with `registerGraph`). Core does the work, on either backend.
 */
export function tilesToTree(resourceJson: string): any {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.tilesToTree(resourceJson);
}

/**
 * One resource's JSON as a card tree (`{resourceinstance, cards}`), as for
 * `tilesToTree`.
 */
export function cardsToTree(resourceJson: string): any {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.cardsToTree(resourceJson);
}

/**
 * Each resource of a JSON array as a node tree, as for `tilesToTree`:
 * `{success, results, count, errors, error_count}`. Strict (the default), the
 * first failure throws.
 */
export function batchTilesToTrees(resourcesJson: string, strict?: boolean | null): any {
  const module = _backend === 'napi' ? getNapiModule() : getWasmModule();
  return module.batchTilesToTrees(resourcesJson, strict);
}

/**
 * Get the default resolvable datatypes.
 * Backend-aware: calls WASM or NAPI implementation.
 */
export function getDefaultResolvableDatatypes(): string[] {
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
    return napi.getDefaultResolvableDatatypes();
  }
  const mod = getWasmModule();
  return mod.getDefaultResolvableDatatypes();
}

/**
 * Get the default config keys for collection IDs.
 * Backend-aware: calls WASM or NAPI implementation.
 */
export function getDefaultConfigKeys(): string[] {
  if (_backend === 'napi') {
    const napi = getNapiModule();
    if (!napi) throw new Error('NAPI backend selected but @alizarin/napi not available');
    return napi.getDefaultConfigKeys();
  }
  const mod = getWasmModule();
  return mod.getDefaultConfigKeys();
}

// ============================================================================
// Auto-detection
// ============================================================================

// ============================================================================
// Memory diagnostics
// ============================================================================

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
 * For WASM backend: the module's linear memory, its size now (in a browser
 * too). It only grows: memory Rust frees is reused, never returned, so watch
 * whether it levels off rather than whether it falls.
 * For NAPI backend: native Rust memory is estimated as RSS minus JS heap.
 *
 * Pass a registry (staticStore.registry) to include Rust-side registry breakdown stats.
 *
 * (Node's process.memoryUsage().arrayBuffers does not count WASM linear
 * memory, so it is not used for it.)
 */
export function getMemoryUsage(registry?: any): MemoryUsage {
  let jsHeapUsed = 0;
  let jsHeapTotal = 0;
  let rss = 0;
  let wasmMemory = 0;

  // V8 heap stats (Node.js)
  if (typeof process !== 'undefined' && process.memoryUsage) {
    const mem = process.memoryUsage();
    jsHeapUsed = mem.heapUsed;
    jsHeapTotal = mem.heapTotal;
    rss = mem.rss;
  }
  if (_backend === 'wasm' && _wasmMemory) {
    wasmMemory = _wasmMemory.buffer.byteLength;
  }

  const nativeEstimate = Math.max(0, rss - jsHeapTotal - wasmMemory);

  let registryStats: RegistryStats | undefined;
  if (registry && typeof registry.memoryStats === 'function') {
    try {
      registryStats = registry.memoryStats();
    } catch { /* ignore */ }
  }

  return {
    backend: _backend,
    jsHeapUsed,
    jsHeapTotal,
    wasmMemory,
    rss,
    nativeEstimate,
    registry: registryStats,
  };
}

/**
 * Format memory usage as a compact human-readable string.
 * Pass a registry (staticStore.registry) to include registry breakdown.
 */
export function formatMemoryUsage(memOrRegistry?: MemoryUsage | any): string {
  let mem: MemoryUsage;
  if (!memOrRegistry) {
    mem = getMemoryUsage();
  } else if (memOrRegistry.backend) {
    mem = memOrRegistry as MemoryUsage;
  } else {
    // Assume it's a registry object — call getMemoryUsage with it
    mem = getMemoryUsage(memOrRegistry);
  }
  const mb = (bytes: number) => (bytes / 1024 / 1024).toFixed(0);
  let base: string;
  if (mem.backend === 'wasm') {
    base = `[mem] JS heap: ${mb(mem.jsHeapUsed)}/${mb(mem.jsHeapTotal)}MB | WASM: ${mb(mem.wasmMemory)}MB | RSS: ${mb(mem.rss)}MB`;
  } else {
    base = `[mem] JS heap: ${mb(mem.jsHeapUsed)}/${mb(mem.jsHeapTotal)}MB | native(est): ${mb(mem.nativeEstimate)}MB | RSS: ${mb(mem.rss)}MB`;
  }
  if (mem.registry) {
    const r = mem.registry;
    base += ` | registry: ${r.total} entries (${r.full_count} full, ${r.summary_count} summaries, ${r.total_tiles} tiles)`;
    if (r.tile_bytes_est > 0 || r.cache_bytes_est > 0) {
      base += ` | data est: tiles ~${mb(r.tile_bytes_est)}MB, __cache ~${mb(r.cache_bytes_est)}MB (${r.cache_entries} resources)`;
    }
  }
  return base;
}

/**
 * Auto-detect the best backend for the current environment.
 * Prefers NAPI in Node.js when available, falls back to WASM.
 */
export function autoDetectBackend(): BackendType {
  // Check environment variable override
  if (typeof process !== 'undefined' && process.env?.ALIZARIN_BACKEND) {
    const env = process.env.ALIZARIN_BACKEND.toLowerCase();
    if (env === 'napi' || env === 'wasm') return env as BackendType;
  }

  // In Node.js, try NAPI first
  if (typeof process !== 'undefined' && process.versions?.node) {
    const napi = getNapiModule();
    if (napi) return 'napi';
  }

  return 'wasm';
}
