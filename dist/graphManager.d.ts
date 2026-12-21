import { ArchesClient, ArchesClientRemote } from './client';
import { staticStore, StaticStore } from './staticStore';
import { CardComponent, Widget } from './cards';
import { StaticCollection } from "./static-types";
import { Node, Nodegroup, ResourceDescriptors, TranslatableString } from "./static/wrappers";
import type { Edge, ResourceSummary } from "./static/wrappers";
import type { StaticTile as StaticTileJson } from "./static/data";
import { Graph, Resource } from "./static/handles";
import type { Tile } from "./static/handles";
import { PseudoValue } from "./pseudos.ts";
import { SemanticViewModel, NodeViewModel } from "./viewModels.ts";
import { RootCardViewModel } from "./cardViewModels";
import { GetMeta, ValueCacheTables, IRIVM, IPseudo, IInstanceWrapper, IViewModel, IWKRM, ResourceInstanceViewModelConstructor, PermissionValue } from "./interfaces";
import { AttrPromise } from "./utils";
/**
 * Normalise a model identifier so a display name, slug, alias or PascalCased class
 * name all collapse to the same key: `"NPC"`, `"npc"`, `"Monster Type"` and
 * `"monster-type"` → `"npc"` / `"monstertype"`. Used by `graphManager.get()` so a
 * lookup is not restricted to the exact class name (fix for C7).
 */
export declare function normalizeModelName(name: string): string;
import { recordNativeTiming, printNativeTimings, clearNativeTimings, getNativeTimings, recordWasmTiming, printWasmTimings, clearWasmTimings, getWasmTimings } from './wasmTiming';
export { recordNativeTiming, printNativeTimings, clearNativeTimings, getNativeTimings, recordWasmTiming, printWasmTimings, clearWasmTimings, getWasmTimings };
export type { ConditionalPermission, PermissionValue } from "./interfaces";
declare class ConfigurationOptions {
    graphs: Array<string> | null | boolean;
    eagerLoadGraphs: boolean;
    defaultAllowAllNodegroups: boolean;
}
/** `initialize`'s options: `defaultAllowAllNodegroups` is required, since a
 *  model's unlisted nodegroups follow it (false: denied, values read null). */
type InitializeOptions = Partial<ConfigurationOptions> & {
    defaultAllowAllNodegroups: boolean;
};
export declare class ResourceInstanceWrapper<RIVM extends IRIVM<RIVM>> implements IInstanceWrapper<RIVM> {
    wkri: RIVM;
    model: ResourceModelWrapper<RIVM>;
    handle: any;
    resource?: Resource;
    private _pseudoCache;
    /** This resource's value cache (`__cache`): see `getValueCache`. */
    cache: ValueCacheTables | undefined;
    scopes?: string[];
    private tilesLoaded;
    private pruneTiles;
    constructor(wkri: RIVM, model: ResourceModelWrapper<RIVM>, resource: Resource | null | false, // False to disable dynamic resource-loading
    pruneTiles?: boolean, lazy?: boolean, assumeTilesComprehensiveForNodegroup?: boolean);
    ensureTilesLoaded(): Promise<void>;
    /**
     * Fetch one nodegroup's tiles (all of them when null) and merge them,
     * marking exactly that nodegroup loaded, even if it has none: so lazy
     * lookups fetch each nodegroup once and never read an unfetched one as
     * empty. Uses the tile loader when one is set, else the static store, on
     * either backend.
     */
    fetchNodegroupTiles(nodegroupId: string | null): Promise<void>;
    /**
     * Fetch every nodegroup a lazy lookup listed (`nodegroupsToFetch`,
     * `getMissingNodegroupsForChildren`, or a `TILES_NOT_LOADED:a,b` error):
     * from the compiled-in tile source first, where the backend has one, and the
     * rest through fetchNodegroupTiles. The same on either backend, as Python's
     * `fetch_nodegroups` is.
     */
    fetchNodegroups(nodegroupIds: string[]): Promise<void>;
    /** Edits recorded since the last commit, as core's `applyEdits` takes them. */
    private _pendingEdits;
    /** What reads see until the commit: assigned values and edited lists. */
    private _pendingValues;
    private static _pendingKey;
    /**
     * Record `value` for child `key` of semantic `node` (null: the root) within
     * `tile` (null at the root) as a pending edit. The checks that need only the
     * graph (an unknown or derived node, a semantic node, a multi-valued one, an
     * unloaded nodegroup) throw now; coercion happens at commit. As Python's
     * `ResourceInstanceWrapper.assign`.
     */
    assign(tile: Tile | null, node: Node | null, key: string, value: any): void;
    /** The value `key` was given under `tileId` since the last commit, if any. */
    pendingValue(tileId: string | null | undefined, key: string): {
        value: any;
    } | undefined;
    /** Make reads of `key` under `tileId` see `value` (an edited list) until the commit. */
    setPendingValue(tileId: string | null | undefined, key: string, value: any): void;
    /**
     * Record one edit (`{op: "set" | "add" | "remove", ...}`), checking each
     * node it gives a value against the graph first. Returns its index, which
     * later edits can name as `{ref: index}`.
     */
    recordEdit(op: any): number;
    /** Whether there are edits not yet committed. */
    hasPendingEdits(): boolean;
    /**
     * Apply every pending edit through core, all or nothing: values coerced,
     * stored Derive functions rerun for what changed. Returns the tiles to write
     * and the ids to delete; persisting them is the caller's. Pending edits are
     * dropped either way, so a failure leaves the resource as it was.
     */
    commitEdits(): {
        upserted: StaticTileJson[];
        removed: string[];
    };
    /** Drop every pending edit; reads see the resource as committed. */
    discardEdits(): void;
    pruneResourceTiles(): undefined;
    /**
     * Retrieve pseudo value by alias - queries Rust's pseudo_cache
     * Replaces ValueList.retrieve
     */
    retrievePseudo(key: string, dflt?: any, raiseError?: boolean): Promise<Array<IPseudo> | null>;
    hasPseudo(key: string): Promise<boolean>;
    setPseudo(key: string, value: any): void;
    setDefaultPseudo(key: string, value: any): Promise<any>;
    loadNodes(aliases: Array<string>): Promise<void>;
    getName(update?: boolean): string;
    /** The resource's descriptors (built from its tiles if `update` or none
     *  are cached), each name, description and map popup a `DescriptorString`
     *  in the current language. */
    getDescriptors(update?: boolean): ResourceDescriptors;
    getValuesAtPath(path: string, filterTileId?: string): PseudoValue<any> | import("./pseudos.ts").PseudoUnavailable | import("./pseudos.ts").PseudoList;
    /**
     * Resolve a dot-separated path and return ViewModels, loading tiles lazily if needed.
     *
     * Unlike getValuesAtPath (sync, requires tiles pre-loaded), this is async and
     * will load only the target nodegroup's tiles on demand via staticStore.
     *
     * Returns a single IViewModel for single-cardinality nodes, or a PseudoList
     * (iterable of AttrPromise<IViewModel>) for multi-cardinality nodes.
     */
    getViewModelsAtPath(path: string, filterTileId?: string): Promise<IViewModel | IPseudo | null>;
    allEntries(): MapIterator<[string, Array<IPseudo> | false | null]>;
    private _traversalMode;
    /**
     * How the resource's view models are reached: 'node' (the default) by its
     * node tree, 'card' by its cards (a RootCardViewModel). As Python's.
     */
    get traversalMode(): 'node' | 'card';
    set traversalMode(mode: 'node' | 'card');
    getRootViewModel(): Promise<SemanticViewModel | RootCardViewModel>;
    getOrmAttribute(key: string): AttrPromise<IViewModel>;
    getRoot(): Promise<IPseudo | undefined>;
    setOrmAttribute(key: string, value: any): Promise<void>;
    /**
     * Populate all nodegroups for a resource
     * Uses Rust implementation via WASM - Rust caches all values internally
     */
    populate(lazy: boolean): Promise<void>;
    /**
     * This resource's value cache (`__cache`): with `build`, built afresh (see
     * `buildValueCache`), otherwise as it was loaded.
     */
    getValueCache(build?: boolean, getMeta?: GetMeta): Promise<ValueCacheTables | undefined>;
    /**
     * Build this resource's value cache in core, from all its tiles, over the
     * cache it had: related resources from the store, concepts from the RDM,
     * extensions' entries from their handlers, each kept once. Related
     * resources the store doesn't know are loaded, if it can load them, and
     * the cache built again once. `getMeta` gives each related resource its
     * `meta`. Warnings (an extension failing for a value) are logged.
     */
    buildValueCache(getMeta: GetMeta): Promise<ValueCacheTables>;
    /**
     * Release WASM memory held by this wrapper.
     * Call this after extracting data from a resource to free memory when processing many resources.
     * This clears tiles, pseudo cache, and other internal state.
     */
    release(): void;
}
/** A core graph mutation, e.g. `{ AddNode: {...} }` (core's `GraphMutation`). */
type GraphMutation = {
    [kind: string]: unknown;
};
/** Per-node flags, as core's `NodeOptions` takes them. */
type NodeOptions = {
    exportable?: boolean;
    fieldname?: string;
    hascustomalias?: boolean;
    is_collector?: boolean;
    isrequired?: boolean;
    issearchable?: boolean;
    istopnode?: boolean;
    sortorder?: number;
};
/**
 * Fluent builder for graph schema changes. It records core graph mutations
 * and `apply()` runs them in core, so the same mutations give the same graph,
 * ids included, on WASM, NAPI and Python (whose GraphMutator is the same).
 * Cards and widgets for new nodes are created by core when `autocreateCard`.
 */
declare class GraphMutator {
    baseGraph: Graph;
    mutations: GraphMutation[];
    autocreateCard: boolean;
    constructor(baseGraph: Graph, options?: {
        autocreateCard?: boolean;
    });
    addSemanticNode(parentAlias: string | null, alias: string, name: string, cardinality: 'n' | '1', ontologyClass: string | string[], parentProperty: string, description?: string, options?: NodeOptions, config?: {
        [key: string]: any;
    }): this;
    addConceptNode(parentAlias: string | null, alias: string, name: string, collection: StaticCollection, cardinality: 'n' | '1', ontologyClass: string | string[], parentProperty: string, description?: string, options?: NodeOptions & {
        is_list?: boolean;
    }, config?: {
        [key: string]: any;
    }): this;
    addStringNode(parentAlias: string | null, alias: string, name: string, cardinality: 'n' | '1', ontologyClass: string | string[], parentProperty: string, description?: string, options?: NodeOptions, config?: {
        [key: string]: any;
    }): this;
    addCard(nodegroup: string | Nodegroup, name: string | TranslatableString, component?: CardComponent, options?: {
        active?: boolean;
        cssclass?: string | null;
        helpenabled?: boolean;
        helptext?: string | null | TranslatableString;
        helptitle?: string | null | TranslatableString;
        instructions?: string | null | TranslatableString;
        is_editable?: boolean;
        description?: string | null | TranslatableString;
        sortorder?: number | null;
        visible?: boolean;
    }, config?: {
        [key: string]: any;
    }): this;
    _addGenericNode(parentAlias: string | null, alias: string, name: string, cardinality: 'n' | '1', datatype: string, ontologyClass: string | string[], parentProperty: string, description?: string, options?: NodeOptions, config?: {
        [key: string]: any;
    }): this;
    addWidgetToCard(nodeId: string, widget: Widget, name: string, config: {
        [key: string]: any;
    }, options?: {
        sortorder?: number | null;
        visible?: boolean;
    }): GraphMutator;
    /** A new graph with the mutations applied, by core; the base graph is untouched. */
    apply(): Graph;
}
/**
 * ResourceModelWrapper — graph schema access with backend delegation.
 *
 * Stores a backend wrapper (_backend) that is either a WASMResourceModelWrapper
 * or NapiResourceModelWrapper, and delegates node/edge/nodegroup/permission
 * operations to it. WKRM metadata is stored locally.
 */
declare class ResourceModelWrapper<RIVM extends IRIVM<RIVM>> {
    private _backend;
    wkrm: IWKRM;
    viewModelClass?: ResourceInstanceViewModelConstructor<RIVM>;
    pruneTiles: boolean;
    /** The resource store this model reads from. Injectable so independent layer
     *  stacks each get their own store; defaults to the shared `staticStore`. */
    staticStore: StaticStore;
    private _nodes;
    private _nodesByAlias;
    private _rootNodeId;
    private _edges;
    private _nodegroups;
    private _graph;
    /** `defaultAllow` is required, as `initialize`'s `defaultAllowAllNodegroups`:
     *  whether nodegroups without a permission rule are readable. */
    constructor(wkrm: IWKRM, graph: Graph, viewModelClass: ResourceInstanceViewModelConstructor<RIVM> | undefined | null, defaultAllow: boolean, store?: StaticStore);
    /** The model's graph, as its backend holds it (pruned, if pruned). */
    get graph(): Graph;
    set graph(g: Graph);
    get nodes(): Map<string, Node> | null;
    /** The nodes by alias: the same `Node`s as `nodes`. */
    get nodesByAlias(): Map<string, Node> | null;
    get edges(): Map<string, string[]> | null;
    get nodegroups(): Map<string, Nodegroup> | null;
    private _clearCaches;
    getRootNode(): Node;
    /** A node's children, by alias: the model's own `Node`s. */
    getChildNodes(nodeId: string): Map<string, Node>;
    getChildNodeAliases(nodeId: string): string[];
    /** This model's own core model id. Its instances read through it, so two
     *  models of one graph (two managers) keep their own permissions. */
    get modelId(): string;
    getNodeObjectFromAlias(alias: string): Node;
    getNodeObjectFromId(id: string): Node;
    getNodeIdFromAlias(alias: string): string;
    getNodegroupIds(): string[];
    getNodegroupName(nodegroupId: string): string;
    createPseudoNode(alias?: string): any;
    createPseudoNodeChild(childNode: string, parent: any): any;
    getRoot(): NodeViewModel;
    buildNodes(): void;
    getNodeObjects(): Map<string, Node>;
    getNodeObjectsByAlias(): Map<string, Node>;
    getEdges(): Map<string, string[]>;
    getNodegroupObjects(): Map<string, Nodegroup>;
    getBranchPublicationIds(accessible?: boolean): string[];
    /** The graph's edges: `graph.edges`, read once and frozen. */
    getEdgeObjects(): readonly Edge[];
    getCollections(accessible?: boolean): string[];
    pruneGraph(keepFunctions?: string[]): undefined;
    getPruneTiles(pruneTiles?: boolean): boolean;
    all(params?: {
        limit?: number;
        lazy?: boolean;
        pruneTiles?: boolean;
    } | undefined): Promise<Array<RIVM>>;
    resourceGenerator(staticResources: AsyncIterable<Resource, RIVM, unknown>, lazy?: boolean, pruneTiles?: boolean): AsyncGenerator<RIVM, void, unknown>;
    iterAll(params: {
        limit?: number;
        lazy?: boolean;
        pruneTiles?: boolean;
    }): AsyncGenerator<RIVM>;
    summaryGenerator(staticSummaries: AsyncIterable<ResourceSummary>, lazy?: boolean): AsyncGenerator<RIVM>;
    iterAllSummaries(params: {
        limit?: number;
    }): AsyncGenerator<RIVM>;
    allSummaries(params?: {
        limit?: number;
    } | undefined): Promise<Array<RIVM>>;
    loadFullResource(id: string): Promise<RIVM>;
    findStatic(id: string): Promise<Resource>;
    find(id: string, lazy?: boolean, pruneTiles?: boolean): Promise<RIVM>;
    setDefaultAllowAllNodegroups(defaultAllow: boolean): void;
    setPermittedNodegroups(permissions: Map<string, PermissionValue>): void;
    getPermittedNodegroups(): Map<string, PermissionValue>;
    isNodegroupPermitted(nodegroupId: string, _tile: Tile | null): boolean;
    makeInstance(id: string, resource: Resource | null, pruneTiles?: boolean, lazy?: boolean): RIVM;
    fromStaticResource(resource: Resource, lazy?: boolean, pruneTiles?: boolean): Promise<RIVM>;
    asTree(): {
        [key: string]: any;
    };
}
declare class GraphManager {
    _initialized: boolean;
    private _initializing;
    archesClient: ArchesClient;
    /** @internal Each loaded model, by graph id. */
    graphs: Map<string, ResourceModelWrapper<any>>;
    wkrms: Map<string, IWKRM>;
    defaultAllow: boolean;
    /** The resource store this manager reads through. Injectable so two managers
     *  (e.g. two layer stacks) stay independent; defaults to the shared singleton. */
    staticStore: StaticStore;
    constructor(archesClient: ArchesClient, store?: StaticStore);
    getPruneTiles(pruneTiles?: boolean): boolean;
    /** Load the graph list. `defaultAllowAllNodegroups` is required: whether
     * the models `loadGraph` builds permit nodegroups without a permission rule
     * (false: each is denied, its values null, until granted). The rest default
     * as in `ConfigurationOptions`: `graphs: null` (all graphs; or a list of
     * graph ids), `eagerLoadGraphs: false`. A second call returns the first's. */
    initialize(options: InitializeOptions): Promise<void>;
    private load;
    /**
     * Resolve a model to its WKRM by exact class name, graph id, or a normalised
     * name ("NPC" / "npc" / "Monster Type" / "monster-type" all match the
     * "Npc" / "MonsterType" model). Shared by get() and loadGraph() so both accept
     * the same name forms. (N1: loadGraph previously matched only the exact class
     * name or graph id, so a first get("npc") that had to load the graph — i.e. the
     * cache-miss path get() delegates to — still threw despite get()'s own
     * normalised lookup.)
     */
    private resolveWkrm;
    /** The error for a model name `resolveWkrm` does not know: which it does. */
    private unknownModel;
    /** The model for a class name or graph id. Nodegroups without a permission
     *  rule follow `defaultAllow`, else `initialize`'s `defaultAllowAllNodegroups`
     *  (false: denied until granted). A model already loaded keeps its own. */
    loadGraph<RIVM extends IRIVM<RIVM>>(modelClass: ResourceInstanceViewModelConstructor<RIVM> | string, defaultAllow?: boolean): Promise<ResourceModelWrapper<RIVM>>;
    get<RIVM extends IRIVM<RIVM>>(modelClass: ResourceInstanceViewModelConstructor<RIVM> | string, defaultAllow?: boolean): Promise<ResourceModelWrapper<RIVM>>;
    getResource<T extends IRIVM<T>>(resourceId: string, lazy?: boolean, pruneTiles?: boolean): Promise<T>;
}
declare const graphManager: GraphManager;
export { createWKRM, getWKRMClass } from "./backend";
export { GraphManager, graphManager, ArchesClientRemote, staticStore, StaticStore, ResourceModelWrapper, GraphMutator };
