/** A new graph's own details: core's `CreateGraph` parameters, camelCase. */
export interface NewGraphParams {
    name: string;
    /** A resource model (true) or a branch (false). */
    isResource: boolean;
    /** The root node's alias. */
    rootAlias: string;
    rootOntologyClass?: string | string[] | null;
    graphId?: string;
    author?: string;
    description?: string;
    ontologyId?: string | string[] | null;
}
/**
 * A related resource as a value cache holds one: core's
 * `RelatedResourceEntry`. `title`, `descriptors` and `meta` are absent when
 * unknown.
 */
export interface RelatedResourceEntry {
    datatype: string;
    id: string;
    type: string;
    graphId: string;
    title?: string | null;
    descriptors?: import('./data').StaticResourceDescriptors | null;
    meta?: {
        [key: string]: unknown;
    } | null;
}
import type { StaticGraph, StaticResource, StaticResourceMetadata, StaticResourceSummary, StaticTile } from './data';
import { Card, CardsXNodesXWidgets, Edge, FunctionsXGraphs, GraphMeta, Node, Nodegroup, ResourceMetadata, ResourceSummary, TranslatableString } from './wrappers';
/** A handle getter's value as core's JSON: WASM hands back its own objects
 *  for a graph's lists and nested types, which are copied out and freed. */
export declare function plain(value: unknown): unknown;
export declare function deepFreeze<V>(value: V): V;
/** A resource model's graph: read-only, a snapshot of its handle. */
export declare class Graph {
    readonly handle: any;
    private static readonly byHandle;
    /** Core's JSON for each field read so far (frozen), and its wrappers. */
    private readonly fields;
    private readonly wrapped;
    private whole;
    private byAlias;
    private byId;
    private nodegroupById;
    private childEdges;
    private constructor();
    /** The graph over a backend's graph handle: one per handle. */
    static from(handle: any): Graph;
    /** A graph read by core from its JSON text: a graph, or `{graph: [...]}`. */
    static fromJson(text: string): Graph;
    /** A graph built by core from its JSON. */
    static create(json: StaticGraph): Graph;
    /**
     * A new graph with only its root node, built by core (its `CreateGraph`
     * mutation), as Python's `StaticGraph.new`: add to it with a
     * `GraphMutator`. Its id is made from its name unless `graphId` is given;
     * a branch's root is a collector. Published (stamped with a publication)
     * unless `published` is false.
     */
    static new(params: NewGraphParams, published?: boolean): Graph;
    /** A field's JSON: the handle's getter's, else the whole graph's. */
    private field;
    /** A field's wrapper (or list of them), made on first read and kept. */
    private wrap;
    private list;
    /** Core's JSON for the whole graph, frozen: read once, on first need. */
    toJSON(): StaticGraph;
    /** A new graph over a copy of the handle. */
    copy(): Graph;
    /** Override the descriptor template for `descriptorType` (`name`, `slug`,
     *  `description`, `map_popup`) in place, for this graph only: unrecorded,
     *  where a migration's change is the `SetDescriptorTemplate` mutation. */
    overrideDescriptorTemplate(descriptorType: string, template: string): void;
    /** The graph's tree of aliases, as core gives it. */
    schema(): unknown;
    /** Register the graph in core's graph registry. */
    register(): void;
    /** The node with this id, if there is one. */
    getNode(nodeId: string): Node | null;
    /** The node with this alias, if there is one. */
    getNodeByAlias(alias: string): Node | null;
    /** The nodegroup with this id, if there is one. */
    getNodegroup(nodegroupId: string): Nodegroup | null;
    /** The edges from a node to its children. */
    getChildEdges(nodeId: string): readonly Edge[];
    /** The graph's metadata, as core reads a graph as one: counts for its
     *  lists, its other fields kept. */
    get meta(): GraphMeta;
    get graphId(): string;
    get author(): string | null;
    get cards(): readonly Card[] | null;
    get cardsXNodesXWidgets(): readonly CardsXNodesXWidgets[] | null;
    get color(): string | null;
    get config(): unknown;
    get deploymentDate(): string | null;
    get deploymentFile(): string | null;
    get description(): TranslatableString | null;
    get edges(): readonly Edge[];
    get functionsXGraphs(): readonly FunctionsXGraphs[] | null;
    get groupPermissions(): unknown;
    get hasUnpublishedChanges(): boolean | null;
    get iconClass(): string | null;
    get isActive(): boolean | null;
    get isCopyImmutable(): boolean | null;
    get isEditable(): boolean | null;
    get isResource(): boolean | null;
    get jsonLdContext(): string | null;
    get name(): TranslatableString;
    get nodegroups(): readonly Nodegroup[];
    get nodes(): readonly Node[];
    /** One id reads as a string, several as a list, as core writes them. */
    get ontologyId(): string | string[] | null;
    /** Kept as Arches wrote it. */
    get publication(): {
        [key: string]: unknown;
    } | null;
    get relatableResourceModelIds(): readonly string[];
    get resource2ResourceConstraints(): readonly unknown[] | null;
    get resourceInstanceLifecycle(): unknown;
    get root(): Node;
    get slug(): string | null;
    get sourceIdentifierId(): string | null;
    get spatialViews(): unknown;
    get subtitle(): TranslatableString | null;
    get templateId(): string | null;
    get userPermissions(): unknown;
    get version(): string | null;
}
/** A tile of a resource: reads and writes go through to its handle. */
export declare class Tile {
    readonly handle: any;
    constructor(handle: any);
    /** A tile built by core from its JSON. */
    static create(json: Partial<StaticTile>): Tile;
    /** A new tile over a copy of this one's JSON. */
    copy(): Tile;
    /** Core's JSON for the tile, a copy. */
    toJSON(): StaticTile;
    get tileId(): string | null;
    set tileId(value: string | null);
    get nodegroupId(): string;
    set nodegroupId(value: string);
    get resourceInstanceId(): string;
    set resourceInstanceId(value: string);
    get parentTileId(): string | null;
    set parentTileId(value: string | null);
    get sortOrder(): number | null;
    set sortOrder(value: number | null);
    get provisionalEdits(): unknown[] | null;
    set provisionalEdits(value: unknown[] | null);
    /** The tile's data by node id: a Map that writes through to the tile. */
    get data(): Map<string, unknown>;
    set data(value: Map<string, unknown> | {
        [nodeId: string]: unknown;
    });
}
/** A resource instance: reads and writes go through to its handle. */
export declare class Resource {
    readonly handle: any;
    constructor(handle: any);
    /** A resource built by core from its JSON. */
    static create(json: Partial<StaticResource>): Resource;
    /** A new resource over a copy of the handle. */
    copy(): Resource;
    /** Core's JSON for the resource, a copy. */
    toJSON(): StaticResource;
    /** A copy of the instance's own fields: set `resourceInstance` to write
     *  edits back. */
    get resourceInstance(): ResourceMetadata;
    set resourceInstance(value: ResourceMetadata | StaticResourceMetadata);
    get metadata(): {
        [key: string]: string;
    };
    set metadata(value: {
        [key: string]: string;
    });
    /** Copies of the tiles, or null if none are loaded: set `tiles` to write
     *  edits back. */
    get tiles(): Tile[] | null;
    /** Replace the tiles; null unloads them. */
    set tiles(value: readonly (Tile | StaticTile)[] | null);
    get tilesLoaded(): boolean;
    /** The tiles, or none if none are loaded. */
    getTiles(): Tile[];
}
/** Resources by id, as core's registry holds them: full resources (with
 *  tiles) or only their summaries. Its other calls are on `handle`. */
export declare class ResourceRegistry {
    readonly handle: any;
    constructor(handle?: any);
    get length(): number;
    get isEmpty(): boolean;
    contains(resourceId: string): boolean;
    hasFull(resourceId: string): boolean;
    /** The full resource, if the registry holds it (not only its summary). */
    getFull(resourceId: string): Resource | null;
    getAllFull(): Resource[];
    getAllFullForGraph(graphId: string): Resource[];
    getFullIdsForGraph(graphId: string): string[];
    getSummary(resourceId: string): ResourceSummary | null;
    /**
     * Related resource `resourceId` as a value cache holds one (`{datatype, id,
     * type, graphId, title, descriptors, meta}`), or null if not known: what a
     * resource-instance value is rendered from without fetching.
     */
    relatedEntry(resourceId: string): RelatedResourceEntry | null;
    getGraphId(resourceId: string): string | null;
    insert(summary: ResourceSummary | StaticResourceSummary): void;
    /** Add resources, keeping each whole (`storeFull`) or as its summary, with
     *  or without its caches; core's defaults when not given. The registry
     *  keeps its own copies: the resources given are left as they were. */
    mergeFromResources(resources: readonly (Resource | StaticResource)[], storeFull?: boolean, includeCaches?: boolean): void;
    /** Parse a business_data file's bytes in core and add its resources (whole,
     *  with their caches, unless told otherwise): each one's id, graph id and
     *  whether it is public, as core gives them. */
    loadFromBusinessDataBytes(bytes: Uint8Array, storeFull?: boolean, includeCaches?: boolean): {
        resourceinstanceid: string;
        graph_id: string;
        isPublic: boolean;
    }[];
    /** For each resource of `graphId` whose `filterNode` value is one of
     *  `filterValues`, its `extractNode` value: core's result. */
    getFilteredTileValues(graphId: string, filterNode: string, filterValues: string[], extractNode: string, flattenLocalized?: boolean, requiredScope?: string): unknown;
    /** Each resource of `graphId` by id, to its `nodeIdentifier` values. */
    getNodeValuesIndex(graphId: string, nodeIdentifier: string): unknown;
    /** Each `nodeIdentifier` value among `graphId`'s resources, to the ids of
     *  the resources holding it. */
    getValueToResourcesIndex(graphId: string, nodeIdentifier: string, flattenLocalized?: boolean): {
        [value: string]: string[];
    };
    memoryStats(): unknown;
    memoryStatsDetailed(): unknown;
    /** Run `targetId`'s Aggregate functions over the registry: core's result. */
    applyAggregateFunctions(targetId: string): unknown;
    /** Fold `addedIds` into `targetId`'s Aggregates: core's result. */
    applyAggregateAdditions(targetId: string, addedIds: string[]): unknown;
    markAggregatePending(targetId: string, count: number): unknown;
    /** As `mergeFromResources`, from the resources' JSON text. */
    mergeFromResourcesJson(resourcesJson: string, storeFull?: boolean, includeCaches?: boolean): void;
    /** Build the resources' caches (descriptors, relationships) against the
     *  registered graph `graphId`, as core does: its result, as the backend
     *  gives it. */
    populateCachesFromJson(resourcesJson: string, graphId: string, enrichRelationships?: boolean, strict?: boolean, recomputeDescriptors?: boolean): unknown;
}
