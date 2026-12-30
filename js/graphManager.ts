import { GraphResult, archesClient, ArchesClient, ArchesClientRemote } from './client';
import { staticStore, StaticStore } from './staticStore';
import { CardComponent, Widget } from './cards';
import {
  StaticCollection,
} from "./static-types";
import { GraphMeta, Node, Nodegroup, ResourceDescriptors, TranslatableString } from "./static/wrappers";
import type { Edge, ResourceSummary } from "./static/wrappers";
import type {
  StaticGraphMeta as StaticGraphMetaJson,
  StaticNode as StaticNodeJson,
  StaticNodegroup as StaticNodegroupJson,
  StaticTile as StaticTileJson,
} from "./static/data";
import { Graph, Resource, deepFreeze, plain } from "./static/handles";
import type { Tile } from "./static/handles";

/** A backend's map (a `Map`, or an object on NAPI) of native values, as
 *  wrappers over core's JSON, frozen. */
function wrapEntries<J, W>(
  raw: Map<string, unknown> | Record<string, unknown>,
  wrap: (json: J) => W,
): Map<string, W> {
  const entries = raw instanceof Map ? [...raw.entries()] : Object.entries(raw);
  return new Map(entries.map(([key, value]): [string, W] => [key, wrap(deepFreeze(plain(value)) as J)]));
}
import { PseudoValue, wrapRustPseudo } from "./pseudos.ts";
import {
  createInstanceWrapperForResource,
  createInstanceWrapperForModel,
  createResourceModelWrapper,
  createResourceModelWrapperForRegisteredGraph,
  createWKRM,
  createStaticResourceFromSummary,
  applyGraphMutations,
  getBackend,
  getGraphMeta,
  registerLayeredGraph,
  releaseModel,
  loadTilesFromResource,
  safeStringify,
} from "./backend";
import { ResourceInstanceViewModel, viewContext, SemanticViewModel, NodeViewModel } from "./viewModels.ts";
import { RootCardViewModel } from "./cardViewModels";
import { GetMeta, ValueCacheTables, IRIVM, IPseudo, IInstanceWrapper, IViewModel, IModelWrapperBackend, IWKRM, ResourceInstanceViewModelConstructor, PermissionValue } from "./interfaces";
import { nodeConfigManager } from "./nodeConfig.ts";
import { AttrPromise } from "./utils";

/**
 * Normalise a model identifier so a display name, slug, alias or PascalCased class
 * name all collapse to the same key: `"NPC"`, `"npc"`, `"Monster Type"` and
 * `"monster-type"` → `"npc"` / `"monstertype"`. Used by `graphManager.get()` so a
 * lookup is not restricted to the exact class name (fix for C7).
 */
export function normalizeModelName(name: string): string {
  return name.toLowerCase().replace(/[^a-z0-9]/g, '');
}

// Import and re-export timing functions from dedicated module (avoids circular imports)
import { recordNativeTiming, printNativeTimings, clearNativeTimings, getNativeTimings, recordWasmTiming, printWasmTimings, clearWasmTimings, getWasmTimings } from './wasmTiming';
export { recordNativeTiming, printNativeTimings, clearNativeTimings, getNativeTimings, recordWasmTiming, printWasmTimings, clearWasmTimings, getWasmTimings };

// Re-export permission types for external use
export type { ConditionalPermission, PermissionValue } from "./interfaces";

class ConfigurationOptions {
  graphs: Array<string> | null | boolean = null;
  eagerLoadGraphs: boolean = false;
  defaultAllowAllNodegroups: boolean = false;
}

/** `initialize`'s options: `defaultAllowAllNodegroups` is required, since a
 *  model's unlisted nodegroups follow it (false: denied, values read null). */
type InitializeOptions = Partial<ConfigurationOptions> & { defaultAllowAllNodegroups: boolean };

export class ResourceInstanceWrapper<RIVM extends IRIVM<RIVM>> implements IInstanceWrapper<RIVM> {
  wkri: RIVM;
  model: ResourceModelWrapper<RIVM>;
  handle: any; // WASMResourceInstanceWrapper or NapiResourceInstanceWrapper
  resource?: Resource;

  // Local cache for wrapped pseudo values (replaces ValueList)
  private _pseudoCache: Map<string, any> = new Map();
  /** This resource's value cache (`__cache`): see `getValueCache`. */
  cache: ValueCacheTables | undefined;
  scopes?: string[];
  private tilesLoaded: boolean = false;
  private pruneTiles: boolean = true;
  private released: boolean = false;

  constructor(
    wkri: RIVM,
    model: ResourceModelWrapper<RIVM>,
    resource: Resource | null | false, // False to disable dynamic resource-loading
    pruneTiles: boolean = true,
    lazy: boolean = false,
    assumeTilesComprehensiveForNodegroup: boolean = true
  ) {
    const constructorStart = performance.now();
    this.wkri = wkri;
    this.model = model;
    this.pruneTiles = pruneTiles;
    if (resource && !(resource instanceof Resource)) {
      throw TypeError('A resource instance wrapper takes a Resource (a registry\'s getFull, or Resource.create), not a resource handle or JSON');
    }

    // Initialize wrapper for tile management (WASM or NAPI depending on backend),
    // reading through this model's own core model (its permissions and prunes).
    let t0 = performance.now();
    if (resource) {
      this.handle = createInstanceWrapperForResource(resource.handle, this.model.staticStore.registry.handle, model.modelId);
      this.resource = resource;
      recordNativeTiming("createInstanceWrapperForResource", performance.now() - t0);
    } else {
      this.handle = createInstanceWrapperForModel(model.modelId, wkri.id);
      recordNativeTiming("createInstanceWrapperForModel", performance.now() - t0);
    }

    this._pseudoCache = new Map();
    // Core's caches on the resource (related resources' summaries, scopes).
    this.cache = resource ? resource.handle.__cache : undefined;
    this.scopes = resource ? resource.handle.__scopes : undefined;

    // Set lazy mode (NAPI instance wrapper manages tiles internally)
    if (typeof this.handle.setLazy === 'function') {
      t0 = performance.now();
      this.handle.setLazy(lazy);
      recordNativeTiming("setLazy", performance.now() - t0);
    }

    // Set up tile loader callback
    if (resource && typeof this.handle.setTileLoader === 'function') {
      // Create a tile loader that loads from staticStore API
      const resourceId = resource.resourceInstance.resourceInstanceId;
      // Only the store, never `this`: the backend wrapper keeps the loader,
      // so a loader reaching this wrapper (and so the backend wrapper) is a
      // cycle through Rust that GC can't see, and no instance is ever freed.
      const store = this.model.staticStore;
      t0 = performance.now();
      this.handle.setTileLoader(async (nodegroupId: string) => {
        // If nodegroupId is null/undefined, load all tiles
        // Otherwise load tiles for specific nodegroup. The backend takes
        // the tiles' handles.
        const tiles = await store.loadTiles(resourceId, nodegroupId);
        return tiles.map((tile) => tile.handle);
      });
      recordNativeTiming("setTileLoader", performance.now() - t0);
    }

    // Load tiles into Rust if we have any - regardless of lazy mode,
    // if tiles are already present we should use them
    let tilesLoaded = false;
    if (typeof this.handle.tilesLoaded === 'function') {
      t0 = performance.now();
      tilesLoaded = this.handle.tilesLoaded();
      recordNativeTiming("tilesLoaded (constructor)", performance.now() - t0);
    }

    // Use loadTilesFromResource to avoid expensive tiles getter (which creates N WASM wrappers)
    if (!tilesLoaded && resource && resource.tilesLoaded && typeof this.handle.loadTilesFromResource === 'function') {
      t0 = performance.now();
      loadTilesFromResource(this.handle, resource.handle, assumeTilesComprehensiveForNodegroup);
      recordNativeTiming("loadTilesFromResource", performance.now() - t0);
    }

    if (pruneTiles && resource) {
      t0 = performance.now();
      this.pruneResourceTiles();
      recordNativeTiming("pruneResourceTiles", performance.now() - t0);
    }
    recordNativeTiming("constructor total", performance.now() - constructorStart);
  }

  async ensureTilesLoaded(): Promise<void> {
    if (!this.handle.tilesLoaded()) {
      // Use in-memory resource if available (avoids registry/disk lookup)
      if (this.resource && this.resource.handle.tiles?.length > 0) {
        loadTilesFromResource(this.handle, this.resource.handle, true);
        return;
      }

      // If a tile loader callback is set, use ONLY that — no HTTP fallback.
      // This prevents silent degradation from tile source to archesClient.
      const tileLoader = typeof this.handle.getTileLoader === 'function'
        ? this.handle.getTileLoader()
        : null;
      if (tileLoader) {
        const tiles = await tileLoader(null);
        if (tiles && tiles.length > 0) {
          this.handle.appendTiles(tiles);
        }
        return;
      }

      // No tile loader — fetch from staticStore registry via archesClient
      const resourceId = this.handle.getResourceId();
      const fullResource = await this.model.staticStore.ensureFullResource(resourceId);
      if (fullResource && fullResource.tilesLoaded) {
        loadTilesFromResource(this.handle, fullResource.handle, true);
      }
    }
  }

  /**
   * Fetch one nodegroup's tiles (all of them when null) and merge them,
   * marking exactly that nodegroup loaded, even if it has none: so lazy
   * lookups fetch each nodegroup once and never read an unfetched one as
   * empty. Uses the tile loader when one is set, else the static store, on
   * either backend.
   */
  async fetchNodegroupTiles(nodegroupId: string | null): Promise<void> {
    const tileLoader = typeof this.handle.getTileLoader === 'function'
      ? this.handle.getTileLoader()
      : null;
    let tiles;
    if (tileLoader) {
      tiles = await tileLoader(nodegroupId);
    } else {
      const resourceId = this.handle.getResourceId();
      if (!resourceId) {
        return;
      }
      tiles = (await this.model.staticStore.loadTiles(resourceId, nodegroupId)).map((tile) => tile.handle);
    }
    this.handle.appendFetchedTiles(tiles ?? [], nodegroupId);
  }

  /**
   * Fetch every nodegroup a lazy lookup listed (`nodegroupsToFetch`,
   * `getMissingNodegroupsForChildren`, or a `TILES_NOT_LOADED:a,b` error):
   * from the compiled-in tile source first, where the backend has one, and the
   * rest through fetchNodegroupTiles. The same on either backend, as Python's
   * `fetch_nodegroups` is.
   */
  async fetchNodegroups(nodegroupIds: string[]): Promise<void> {
    if (nodegroupIds.length === 0) {
      return;
    }
    const remaining: string[] = this.handle.fetchFromTileSource(nodegroupIds);
    for (const nodegroupId of remaining) {
      await this.fetchNodegroupTiles(nodegroupId);
    }
  }

  // =========================================================================
  // Editing: assignment records edits; $commit() applies them through core
  // =========================================================================

  /** Edits recorded since the last commit, as core's `applyEdits` takes them. */
  private _pendingEdits: any[] = [];
  /** What reads see until the commit: assigned values and edited lists. */
  private _pendingValues: Map<string, any> = new Map();

  private static _pendingKey(tileId: string | null | undefined, alias: string): string {
    return `${tileId ?? ''}/${alias}`;
  }

  /**
   * Record `value` for child `key` of semantic `node` (null: the root) within
   * `tile` (null at the root) as a pending edit. The checks that need only the
   * graph (an unknown or derived node, a semantic node, a multi-valued one, an
   * unloaded nodegroup) throw now; coercion happens at commit. As Python's
   * `ResourceInstanceWrapper.assign`.
   */
  assign(tile: Tile | null, node: Node | null, key: string, value: any): void {
    node = node ?? this.model.getRootNode();
    const child = this.model.getChildNodes(node.nodeId).get(key);
    if (!child) {
      throw Error(`${node.alias} has no child ${key}`);
    }
    const nodegroupId = child.nodegroupId;
    if (tile && tile.nodegroupId === nodegroupId) {
      this.recordEdit({ op: 'set', tile: tile.tileId, alias: key, value });
    } else {
      const nodegroup = nodegroupId ? this.model.getNodegroupObjects().get(nodegroupId) : undefined;
      if (nodegroup?.cardinality === 'n') {
        throw Error(`${key} is multi-valued: push to its list, or set values on one of its items`);
      }
      this.recordEdit({ op: 'set', parent: tile?.tileId ?? null, alias: key, value });
    }
    this._pendingValues.set(ResourceInstanceWrapper._pendingKey(tile?.tileId, key), value);
  }

  /** The value `key` was given under `tileId` since the last commit, if any. */
  pendingValue(tileId: string | null | undefined, key: string): { value: any } | undefined {
    const pendingKey = ResourceInstanceWrapper._pendingKey(tileId, key);
    return this._pendingValues.has(pendingKey)
      ? { value: this._pendingValues.get(pendingKey) }
      : undefined;
  }

  /** Make reads of `key` under `tileId` see `value` (an edited list) until the commit. */
  setPendingValue(tileId: string | null | undefined, key: string, value: any): void {
    this._pendingValues.set(ResourceInstanceWrapper._pendingKey(tileId, key), value);
  }

  /**
   * Record one edit (`{op: "set" | "add" | "remove", ...}`), checking each
   * node it gives a value against the graph first. Returns its index, which
   * later edits can name as `{ref: index}`.
   */
  recordEdit(op: any): number {
    const aliases = op.op === 'set' ? [op.alias] : op.op === 'add' ? Object.keys(op.values ?? {}) : [];
    for (const alias of aliases) {
      this.handle.checkEditable(alias);
    }
    this._pendingEdits.push(op);
    return this._pendingEdits.length - 1;
  }

  /** Whether there are edits not yet committed. */
  hasPendingEdits(): boolean {
    return this._pendingEdits.length > 0;
  }

  /**
   * Apply every pending edit through core, all or nothing: values coerced,
   * stored Derive functions rerun for what changed. Returns the tiles to write
   * and the ids to delete; persisting them is the caller's. Pending edits are
   * dropped either way, so a failure leaves the resource as it was.
   */
  commitEdits(): { upserted: StaticTileJson[]; removed: string[] } {
    const ops = this._pendingEdits;
    this.discardEdits();
    if (ops.length === 0) {
      return { upserted: [], removed: [] };
    }
    return this.handle.applyEdits(ops);
  }

  /** Drop every pending edit; reads see the resource as committed. */
  discardEdits(): void {
    this._pendingEdits = [];
    this._pendingValues = new Map();
    this._pseudoCache = new Map();
  }

  pruneResourceTiles(): undefined {
    this.handle.pruneResourceTiles();
  }

  // Direct Rust delegation methods (replaces ValueList)

  /**
   * Retrieve pseudo value by alias - queries Rust's pseudo_cache
   * Replaces ValueList.retrieve
   */
  async retrievePseudo(key: string, dflt: any = null, raiseError: boolean = false): Promise<Array<IPseudo> | null> {
    // Check local cache first (for wrapped values)
    let result: any = this._pseudoCache.get(key);
    if (result instanceof Promise) {
      result = await result;
    }
    if (Array.isArray(result) && result.length > 0) {
      return result;
    }

    // Query Rust's pseudo_cache
    const rustValue = this.handle.getCachedPseudo(key);

    if (rustValue) {
      // Wrap the Rust value and cache locally
      const wrappedValue = wrapRustPseudo(rustValue, this.wkri, this.model);
      // Store as array for consistency
      const wrappedArray = [wrappedValue];
      this._pseudoCache.set(key, wrappedArray);
      return wrappedArray;
    }

    // Not found in cache
    if (raiseError) {
      throw Error(`Unset key ${key}`);
    }
    return dflt;
  }

  async hasPseudo(key: string): Promise<boolean> {
    const value = await this.retrievePseudo(key, null, false);
    return value !== null && value !== undefined;
  }

  setPseudo(key: string, value: any): void {
    this._pseudoCache.set(key, value);
  }

  async setDefaultPseudo(key: string, value: any): Promise<any> {
    const existingValue = await this.retrievePseudo(key, null, false);
    if (existingValue !== null) {
      return existingValue;
    }
    // Value not found, set the default
    this._pseudoCache.set(key, value);
    return value;
  }

  async loadNodes(aliases: Array<string>): Promise<void> {
    for (const key of aliases) {
      await this.retrievePseudo(key);
    }
  }

  getName(update: boolean = false): string {
    // Always ensure descriptors are computed (getDescriptors(false) computes if cache is empty)
    this.getDescriptors(update);
    return this.handle.getName();
  }

  /** The resource's descriptors (built from its tiles if `update` or none
   *  are cached), each name, description and map popup a `DescriptorString`
   *  in the current language. */
  getDescriptors(update: boolean = false): ResourceDescriptors {
    return new ResourceDescriptors(this.handle.getDescriptors(update));
  }

  getValuesAtPath(path: string, filterTileId?: string) {
    const rustValue = this.handle.getValuesAtPath(path, filterTileId);
    return wrapRustPseudo(rustValue, this.wkri, this.model);
  }

  /**
   * Resolve a dot-separated path and return ViewModels, loading tiles lazily if needed.
   *
   * Unlike getValuesAtPath (sync, requires tiles pre-loaded), this is async and
   * will load only the target nodegroup's tiles on demand via staticStore.
   *
   * Returns a single IViewModel for single-cardinality nodes, or a PseudoList
   * (iterable of AttrPromise<IViewModel>) for multi-cardinality nodes.
   */
  async getViewModelsAtPath(path: string, filterTileId?: string): Promise<IViewModel | IPseudo | null> {
    // Step 1: Resolve path to nodegroup (no tiles needed — only uses graph model)
    const pathInfo = this.handle.resolvePath(path);
    const { nodegroupId } = pathInfo;

    // Step 2: Ensure tiles for target nodegroup are loaded, with the sources
    // of an on-load derived target
    if (!this.handle.isNodegroupLoaded(nodegroupId)) {
      if (!this.handle.getResourceId()) {
        return null;
      }
      const toFetch: string[] = this.handle.nodegroupsToFetch(nodegroupId);
      await this.fetchNodegroups(toFetch.length ? toFetch : [nodegroupId]);
    }

    // Step 3: getValuesAtPath will find tiles for this nodegroup
    const pseudo = this.getValuesAtPath(path, filterTileId);
    if (!pseudo) return null;

    // Step 4: Resolve to ViewModels
    return pseudo.getValue();
  }

  allEntries(): MapIterator<[string, Array<IPseudo> | false | null]> {
    return this._pseudoCache.entries()
  }

  private _traversalMode: 'node' | 'card' = 'node';

  /**
   * How the resource's view models are reached: 'node' (the default) by its
   * node tree, 'card' by its cards (a RootCardViewModel). As Python's.
   */
  get traversalMode(): 'node' | 'card' {
    return this._traversalMode;
  }

  set traversalMode(mode: 'node' | 'card') {
    if (mode !== 'node' && mode !== 'card') {
      throw Error(`traversalMode must be 'node' or 'card', got '${mode}'`);
    }
    this._traversalMode = mode;
  }

  async getRootViewModel(): Promise<SemanticViewModel | RootCardViewModel> {
    if (this._traversalMode === 'card') {
      // Every card's nodegroup loaded first (card traversal reads them all).
      const unloaded = this.model.getNodegroupIds().filter((id) => !this.handle.isNodegroupLoaded(id));
      if (unloaded.length && this.handle.getResourceId()) {
        await this.fetchNodegroups(unloaded);
      }
      return new RootCardViewModel(this, this.handle.serializeRootCards() ?? []);
    }
    const root = await this.getRoot();
    let value: IViewModel | null = null;
    if (root) {
      const rootValue = await root.getValue();
      if (!Array.isArray(rootValue)) {
        value = rootValue;
      }
    }
    if (!value || !(value instanceof SemanticViewModel)) {
      throw Error(`Tried to get root on ${this.model.wkrm.modelClassName}, which has no root`);
    }
    return value;
  }

  getOrmAttribute(key: string): AttrPromise<IViewModel> {
    let promise: Promise<void>;
    if (this.resource === null) {
      //promise = this.model.findStatic(this.wkri.id).then(resource => {
      //  this.resource = resource;
      //}).then(() => this.populate(true));
    } else {
      promise = new Promise((resolve) => { resolve(); });
    }

    // TODO remapping
    return new AttrPromise(resolve => {
      return promise.then(() => this.getRootViewModel()).then(root => resolve(root[key]));
    });
  }

  async getRoot(): Promise<IPseudo | undefined> {
    const node = this.model.getRootNode();
    if (!node) {
      return undefined;
    }

    const alias = node.alias;
    if (!(typeof alias == 'string')) {
      throw Error(`Alias missing for node ${node.nodeId}`);
    }

    // Try to get root pseudo directly from cache (returns WasmPseudoValue, not list)
    const rootPseudo = this.handle.getRootPseudo();
    if (rootPseudo) {
      // Wrap as PseudoValue directly (not via wrapRustPseudo which creates lists)
      return PseudoValue.fromWasm(rootPseudo, this.wkri);
    }

    // Not in cache - create a new pseudo value for empty resource
    const rustValue = this.handle.makePseudoValue(
      alias,
      null,  // tile_id
      true,  // is_permitted
      false  // is_single
    );
    const value = wrapRustPseudo(rustValue, this.wkri, this.model);
    return value;
  }

  setOrmAttribute(key: string, value: any) {
    // TODO remapping
    return this.getRootViewModel().then((root) => {
      if (root) {
        root[key] = value;
      } else {
        throw Error(`Tried to set ${key} on ${self}, which has no root`);
      }
    });
  }

  /**
   * Populate all nodegroups for a resource
   * Uses Rust implementation via WASM - Rust caches all values internally
   */
  async populate(lazy: boolean): Promise<void> {
    const populateStart = performance.now();
    const nodegroupObjs = this.model.getNodegroupObjects();
    const rootNode = this.model.getRootNode();

    if (rootNode.alias === null) {
      throw Error("Cannot populate a model with no proper root node");
    }

    try {
      if (!lazy) {
        // Ensure tiles are loaded in Rust if we need them for non-lazy population.
        // Use tilesLoaded() to check Rust state, not this.resource.tiles (JS state).
        let t0 = performance.now();
        const loaded = this.handle.tilesLoaded();
        recordNativeTiming("tilesLoaded (populate)", performance.now() - t0);
        if (!loaded) {
          t0 = performance.now();
          await this.ensureTilesLoaded();
          recordNativeTiming("ensureTilesLoaded", performance.now() - t0);
        }
      }

      // Get all nodegroup IDs
      const nodegroupIds = [...nodegroupObjs.keys()];

      // Call Rust implementation - Rust stores values in its pseudo_cache
      // Permissions are read directly from the model in Rust (set via setPermittedNodegroups)
      const t0 = performance.now();
      const result = this.handle.populate(
        lazy,
        nodegroupIds,
        rootNode.alias
      );
      recordNativeTiming("populate", performance.now() - t0);

      // Initialize allNodegroups from Rust result
      const allNodegroups: Map<string, boolean> = new Map();
      const updatedNodegroups = result.allNodegroupsMap;
      // On WASM the result holds a copy of the pseudo cache on the WASM heap,
      // which GC can't see: free it now, or a bulk load runs out of memory
      // before the finalizers catch up. NAPI's is plain data.
      result.free?.();
      if (updatedNodegroups instanceof Map) {
        for (const [key, value] of updatedNodegroups.entries()) {
          if (typeof value === 'boolean') {
            allNodegroups.set(key, value);
          }
        }
      } else {
        for (const [key, value] of Object.entries(updatedNodegroups)) {
          if (typeof value === 'boolean') {
            allNodegroups.set(key, value as boolean);
          }
        }
      }

      // Clear local cache - Rust is now the source of truth
      this._pseudoCache = new Map();

      recordNativeTiming("populate total", performance.now() - populateStart);
    } catch (error) {
      const resourceId = this.handle.getResourceId?.() || 'unknown';
      console.error(`[populate] Rust implementation failed for resource ${resourceId}:`, error);
      throw new Error(`populate failed for resource ${resourceId}: ${error}`);
    }
  }

  /**
   * This resource's value cache (`__cache`): with `build`, built afresh (see
   * `buildValueCache`), otherwise as it was loaded.
   */
  async getValueCache(build: boolean = true, getMeta: GetMeta = undefined): Promise<ValueCacheTables | undefined> {
    if (build) {
      this.cache = await this.buildValueCache(getMeta);
    }
    return this.cache;
  }

  /**
   * Build this resource's value cache in core, from all its tiles, over the
   * cache it had: related resources from the store, concepts from the RDM,
   * extensions' entries from their handlers, each kept once. Related
   * resources the store doesn't know are loaded, if it can load them, and
   * the cache built again once. `getMeta` gives each related resource its
   * `meta`. Warnings (an extension failing for a value) are logged.
   */
  async buildValueCache(getMeta: GetMeta): Promise<ValueCacheTables> {
    await this.ensureTilesLoaded();
    const store = this.model.staticStore;
    const build = () => this.handle.valueCache(store.registry.handle, this.cache ?? null) as {
      cache: ValueCacheTables;
      unknownReferences: { referenced_id: string }[];
      warnings: string[];
    };
    let built = build();
    const unknown = [...new Set(built.unknownReferences.map((reference) => reference.referenced_id))];
    if (unknown.length > 0 && store.archesClient) {
      await Promise.all(unknown.map((id) => store.getMeta(id, false).catch(() => null)));
      built = build();
    }
    for (const warning of built.warnings) {
      console.warn(warning);
    }
    if (getMeta) {
      for (const entry of Object.values(built.cache.resources)) {
        const meta = await getMeta(entry);
        if (meta) {
          entry.meta = meta;
        }
      }
    }
    return built.cache;
  }

  /**
   * Release the memory this wrapper holds in the backend (its tiles,
   * indices and pseudo cache), and on WASM the backend's wrapper itself,
   * now rather than when collected; the instance isn't usable afterwards.
   * On WASM it lives in the module's memory, which the JS collector doesn't
   * count, so a job building instances in a loop can run out of memory
   * before one is collected: release each once done
   * (`instance.$.release()`), before freeing its `Resource` (the caller's,
   * which this doesn't free). Releasing twice is a no-op.
   */
  release(): void {
    if (this.released) return;
    this.released = true;
    // Clear JS-side caches
    this._pseudoCache.clear();
    this.cache = undefined;
    this.scopes = undefined;

    // Release the backend's memory, then (WASM) the wrapper itself.
    this.handle.release();
    this.handle.free?.();

    // Clear resource reference to allow GC
    this.resource = undefined;
  }
}

/** A core graph mutation, e.g. `{ AddNode: {...} }` (core's `GraphMutation`). */
type GraphMutation = { [kind: string]: unknown };

/** Per-node flags, as core's `NodeOptions` takes them. */
type NodeOptions = {
  exportable?: boolean,
  fieldname?: string,
  hascustomalias?: boolean;
  is_collector?: boolean;
  isrequired?: boolean;
  issearchable?: boolean;
  istopnode?: boolean;
  sortorder?: number;
};

/** A core mutation of `kind` (`AddNode`, `AddCard`, …) with its params. */
function mutation(kind: string, params: object): GraphMutation {
  return { [kind]: params };
}

/** A `Graph`'s handle, for a backend call; anything else (a bare handle, as
 *  before the wrappers) is refused by name. */
function graphHandle(graph: Graph, where: string): unknown {
  if (!(graph instanceof Graph)) {
    throw TypeError(`${where} takes a Graph (Graph.fromJson, or a client's getGraph), not a graph handle or JSON`);
  }
  return graph.handle;
}

/** A plain or translatable string, as core reads a translatable string. */
function translatable(value: string | TranslatableString): unknown {
  return typeof value === 'string' ? value : value.toJSON();
}

/**
 * Fluent builder for graph schema changes. It records core graph mutations
 * and `apply()` runs them in core, so the same mutations give the same graph,
 * ids included, on WASM, NAPI and Python (whose GraphMutator is the same).
 * Cards and widgets for new nodes are created by core when `autocreateCard`.
 */
class GraphMutator {
  baseGraph: Graph;
  mutations: GraphMutation[];

  autocreateCard: boolean;

  constructor(baseGraph: Graph, options: {
    autocreateCard?: boolean
  } = {}) {
    this.baseGraph = baseGraph;
    this.mutations = [];
    this.autocreateCard = options.autocreateCard === undefined || options.autocreateCard;
  }

  addSemanticNode(parentAlias: string | null, alias: string, name: string, cardinality: 'n' | '1', ontologyClass: string | string[], parentProperty: string, description?: string, options: NodeOptions = {}, config?: {[key: string]: any}) {
    return this._addGenericNode(parentAlias, alias, name, cardinality, "semantic", ontologyClass, parentProperty, description, options, config);
  }

  addConceptNode(parentAlias: string | null, alias: string, name: string, collection: StaticCollection, cardinality: 'n' | '1', ontologyClass: string | string[], parentProperty: string, description?: string, options: NodeOptions & {
    is_list?: boolean,
  } = {}, config?: {[key: string]: any}) {
    config = config || {};
    if (collection?.id) {
      config['rdmCollection'] = collection.id
    }
    const { is_list, ...nodeOptions } = options;
    return this._addGenericNode(parentAlias, alias, name, cardinality, is_list ? "concept-list" : "concept", ontologyClass, parentProperty, description, nodeOptions, config);
  }

  addStringNode(parentAlias: string | null, alias: string, name: string, cardinality: 'n' | '1', ontologyClass: string | string[], parentProperty: string, description?: string, options: NodeOptions = {}, config?: {[key: string]: any}) {
    return this._addGenericNode(parentAlias, alias, name, cardinality, "string", ontologyClass, parentProperty, description, options, config);
  }

  addCard(nodegroup: string | Nodegroup, name: string | TranslatableString, component?: CardComponent, options: {
    active?: boolean,
    cssclass?: string | null,
    helpenabled?: boolean,
    helptext?: string | null | TranslatableString,
    helptitle?: string | null | TranslatableString,
    instructions?: string | null | TranslatableString,
    is_editable?: boolean,
    description?: string | null | TranslatableString,
    sortorder?: number | null,
    visible?: boolean
  } = {}, config?: {[key: string]: any}) {
    const optional = (value?: string | null | TranslatableString) => value ? translatable(value) : null;
    this.mutations.push(mutation('AddCard', {
      nodegroup_id: typeof nodegroup === 'string' ? nodegroup : nodegroup.nodegroupId,
      name: translatable(name),
      component_id: component?.id ?? null,
      options: {
        active: options.active ?? null,
        cssclass: options.cssclass ?? null,
        helpenabled: options.helpenabled ?? null,
        helptext: optional(options.helptext),
        helptitle: optional(options.helptitle),
        instructions: optional(options.instructions),
        is_editable: options.is_editable ?? null,
        description: optional(options.description),
        sortorder: options.sortorder ?? null,
        visible: options.visible ?? null,
      },
      config: config ?? null,
    }));
    return this;
  }

  _addGenericNode(parentAlias: string | null, alias: string, name: string, cardinality: 'n' | '1', datatype: string, ontologyClass: string | string[], parentProperty: string, description?: string, options: NodeOptions = {}, config?: {[key: string]: any}) {
    this.mutations.push(mutation('AddNode', {
      parent_alias: parentAlias,
      alias,
      name,
      cardinality,
      datatype,
      ontology_class: ontologyClass,
      parent_property: parentProperty,
      description: description ?? null,
      config: config ?? null,
      options,
    }));
    return this;
  }

  addWidgetToCard(
    nodeId: string,
    widget: Widget,
    name: string,
    config: {[key: string]: any},
    options: {
      sortorder?: number | null,
      visible?: boolean
    } = {}
  ): GraphMutator {
    this.mutations.push(mutation('AddWidgetToCard', {
      node_id: nodeId,
      widget_id: widget.id,
      label: name,
      config,
      sortorder: options.sortorder ?? null,
      visible: options.visible ?? null,
    }));
    return this;
  }

  /** A new graph with the mutations applied, by core; the base graph is untouched. */
  apply(): Graph {
    return Graph.from(applyGraphMutations(graphHandle(this.baseGraph, 'GraphMutator'), JSON.stringify({
      mutations: this.mutations,
      options: {
        autocreate_card: this.autocreateCard,
        autocreate_widget: this.autocreateCard,
      },
    })));
  }
}

/** A backend `ResourceModelWrapper.fromGraphId` built, for the constructor it
 *  calls next to take (synchronously) in place of building one from a graph. */
let backendForNextModel: IModelWrapperBackend | null = null;

/**
 * ResourceModelWrapper — graph schema access with backend delegation.
 *
 * Stores a backend wrapper (_backend) that is either a WASMResourceModelWrapper
 * or NapiResourceModelWrapper, and delegates node/edge/nodegroup/permission
 * operations to it. WKRM metadata is stored locally.
 */
class ResourceModelWrapper<RIVM extends IRIVM<RIVM>> {
  private _backend: IModelWrapperBackend;
  wkrm: IWKRM;
  viewModelClass?: ResourceInstanceViewModelConstructor<RIVM>;
  pruneTiles: boolean = true;
  /** The resource store this model reads from. Injectable so independent layer
   *  stacks each get their own store; defaults to the shared `staticStore`. */
  staticStore: StaticStore = staticStore;

  // The model's nodes and nodegroups, read from the backend once (each read
  // is a copy) and wrapped, frozen: a model's graph changes only through
  // `graph =` and `pruneGraph`, which drop them. Every lookup hands out these
  // same objects.
  private _nodes: Map<string, Node> | null = null;
  private _nodesByAlias: Map<string, Node> | null = null;
  private _rootNodeId: string | null = null;
  private _edges: Map<string, string[]> | null = null;
  private _nodegroups: Map<string, Nodegroup> | null = null;
  // The backend builds a graph afresh on every read: read once, a snapshot
  private _graph: Graph | null = null;

  /** `defaultAllow` is required, as `initialize`'s `defaultAllowAllNodegroups`:
   *  whether nodegroups without a permission rule are readable. */
  constructor(wkrm: IWKRM, graph: Graph, viewModelClass: ResourceInstanceViewModelConstructor<RIVM> | undefined | null, defaultAllow: boolean, store: StaticStore = staticStore) {
    if (typeof defaultAllow !== 'boolean') {
      throw Error(
        'new ResourceModelWrapper(wkrm, graph, viewModelClass, defaultAllow) needs defaultAllow: ' +
        'true (every nodegroup readable) or false (each denied until granted)',
      );
    }
    this.wkrm = wkrm;
    const backend = backendForNextModel;
    backendForNextModel = null;
    this._backend = backend ?? createResourceModelWrapper(wkrm, graphHandle(graph, 'new ResourceModelWrapper'), defaultAllow);
    this.pruneTiles = !defaultAllow;
    this.viewModelClass = viewModelClass ?? undefined;
    this.staticStore = store;
  }

  /** A model of the graph registered under `graphId`, plain or layered
   *  (`graphManager.registerLayeredGraph`), without registering it again; its
   *  WKRM from the graph's metadata (a layered graph's base's). As Python's
   *  `from_graph_id`. A layered model has no one graph: `graph`, and what
   *  reads it (`getEdgeObjects`), throw. */
  static fromGraphId<RIVM extends IRIVM<RIVM>>(
    graphId: string,
    defaultAllow: boolean,
    viewModelClass?: ResourceInstanceViewModelConstructor<RIVM> | null,
    store: StaticStore = staticStore,
  ): ResourceModelWrapper<RIVM> {
    if (typeof defaultAllow !== 'boolean') {
      throw Error(
        'ResourceModelWrapper.fromGraphId(graphId, defaultAllow) needs defaultAllow: ' +
        'true (every nodegroup readable) or false (each denied until granted)',
      );
    }
    const wkrm = createWKRM(getGraphMeta(graphId));
    backendForNextModel = createResourceModelWrapperForRegisteredGraph(graphId, defaultAllow);
    try {
      // The graph argument is unread: the constructor takes the backend.
      return new ResourceModelWrapper<RIVM>(wkrm, undefined as unknown as Graph, viewModelClass, defaultAllow, store);
    } finally {
      backendForNextModel = null;
    }
  }

  // =========================================================================
  // Backend-delegated properties
  // =========================================================================

  /** The model's graph, as its backend holds it (pruned, if pruned). */
  get graph(): Graph {
    if (!this._graph) {
      this._graph = Graph.from(this._backend.graph);
    }
    return this._graph;
  }

  set graph(g: Graph) {
    graphHandle(g, 'ResourceModelWrapper.graph =');
    this._backend.graph = safeStringify(g.toJSON());
    this._clearCaches();
    // Its nodes' configs, a new node's included.
    nodeConfigManager.loadFromGraph(g);
  }

  get nodes(): Map<string, Node> | null {
    if (!this._nodes) {
      const raw = this._backend.nodes;
      if (raw) this._nodes = wrapEntries(raw, (json: StaticNodeJson) => new Node(json));
    }
    return this._nodes;
  }

  /** The nodes by alias: the same `Node`s as `nodes`. */
  get nodesByAlias(): Map<string, Node> | null {
    if (!this._nodesByAlias) {
      const nodes = this.nodes;
      if (nodes) {
        this._nodesByAlias = new Map();
        for (const node of nodes.values()) {
          if (node.alias) this._nodesByAlias.set(node.alias, node);
        }
      }
    }
    return this._nodesByAlias;
  }

  get edges(): Map<string, string[]> | null {
    if (!this._edges) {
      const raw = this._backend.edges;
      if (raw) this._edges = raw instanceof Map ? raw : new Map(Object.entries(raw));
    }
    return this._edges;
  }

  get nodegroups(): Map<string, Nodegroup> | null {
    if (!this._nodegroups) {
      const raw = this._backend.nodegroups;
      if (raw) this._nodegroups = wrapEntries(raw, (json: StaticNodegroupJson) => new Nodegroup(json));
    }
    return this._nodegroups;
  }

  private _clearCaches() {
    this._nodes = null;
    this._nodesByAlias = null;
    this._rootNodeId = null;
    this._edges = null;
    this._nodegroups = null;
    this._graph = null;
  }

  // =========================================================================
  // Delegated methods
  // =========================================================================

  getRootNode(): Node {
    if (this._rootNodeId === null) {
      const root = plain(this._backend.getRootNode()) as StaticNodeJson;
      this._rootNodeId = root.nodeid;
    }
    return this.getNodeObjectFromId(this._rootNodeId);
  }

  /** A node's children, by alias: the model's own `Node`s. */
  getChildNodes(nodeId: string): Map<string, Node> {
    const byAlias = this.getNodeObjectsByAlias();
    return new Map(
      this.getChildNodeAliases(nodeId).map((alias): [string, Node] => [alias, byAlias.get(alias)!]),
    );
  }

  getChildNodeAliases(nodeId: string): string[] {
    return this._backend.getChildNodeAliases(nodeId);
  }

  /** This model's own core model id. Its instances read through it, so two
   *  models of one graph (two managers) keep their own permissions. */
  get modelId(): string {
    return this._backend.modelId ?? this.wkrm.graphId;
  }

  getNodeObjectFromAlias(alias: string): Node {
    const node = this.getNodeObjectsByAlias().get(alias);
    if (!node) throw Error(`Node not found in model: ${alias}`);
    return node;
  }

  getNodeObjectFromId(id: string): Node {
    const node = this.getNodeObjects().get(id);
    if (!node) throw Error(`Node not found in model: ${id}`);
    return node;
  }

  getNodeIdFromAlias(alias: string): string {
    return this._backend.getNodeIdFromAlias(alias);
  }

  getNodegroupIds(): string[] {
    return this._backend.getNodegroupIds();
  }

  getNodegroupName(nodegroupId: string): string {
    return this._backend.getNodegroupName(nodegroupId);
  }

  // PseudoNode creation (used for NodeViewModel), on WASM and NAPI
  createPseudoNode(alias?: string): any {
    return this._backend.createPseudoNode(alias);
  }

  createPseudoNodeChild(childNode: string, parent: any): any {
    return this._backend.createPseudoNodeChild(childNode, parent);
  }

  // =========================================================================
  // Methods with TS-level logic
  // =========================================================================

  getRoot(): NodeViewModel {
    const node = this.getRootNode();
    const pseudoNode = this.createPseudoNode(node.alias);
    return new NodeViewModel(pseudoNode, this);
  }

  buildNodes() {
    // Core keeps every backend's model built, so there is nothing to build:
    // drop the TS-side caches and read them afresh from the backend.
    this._clearCaches();
  }

  getNodeObjects(): Map<string, Node> {
    if (!this.nodes) {
      this.buildNodes();
    }
    if (!this.nodes) {
      throw Error("Could not build nodes");
    }
    return this.nodes;
  }

  getNodeObjectsByAlias(): Map<string, Node> {
    if (!this.nodesByAlias) {
      this.buildNodes();
    }
    if (!this.nodesByAlias) {
      throw Error("Could not build nodes");
    }
    return this.nodesByAlias;
  }

  getEdges(): Map<string, string[]> {
    if (!this.edges) {
      this.buildNodes();
    }
    if (!this.edges) {
      throw Error("Could not build edges");
    }
    return this.edges;
  }

  getNodegroupObjects(): Map<string, Nodegroup> {
    if (!this.nodegroups) {
      this.buildNodes();
    }
    if (!this.nodegroups) {
      throw Error("Could not build nodegroups");
    }
    return this.nodegroups;
  }

  // TODO: Switch to getBranches
  getBranchPublicationIds(accessible?: boolean): string[] {
    const accessibleOnly = accessible || false;
    const nodes = [...this.getNodeObjects().values()];
    return [...nodes.reduce(
      (acc: Set<string>, node: Node): Set<string> => {
        if (node.sourceBranchPublicationId) {
          if (accessibleOnly) {
            if (this.isNodegroupPermitted(node.nodegroupId || '', null)) {
              acc.add(node.sourceBranchPublicationId);
            }
          } else {
            acc.add(node.sourceBranchPublicationId);
          }
        }
        return acc;
      }, new Set()
    )];
  }

  /** The graph's edges: `graph.edges`, read once and frozen. */
  getEdgeObjects(): readonly Edge[] {
    return this.graph.edges;
  }

  getCollections(accessible?: boolean): string[] {
    const accessibleOnly = accessible || false;
    const nodes = [...this.getNodeObjects().values()];
    return [...nodes.reduce(
      (acc: Set<string>, node: Node): Set<string> => {
        const collection = node.config?.rdmCollection as string | undefined;
        if (['concept', 'concept-list'].includes(node.datatype) && collection) {
          if (accessibleOnly) {
            if (this.isNodegroupPermitted(node.nodegroupId || '', null)) {
              acc.add(collection);
            }
          } else {
            acc.add(collection);
          }
        }
        return acc;
      }, new Set()
    )];
  }

  pruneGraph(keepFunctions?: string[]): undefined {
    // Delegate to backend (WASM or NAPI) for graph filtering
    this._backend.pruneGraph(keepFunctions);
    this._clearCaches();
  }

  getPruneTiles(pruneTiles?: boolean) {
    if (pruneTiles === undefined) {
      pruneTiles = this.pruneTiles;
    }
    return pruneTiles;
  }

  async all(params: { limit?: number; lazy?: boolean; pruneTiles?: boolean } | undefined = undefined): Promise<Array<RIVM>> {
    // makeInstance applies the model's pruneTiles default when it is unset.
    const paramObj = params ?? {};
    const promises = [];
    for await (const resource of this.iterAll(paramObj)) {
      promises.push(resource);
    }
    return Promise.all(promises);
  }

  async* resourceGenerator(staticResources: AsyncIterable<Resource, RIVM, unknown>, lazy: boolean=false, pruneTiles?: boolean) {
    for await (const staticResource of staticResources) {
      yield this.fromStaticResource(staticResource, lazy, pruneTiles);
    }
  }

  async* iterAll(params: { limit?: number; lazy?: boolean; pruneTiles?: boolean }): AsyncGenerator<RIVM> {
    yield* this.resourceGenerator(this.staticStore.loadAll(this.wkrm.graphId, params.limit), params.lazy, params.pruneTiles);
  }

  // New summary-based methods for performance optimization
  async* summaryGenerator(staticSummaries: AsyncIterable<ResourceSummary>, lazy: boolean = true): AsyncGenerator<RIVM> {
    for await (const summary of staticSummaries) {
      // Create lightweight resource from summary
      const summaryResource = new Resource(createStaticResourceFromSummary(summary));
      yield this.fromStaticResource(summaryResource, lazy, false); // lazy=true, pruneTiles=false
    }
  }

  async* iterAllSummaries(params: { limit?: number }): AsyncGenerator<RIVM> {
    yield* this.summaryGenerator(this.staticStore.loadAllSummaries(this.wkrm.graphId, params.limit), true);
  }

  async allSummaries(params: { limit?: number } | undefined = undefined): Promise<Array<RIVM>> {
    const paramObj = params || { limit: undefined };
    const promises = [];
    for await (const resource of this.iterAllSummaries(paramObj)) {
      promises.push(resource);
    }
    return Promise.all(promises);
  }

  async loadFullResource(id: string): Promise<RIVM> {
    // Check if we have full resource or just summary, load full resource on-demand
    const fullResource = await this.staticStore.ensureFullResource(id);
    return this.fromStaticResource(fullResource, false, true); // non-lazy, prune tiles
  }

  async findStatic(id: string): Promise<Resource> {
    return await this.staticStore.loadOne(id);
  }

  async find(id: string, lazy: boolean = true, pruneTiles?: boolean): Promise<RIVM> {
    const rivm = await this.findStatic(id);
    const x = this.fromStaticResource(rivm, lazy, pruneTiles);
    return x;
  }

  setDefaultAllowAllNodegroups(defaultAllow: boolean) {
    this.pruneTiles = !defaultAllow;
    if (typeof this._backend.setDefaultAllowAllNodegroups === 'function') {
      this._backend.setDefaultAllowAllNodegroups(defaultAllow);
    }
  }

  // Boolean or conditional rules, keyed by nodegroup id, '' (the root) or a
  // grouping node's alias. Core resolves and checks the keys, as on Python:
  // any other key is an error.
  setPermittedNodegroups(permissions: Map<string, PermissionValue>) {
    const rules = new Map([...permissions].map(([key, value]): [string, PermissionValue] => [key ?? '', value]));
    // WASM backend accepts Map (js_sys::Map); NAPI backend accepts plain object (serde)
    this._backend.setPermittedNodegroups(getBackend() === 'napi' ? Object.fromEntries(rules) : rules);
  }

  // Core's effective rules: each nodegroup's own, else the model's default (the
  // manager's required defaultAllowAllNodegroups), and the root's.
  getPermittedNodegroups(): Map<string, PermissionValue> {
    return new Map(Object.entries(this._backend.getPermittedNodegroups() ?? {}));
  }

  // A conditional rule permits the nodegroup; core filters its tiles as they load.
  isNodegroupPermitted(nodegroupId: string, _tile: Tile | null): boolean {
    return this._backend.isNodegroupPermitted(nodegroupId ?? '');
  }

  makeInstance(id: string, resource: Resource | null, pruneTiles?: boolean, lazy: boolean = false): RIVM {
    pruneTiles = this.getPruneTiles(pruneTiles);
    if (!this.viewModelClass) {
      throw Error(`Cannot instantiate without a viewModelClass in ${this.wkrm.modelClassName}`);
    }
    // TODO: This line needs fixed.
    const instance: RIVM = new this.viewModelClass(
      id,
      this.viewModelClass.prototype.__,
      (rivm: RIVM) =>
        new ResourceInstanceWrapper(rivm, this, resource, pruneTiles, lazy),
      null
    );
    return instance;
  }

  fromStaticResource(
    resource: Resource,
    lazy: boolean = false,
    pruneTiles?: boolean
  ): Promise<RIVM> {
    const start = performance.now();
    if (!(resource instanceof Resource)) {
      throw TypeError('fromStaticResource takes a Resource (a registry\'s getFull, or Resource.create), not a resource handle or JSON');
    }
    const wkri: RIVM = this.makeInstance(
      resource.resourceInstance.resourceInstanceId,
      resource,
      pruneTiles,
      lazy
    );
    recordNativeTiming("makeInstance", performance.now() - start);

    if (!wkri.$) {
      throw Error("Could not load resource from static definition");
    }

    const pop = wkri.$.populate(lazy).then(() => {
      recordNativeTiming("fromStaticResource total", performance.now() - start);
      return wkri;
    });
    return pop;
  }

  // The model's tree of aliases: core's, as Python's as_tree.
  asTree(): {[key: string]: any} {
    return this._backend.asTree();
  }
}

/** The model a `get`/`loadGraph` argument names: a string as given, else the
 *  class's `static modelName` (as `AlizarinModel.of` sets), else its class
 *  name, which a minifier may have renamed. */
function modelNameOf(modelClass: { name: string; modelName?: string } | string): string {
  return typeof modelClass == 'string' ? modelClass : (modelClass.modelName ?? modelClass.name);
}

function makeResourceModelWrapper<T extends IRIVM<T>>(
  viewModelClass: ResourceInstanceViewModelConstructor<T> | undefined,
  wkrm: IWKRM,
  graph: Graph,
  defaultAllow: boolean,
  store: StaticStore = staticStore
): ResourceInstanceViewModelConstructor<T> {
  const vmc = viewModelClassFor(viewModelClass, wkrm);
  const wrapper = new ResourceModelWrapper<T>(wkrm, graph, vmc, defaultAllow, store);
  vmc.prototype.__ = wrapper;
  return vmc;
}

/** The classes `viewModelClassFor` made for a model named by string or id,
 *  which a caller's own class may replace (see `bindViewModelClass`). */
const defaultViewModelClasses = new WeakSet<object>();

/** `wrapper`, given `modelClass` as its view-model class where it may take
 *  it: in place of a default class (one made for a model first loaded by
 *  name or id, e.g. by `getResource`), or of a class `modelClass` extends.
 *  Otherwise the bound class stays: the first class given for a model keeps
 *  it, so independent code each defining its own class for one model (the
 *  docs' examples sharing a page, a hot reload) still runs. Instances made
 *  already keep their class. */
function bindViewModelClass<T extends IRIVM<T>>(
  wrapper: ResourceModelWrapper<T>,
  modelClass: ResourceInstanceViewModelConstructor<T> | string,
): ResourceModelWrapper<T> {
  const bound = wrapper.viewModelClass;
  if (typeof modelClass == 'string' || bound === modelClass) {
    return wrapper;
  }
  if (!bound || defaultViewModelClasses.has(bound) || modelClass.prototype instanceof bound) {
    wrapper.viewModelClass = modelClass;
    modelClass.prototype.__ = wrapper;
  }
  return wrapper;
}

/** `viewModelClass`, or a class for the model named after its WKRM. */
function viewModelClassFor<T extends IRIVM<T>>(
  viewModelClass: ResourceInstanceViewModelConstructor<T> | undefined,
  wkrm: IWKRM,
): ResourceInstanceViewModelConstructor<T> {
  let vmc: ResourceInstanceViewModelConstructor<T>;
  if (!viewModelClass) {
    // @ts-expect-error It may be possible to correct this, but TS does not know that
    // the dynamically-defined class meets the IRIVM interface.
    const viewModelClassObj: {[name: string]: ResourceInstanceViewModelConstructor<T>} = {
      [wkrm.modelClassName]: class extends ResourceInstanceViewModel<T> {
        static _: ResourceInstanceWrapper<T> | null;
        static __: ResourceModelWrapper<T> | null;
      },
    };
    vmc = viewModelClassObj[wkrm.modelClassName];
    defaultViewModelClasses.add(vmc);
  } else {
    vmc = viewModelClass;
  }
  return vmc;
}

class GraphManager {
  _initialized: boolean = false;
  private _initializing: Promise<void> | undefined;
  archesClient: ArchesClient;
  // These are hydrated graphs - for metadata-only versions
  // of graphs, using wkrms[*].meta
  /** @internal Each loaded model, by graph id. */
  graphs: Map<string, ResourceModelWrapper<any>>;
  wkrms: Map<string, IWKRM>;
  defaultAllow: boolean = false;
  /** The resource store this manager reads through. Injectable so two managers
   *  (e.g. two layer stacks) stay independent; defaults to the shared singleton. */
  staticStore: StaticStore = staticStore;

  constructor(archesClient: ArchesClient, store: StaticStore = staticStore) {
    this.archesClient = archesClient;
    this.staticStore = store;
    this.graphs = new Map<string, ResourceModelWrapper<any>>();
    this.wkrms = new Map<string, IWKRM>();
  }

  getPruneTiles(pruneTiles?: boolean) {
    if (pruneTiles === undefined) {
      pruneTiles = !this.defaultAllow;
    }
    return pruneTiles;
  }

  /** Load the graph list. `defaultAllowAllNodegroups` is required: whether
   * the models `loadGraph` builds permit nodegroups without a permission rule
   * (false: each is denied, its values null, until granted). The rest default
   * as in `ConfigurationOptions`: `graphs: null` (all graphs; or a list of
   * graph ids), `eagerLoadGraphs: false`. A second call returns the first's. */
  initialize(options: InitializeOptions): Promise<void> {
    if (typeof options?.defaultAllowAllNodegroups !== 'boolean') {
      return Promise.reject(Error(
        'graphManager.initialize needs defaultAllowAllNodegroups: true (every nodegroup ' +
        'readable) or false (each denied until granted with setPermittedNodegroups)',
      ));
    }
    this._initializing ??= this.load(options);
    return this._initializing;
  }

  private async load(options: InitializeOptions) {
    const configurationOptions: ConfigurationOptions = Object.assign(new ConfigurationOptions(), options);
    const graphJsons: GraphResult = await this.archesClient.getGraphs();
    this.defaultAllow = configurationOptions.defaultAllowAllNodegroups;

    // A remote client's list is Arches' JSON; a GraphResult's, GraphMetas.
    let graphs: Array<[string, GraphMeta | StaticGraphMetaJson]> = Object.entries(graphJsons["models"]);
    const allowedGraphs = configurationOptions.graphs;
    if (allowedGraphs !== null) {
      if (allowedGraphs === false) {
        throw Error("No current meaning of allowedGraphs === false");
      } else if (allowedGraphs !== true) {
        graphs = graphs.filter(
          ([graphId, _]) => allowedGraphs.includes(graphId),
        );
      }
    }
    graphs.forEach(([graphId, json]) => {
      const meta = json instanceof GraphMeta ? json : GraphMeta.create({ ...json, graphid: json.graphid || graphId });
      if (!meta.graphId) meta.graphId = graphId;
      const wkrm = createWKRM(meta);
      this.wkrms.set(wkrm.modelClassName, wkrm);
    });
    if (configurationOptions.eagerLoadGraphs) {
      await Promise.all(graphs.map(([g]) => this.loadGraph(g, configurationOptions.defaultAllowAllNodegroups)));
    }

    this._initialized = true;
  }

  /**
   * Resolve a model to its WKRM by exact class name, graph id, or a normalised
   * name ("NPC" / "npc" / "Monster Type" / "monster-type" all match the
   * "Npc" / "MonsterType" model). Shared by get() and loadGraph() so both accept
   * the same name forms. (N1: loadGraph previously matched only the exact class
   * name or graph id, so a first get("npc") that had to load the graph — i.e. the
   * cache-miss path get() delegates to — still threw despite get()'s own
   * normalised lookup.)
   */
  private resolveWkrm(modelClassName: string): IWKRM | undefined {
    const exact = this.wkrms.get(modelClassName);
    if (exact !== undefined) {
      return exact;
    }
    const target = normalizeModelName(modelClassName);
    return (
      [...this.wkrms.values()].find(w => w.graphId === modelClassName) ??
      [...this.wkrms.entries()].find(([name]) => normalizeModelName(name) === target)?.[1]
    );
  }

  /** The error for a model name `resolveWkrm` does not know: which it does,
   *  and, for a name taken from a class's own name, that a minifier may have
   *  renamed the class. */
  private unknownModel(modelClassName: string, modelClass?: unknown): Error {
    const known = [...this.wkrms.keys()].sort().join(', ') || 'none: has initialize() run?';
    const renamed =
      typeof modelClass == 'function' && !(modelClass as { modelName?: string }).modelName
        ? '. If a minifier renamed the class, name its model: `extends AlizarinModel.of("Name")`, ' +
          '`static modelName = "Name"`, or the name as a string'
        : '';
    return Error(
      `No graph metadata for model ${modelClassName}. Give a model's class name ` +
      `(case and spaces aside) or its graph id; known: ${known}${renamed}`,
    );
  }

  /** The model for a class name or graph id. Nodegroups without a permission
   *  rule follow `defaultAllow`, else `initialize`'s `defaultAllowAllNodegroups`
   *  (false: denied until granted). A model already loaded keeps its own. */
  async loadGraph<RIVM extends IRIVM<RIVM>>(modelClass: ResourceInstanceViewModelConstructor<RIVM> | string, defaultAllow?: boolean): Promise<ResourceModelWrapper<RIVM>> {
    defaultAllow = defaultAllow ?? this.defaultAllow;
    const modelClassName = modelNameOf(modelClass);

    const wkrm = this.resolveWkrm(modelClassName);
    if (wkrm === undefined) {
      throw this.unknownModel(modelClassName, modelClass);
    }

    const wrapper = this.graphs.get(wkrm.graphId);
    if (wrapper !== undefined) {
      return bindViewModelClass(wrapper, modelClass);
    }

    const graph = await this.archesClient.getGraph(wkrm.meta);
    if (!graph) {
      throw Error(`Could not load graph ${wkrm.graphId}`);
    }

    // Load node configs (domain values, booleans, etc.) for this graph
    nodeConfigManager.loadFromGraph(graph);

    // Preserve a caller-supplied view-model class; fall back to a default class
    // built from the wkrm when the model was named by string (so a name that only
    // matched via resolveWkrm still loads, N1).
    const model: ResourceInstanceViewModelConstructor<RIVM> =
      typeof modelClass == 'string'
        ? makeResourceModelWrapper<RIVM>(undefined, wkrm, graph, defaultAllow, this.staticStore)
        : makeResourceModelWrapper<RIVM>(modelClass, wkrm, graph, defaultAllow, this.staticStore);

    this.graphs.set(graph.graphId, model.prototype.__);
    return model.prototype.__;
  }

  /** Register a base graph with overlays (lowest first) as one layered graph
   *  under the base's id, replacing what was registered there and this
   *  manager's model of it, as Python's `register_layered_graph`: the base's
   *  id. `get`/`loadGraph` then give its model (every layer's nodes and node
   *  configs; the base's root, metadata and descriptors), built now, with
   *  `defaultAllow` (else `initialize`'s), keeping the view model class a
   *  model of that id had. A layered model has no one graph to export or
   *  mutate. Re-register to toggle a layer. A node the layers configure
   *  differently takes its datatype's merge of the configs; without one it
   *  throws, unless `strict` is false, when the topmost layer's is kept (see
   *  `layeredGraphWarnings`). */
  registerLayeredGraph(base: Graph, overlays: Graph[], defaultAllow?: boolean, strict: boolean = true): string {
    graphHandle(base, 'registerLayeredGraph');
    overlays.forEach((overlay) => graphHandle(overlay, 'registerLayeredGraph'));
    const graphId = registerLayeredGraph(
      safeStringify(base.toJSON()),
      safeStringify(overlays.map((overlay) => overlay.toJSON())),
      strict,
    );

    // Everything derived from what was registered under the id goes.
    const previous = this.graphs.get(graphId);
    for (const [name, wkrm] of [...this.wkrms]) {
      if (wkrm.graphId === graphId) this.wkrms.delete(name);
    }
    nodeConfigManager.loadRegisteredGraph(graphId);

    const model = ResourceModelWrapper.fromGraphId<any>(
      graphId,
      defaultAllow ?? this.defaultAllow,
      undefined,
      this.staticStore,
    );
    const vmc = viewModelClassFor(previous?.viewModelClass, model.wkrm);
    model.viewModelClass = vmc;
    vmc.prototype.__ = model;
    this.wkrms.set(model.wkrm.modelClassName, model.wkrm);
    this.graphs.set(graphId, model);
    // The replaced model's core model goes, with its indices and graph: kept,
    // each registration would hold another. Its instances then fail, not
    // read a superseded graph.
    if (previous && previous.modelId !== model.modelId) {
      releaseModel(previous.modelId);
    }
    return graphId;
  }

  async get<RIVM extends IRIVM<RIVM>>(modelClass: ResourceInstanceViewModelConstructor<RIVM> | string, defaultAllow?: boolean): Promise<ResourceModelWrapper<RIVM>> {
    const modelClassName = modelNameOf(modelClass);

    // Wait for an initialize() in flight, so a get() racing it does not see an
    // empty registry; with none, there is no default to initialise with.
    if (this._initializing === undefined) {
      throw Error('graphManager.get before initialize({ defaultAllowAllNodegroups })');
    }
    await this._initializing;
    const wkrm = this.resolveWkrm(modelClassName);
    if (wkrm === undefined) {
      throw this.unknownModel(modelClassName, modelClass);
    }

    const wrapper = this.graphs.get(wkrm.graphId);
    if (wrapper === undefined) {
      // Cache miss: load the graph. loadGraph() shares resolveWkrm(), so the same
      // non-exact name that resolved here also resolves there (N1).
      return this.loadGraph(modelClass, defaultAllow);
    }
    return bindViewModelClass(wrapper, modelClass);
  }

  async getResource<T extends IRIVM<T>>(resourceId: string, lazy: boolean = true, pruneTiles?: boolean): Promise<T> {
    pruneTiles = this.getPruneTiles(pruneTiles);
    const rivm = await this.staticStore.loadOne(resourceId);
    const graphId = rivm.resourceInstance.graphId;
    let graph = this.graphs.get(graphId);
    if (!graph) {
      graph = await this.loadGraph(graphId, !pruneTiles);
      if (!graph) {
        throw Error(`Graph not found for resource ${resourceId}`);
      }
    }
    return graph.fromStaticResource(rivm, lazy, pruneTiles);
  }
}

const graphManager = new GraphManager(archesClient);
viewContext.graphManager = graphManager;

// Re-export WKRM factory and class getter from backend
export { createWKRM, getWKRMClass } from "./backend";
export { GraphManager, graphManager, ArchesClientRemote, staticStore, StaticStore, ResourceModelWrapper, GraphMutator };
