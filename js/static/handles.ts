/**
 * The wrappers over the handles: the static types core holds in Rust (a
 * graph, a resource, a tile, a resource registry), with the same camelCase
 * API on every backend as ./wrappers gives the JSON types
 * (notes/static-wrapper-design.md). Each is made over a backend's handle,
 * which `handle` gives back for calls into the backend.
 *
 * A graph is a snapshot. It changes by migration (its mutations give a new
 * graph), and in place only by `overrideDescriptorTemplate`. So a `Graph`
 * reads each field from its handle once and keeps it, frozen: `graph.nodes`
 * is the same array of `Node`s on every read, and writing to one throws
 * rather than change a copy the handle never sees. There is one `Graph` per
 * handle (`Graph.from`), so the cache is the handle's.
 *
 * A resource and a tile change in place, so their wrappers read and write
 * through to the handle each time. A resource's `tiles` and
 * `resourceInstance` are copies, wrapped: edit them, then set them to write
 * them back.
 */
import {
  applyGraphMutationsCreate,
  constructStatic,
  createResourceRegistry,
  createStaticGraph,
  createStaticResource,
  createStaticTile,
  parseStaticGraph,
} from '../backend';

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
  meta?: { [key: string]: unknown } | null;
}
import type { StaticGraph, StaticResource, StaticResourceMetadata, StaticResourceSummary, StaticTile, StaticTranslatableString } from './data';
import {
  Card,
  CardsXNodesXWidgets,
  Edge,
  FunctionsXGraphs,
  GraphMeta,
  Node,
  Nodegroup,
  ResourceMetadata,
  ResourceSummary,
  TranslatableString,
} from './wrappers';

/** A handle getter's value as core's JSON: WASM hands back its own objects
 *  for a graph's lists and nested types, which are copied out and freed. */
export function plain(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(plain);
  const native = value as { toJSON?: () => unknown; free?: () => void } | null;
  if (native && typeof native.free === 'function' && typeof native.toJSON === 'function') {
    const json = native.toJSON();
    native.free();
    return json;
  }
  return value === undefined ? null : value;
}

export function deepFreeze<V>(value: V): V {
  if (value !== null && typeof value === 'object' && !Object.isFrozen(value)) {
    Object.freeze(value);
    for (const inner of Object.values(value)) deepFreeze(inner);
  }
  return value;
}

/** The handle's JSON for a wrapper: a wrapper's own, or the JSON given. */
function tileJson(tile: Tile | StaticTile): StaticTile {
  return tile instanceof Tile ? tile.toJSON() : tile;
}

// ---------------------------------------------------------------------------

/** A resource model's graph: read-only, a snapshot of its handle. */
export class Graph {
  private static readonly byHandle = new WeakMap<object, Graph>();

  /** Core's JSON for each field read so far (frozen), and its wrappers. */
  private readonly fields = new Map<keyof StaticGraph, unknown>();
  private readonly wrapped = new Map<keyof StaticGraph, unknown>();
  private whole: StaticGraph | null = null;
  private byAlias: Map<string, Node> | null = null;
  private byId: Map<string, Node> | null = null;
  private nodegroupById: Map<string, Nodegroup> | null = null;
  private childEdges: Map<string, Edge[]> | null = null;
  private freed = false;

  private constructor(readonly handle: any) {}

  /** The graph over a backend's graph handle: one per handle. */
  static from(handle: any): Graph {
    let graph = Graph.byHandle.get(handle);
    if (!graph) {
      graph = new Graph(handle);
      Graph.byHandle.set(handle, graph);
    }
    return graph;
  }

  /** A graph read by core from its JSON text: a graph, or `{graph: [...]}`. */
  static fromJson(text: string): Graph {
    return Graph.from(parseStaticGraph(text));
  }

  /** A graph built by core from its JSON. */
  static create(json: StaticGraph): Graph {
    return Graph.from(createStaticGraph(json));
  }

  /**
   * A new graph with only its root node, built by core (its `CreateGraph`
   * mutation), as Python's `StaticGraph.new`: add to it with a
   * `GraphMutator`. Its id is made from its name unless `graphId` is given;
   * a branch's root is a collector. Published (stamped with a publication)
   * unless `published` is false.
   */
  static new(params: NewGraphParams, published: boolean = true): Graph {
    return Graph.from(applyGraphMutationsCreate(JSON.stringify({
      mutations: [{
        // Core's mutation name (as GraphMutator's `mutation(kind, ...)`).
        ['CreateGraph']: {
          name: params.name,
          is_resource: params.isResource,
          root_alias: params.rootAlias,
          root_ontology_class: params.rootOntologyClass ?? null,
          graph_id: params.graphId,
          author: params.author,
          description: params.description,
          ontology_id: params.ontologyId ?? null,
        },
      }],
      options: { skip_publication: !published },
    })));
  }

  /** A field's JSON: the handle's getter's, else the whole graph's. */
  private field<V>(key: keyof StaticGraph): V {
    if (!this.fields.has(key)) {
      const value = key in this.handle ? plain(this.handle[key]) : (this.toJSON()[key] ?? null);
      this.fields.set(key, deepFreeze(value));
    }
    return this.fields.get(key) as V;
  }

  /** A field's wrapper (or list of them), made on first read and kept. */
  private wrap<J, W>(key: keyof StaticGraph, make: (json: J) => W): W | null {
    if (!this.wrapped.has(key)) {
      const json = this.field<J | null>(key);
      this.wrapped.set(key, json === null ? null : make(json));
    }
    return this.wrapped.get(key) as W | null;
  }

  private list<J extends object, W>(key: keyof StaticGraph, Wrapper: new (json: J) => W): readonly W[] | null {
    return this.wrap<J[], readonly W[]>(key, (items) => Object.freeze(items.map((item) => new Wrapper(item))));
  }

  /** Core's JSON for the whole graph, frozen: read once, on first need. */
  toJSON(): StaticGraph {
    if (this.whole === null) {
      this.whole = deepFreeze(plain(this.handle.toJSON()) as StaticGraph);
    }
    return this.whole;
  }

  /** A new graph over a copy of the handle. */
  copy(): Graph {
    return Graph.from(this.handle.copy());
  }

  /**
   * Release the backend's graph now, rather than when it's collected. On
   * WASM a graph lives in the module's memory, which the JS collector
   * doesn't count, so it sees no reason to collect a graph however many
   * are parsed: a job parsing graphs in a loop should free each once done
   * (or parse each once and reuse it). A model, registry or manager built
   * from the graph holds its own copy, and stays usable; this graph's
   * fields already read stay readable, and anything else throws. A NAPI
   * graph is the collector's: a no-op. Freeing twice is a no-op.
   */
  free(): void {
    if (this.freed) return;
    this.freed = true;
    Graph.byHandle.delete(this.handle);
    this.handle.free?.();
  }

  /** Override the descriptor template for `descriptorType` (`name`, `slug`,
   *  `description`, `map_popup`) in place, for this graph only: unrecorded,
   *  where a migration's change is the `SetDescriptorTemplate` mutation. */
  overrideDescriptorTemplate(descriptorType: string, template: string): void {
    this.handle.overrideDescriptorTemplate(descriptorType, template);
    this.fields.clear();
    this.wrapped.clear();
    this.whole = null;
    this.byAlias = this.byId = this.nodegroupById = this.childEdges = null;
  }

  /** The graph's tree of aliases, as core gives it. */
  schema(): unknown {
    return this.handle.getSchema();
  }

  /** Register the graph in core's graph registry. */
  register(): void {
    this.handle.register();
  }

  /** The node with this id, if there is one. */
  getNode(nodeId: string): Node | null {
    if (!this.byId) {
      this.byId = new Map(this.nodes.map((n) => [n.nodeId, n]));
    }
    return this.byId.get(nodeId) ?? null;
  }

  /** The node with this alias, if there is one. */
  getNodeByAlias(alias: string): Node | null {
    if (!this.byAlias) {
      this.byAlias = new Map(this.nodes.flatMap((n) => (n.alias === null ? [] : [[n.alias, n]])));
    }
    return this.byAlias.get(alias) ?? null;
  }

  /** The nodegroup with this id, if there is one. */
  getNodegroup(nodegroupId: string): Nodegroup | null {
    if (!this.nodegroupById) {
      this.nodegroupById = new Map(this.nodegroups.map((ng) => [ng.nodegroupId, ng]));
    }
    return this.nodegroupById.get(nodegroupId) ?? null;
  }

  /** The edges from a node to its children. */
  getChildEdges(nodeId: string): readonly Edge[] {
    if (!this.childEdges) {
      this.childEdges = new Map();
      for (const edge of this.edges) {
        const children = this.childEdges.get(edge.domainNodeId) ?? [];
        children.push(edge);
        this.childEdges.set(edge.domainNodeId, children);
      }
    }
    return this.childEdges.get(nodeId) ?? [];
  }

  /** The graph's metadata, as core reads a graph as one: counts for its
   *  lists, its other fields kept. */
  get meta(): GraphMeta {
    return new GraphMeta(constructStatic('graph_meta', this.toJSON()));
  }

  get graphId(): string { return this.field('graphid'); }
  get author(): string | null { return this.field('author'); }
  get cards(): readonly Card[] | null { return this.list('cards', Card); }
  get cardsXNodesXWidgets(): readonly CardsXNodesXWidgets[] | null {
    return this.list('cards_x_nodes_x_widgets', CardsXNodesXWidgets);
  }
  get color(): string | null { return this.field('color'); }
  get config(): unknown { return this.field('config'); }
  get deploymentDate(): string | null { return this.field('deploymentdate'); }
  get deploymentFile(): string | null { return this.field('deploymentfile'); }
  get description(): TranslatableString | null {
    return this.wrap('description', (json: StaticTranslatableString) => new TranslatableString(json));
  }
  get edges(): readonly Edge[] { return this.list('edges', Edge) ?? []; }
  get functionsXGraphs(): readonly FunctionsXGraphs[] | null { return this.list('functions_x_graphs', FunctionsXGraphs); }
  get groupPermissions(): unknown { return this.field('group_permissions'); }
  get hasUnpublishedChanges(): boolean | null { return this.field('has_unpublished_changes'); }
  get iconClass(): string | null { return this.field('iconclass'); }
  get isActive(): boolean | null { return this.field('is_active'); }
  get isCopyImmutable(): boolean | null { return this.field('is_copy_immutable'); }
  get isEditable(): boolean | null { return this.field('is_editable'); }
  get isResource(): boolean | null { return this.field('isresource'); }
  get jsonLdContext(): string | null { return this.field('jsonldcontext'); }
  get name(): TranslatableString {
    return this.wrap('name', (json: StaticTranslatableString) => new TranslatableString(json))!;
  }
  get nodegroups(): readonly Nodegroup[] { return this.list('nodegroups', Nodegroup) ?? []; }
  get nodes(): readonly Node[] { return this.list('nodes', Node) ?? []; }
  /** One id reads as a string, several as a list, as core writes them. */
  get ontologyId(): string | string[] | null { return this.field('ontology_id'); }
  /** Kept as Arches wrote it. */
  get publication(): { [key: string]: unknown } | null { return this.field('publication'); }
  get relatableResourceModelIds(): readonly string[] { return this.field('relatable_resource_model_ids'); }
  get resource2ResourceConstraints(): readonly unknown[] | null { return this.field('resource_2_resource_constraints'); }
  get resourceInstanceLifecycle(): unknown { return this.field('resource_instance_lifecycle'); }
  get root(): Node { return this.wrap('root', (json: any) => new Node(json))!; }
  get slug(): string | null { return this.field('slug'); }
  get sourceIdentifierId(): string | null { return this.field('source_identifier_id'); }
  get spatialViews(): unknown { return this.field('spatial_views'); }
  get subtitle(): TranslatableString | null {
    return this.wrap('subtitle', (json: StaticTranslatableString) => new TranslatableString(json));
  }
  get templateId(): string | null { return this.field('template_id'); }
  get userPermissions(): unknown { return this.field('user_permissions'); }
  get version(): string | null { return this.field('version'); }
}

// ---------------------------------------------------------------------------

/** A tile of a resource: reads and writes go through to its handle. */
export class Tile {
  constructor(readonly handle: any) {}

  /** A tile built by core from its JSON. */
  static create(json: Partial<StaticTile>): Tile {
    return new Tile(createStaticTile(json));
  }

  /** A new tile over a copy of this one's JSON. */
  copy(): Tile {
    return Tile.create(structuredClone(this.toJSON()));
  }

  /** Core's JSON for the tile, a copy. */
  toJSON(): StaticTile {
    return this.handle.toJSON();
  }

  get tileId(): string | null { return this.handle.tileid ?? null; }
  set tileId(value: string | null) { this.handle.tileid = value; }
  get nodegroupId(): string { return this.handle.nodegroup_id; }
  set nodegroupId(value: string) { this.handle.nodegroup_id = value; }
  get resourceInstanceId(): string { return this.handle.resourceinstance_id; }
  set resourceInstanceId(value: string) { this.handle.resourceinstance_id = value; }
  get parentTileId(): string | null { return this.handle.parenttile_id ?? null; }
  set parentTileId(value: string | null) { this.handle.parenttile_id = value; }
  get sortOrder(): number | null { return this.handle.sortorder ?? null; }
  set sortOrder(value: number | null) { this.handle.sortorder = value; }
  get provisionalEdits(): unknown[] | null { return this.handle.provisionaledits ?? null; }
  set provisionalEdits(value: unknown[] | null) { this.handle.provisionaledits = value; }
  /** The tile's data by node id: a Map that writes through to the tile. */
  get data(): Map<string, unknown> { return this.handle.data; }
  set data(value: Map<string, unknown> | { [nodeId: string]: unknown }) { this.handle.data = value; }
}

// ---------------------------------------------------------------------------

/** A resource instance: reads and writes go through to its handle. */
export class Resource {
  private freed = false;

  constructor(readonly handle: any) {}

  /** A resource built by core from its JSON. */
  static create(json: Partial<StaticResource>): Resource {
    return new Resource(createStaticResource(json));
  }

  /** A new resource over a copy of the handle. */
  copy(): Resource {
    return new Resource(this.handle.copy());
  }

  /** Core's JSON for the resource, a copy. */
  toJSON(): StaticResource {
    return plain(this.handle.toJSON()) as StaticResource;
  }

  /** A copy of the instance's own fields: set `resourceInstance` to write
   *  edits back. */
  get resourceInstance(): ResourceMetadata {
    return new ResourceMetadata(plain(this.handle.resourceinstance) as StaticResourceMetadata);
  }
  set resourceInstance(value: ResourceMetadata | StaticResourceMetadata) {
    this.handle.resourceinstance = value instanceof ResourceMetadata ? value.toJSON() : value;
  }
  get metadata(): { [key: string]: string } { return plain(this.handle.metadata) as { [key: string]: string }; }
  set metadata(value: { [key: string]: string }) { this.handle.metadata = value; }
  /** Copies of the tiles, or null if none are loaded: set `tiles` to write
   *  edits back. */
  get tiles(): Tile[] | null {
    const tiles = this.handle.tiles;
    return tiles === null || tiles === undefined ? null : tiles.map((tile: any) => new Tile(tile));
  }
  /** Replace the tiles; null unloads them. */
  set tiles(value: readonly (Tile | StaticTile)[] | null) {
    this.handle.tiles = value === null ? null : value.map(tileJson);
  }
  get tilesLoaded(): boolean { return this.handle.tilesLoaded; }

  /** The tiles, or none if none are loaded. */
  getTiles(): Tile[] {
    return this.tiles ?? [];
  }

  /**
   * Release the backend's resource now, rather than when it's collected,
   * as `Graph.free`: on WASM the collector doesn't count it, so a job
   * parsing resources in a loop should free each once done. An instance
   * made from it (`fromStaticResource`) may still read it, to load tiles:
   * free it after the instance (`instance.$.free()`). A registry holds its
   * own copies. Anything read afterwards throws; a NAPI resource is the
   * collector's: a no-op. Freeing twice is a no-op.
   */
  free(): void {
    if (this.freed) return;
    this.freed = true;
    this.handle.free?.();
  }
}

// ---------------------------------------------------------------------------

/** Resources by id, as core's registry holds them: full resources (with
 *  tiles) or only their summaries. Its other calls are on `handle`. */
export class ResourceRegistry {
  constructor(readonly handle: any = createResourceRegistry()) {}

  get length(): number { return this.handle.length; }
  get isEmpty(): boolean { return this.handle.isEmpty; }

  contains(resourceId: string): boolean {
    return this.handle.contains(resourceId);
  }

  hasFull(resourceId: string): boolean {
    return this.handle.hasFull(resourceId);
  }

  /** The full resource, if the registry holds it (not only its summary). */
  getFull(resourceId: string): Resource | null {
    const resource = this.handle.getFull(resourceId);
    return resource ? new Resource(resource) : null;
  }

  getAllFull(): Resource[] {
    return this.handle.getAllFull().map((resource: any) => new Resource(resource));
  }

  getAllFullForGraph(graphId: string): Resource[] {
    return this.handle.getAllFullForGraph(graphId).map((resource: any) => new Resource(resource));
  }

  getFullIdsForGraph(graphId: string): string[] {
    return this.handle.getFullIdsForGraph(graphId);
  }

  getSummary(resourceId: string): ResourceSummary | null {
    const summary = plain(this.handle.getSummary(resourceId)) as StaticResourceSummary | null;
    return summary ? new ResourceSummary(summary) : null;
  }

  /**
   * Related resource `resourceId` as a value cache holds one (`{datatype, id,
   * type, graphId, title, descriptors, meta}`), or null if not known: what a
   * resource-instance value is rendered from without fetching.
   */
  relatedEntry(resourceId: string): RelatedResourceEntry | null {
    return (plain(this.handle.relatedEntry(resourceId)) as RelatedResourceEntry | null) ?? null;
  }

  getGraphId(resourceId: string): string | null {
    return this.handle.getGraphId(resourceId) ?? null;
  }

  insert(summary: ResourceSummary | StaticResourceSummary): void {
    this.handle.insert(summary instanceof ResourceSummary ? summary.toJSON() : summary);
  }

  /** Add resources, keeping each whole (`storeFull`) or as its summary, with
   *  or without its caches; core's defaults when not given. The registry
   *  keeps its own copies: the resources given are left as they were. */
  mergeFromResources(
    resources: readonly (Resource | StaticResource)[],
    storeFull?: boolean,
    includeCaches?: boolean,
  ): void {
    this.handle.mergeFromResources(
      resources.map((r) => (r instanceof Resource ? r : Resource.create(r)).handle),
      storeFull,
      includeCaches,
    );
  }

  /** Parse a business_data file's bytes in core and add its resources (whole,
   *  with their caches, unless told otherwise): each one's id, graph id and
   *  whether it is public, as core gives them. */
  loadFromBusinessDataBytes(
    bytes: Uint8Array,
    storeFull?: boolean,
    includeCaches?: boolean,
  ): { resourceinstanceid: string; graph_id: string; isPublic: boolean }[] {
    return this.handle.loadFromBusinessDataBytes(bytes, storeFull, includeCaches);
  }

  /** For each resource of `graphId` whose `filterNode` value is one of
   *  `filterValues`, its `extractNode` value: core's result. */
  getFilteredTileValues(
    graphId: string,
    filterNode: string,
    filterValues: string[],
    extractNode: string,
    flattenLocalized?: boolean,
    requiredScope?: string,
  ): unknown {
    return this.handle.getFilteredTileValues(
      graphId, filterNode, filterValues, extractNode, flattenLocalized, requiredScope,
    );
  }

  /** Each resource of `graphId` by id, to its `nodeIdentifier` values. */
  getNodeValuesIndex(graphId: string, nodeIdentifier: string): unknown {
    return this.handle.getNodeValuesIndex(graphId, nodeIdentifier);
  }

  /** Each `nodeIdentifier` value among `graphId`'s resources, to the ids of
   *  the resources holding it. */
  getValueToResourcesIndex(
    graphId: string,
    nodeIdentifier: string,
    flattenLocalized?: boolean,
  ): { [value: string]: string[] } {
    return plain(this.handle.getValueToResourcesIndex(graphId, nodeIdentifier, flattenLocalized)) as {
      [value: string]: string[];
    };
  }

  memoryStats(): unknown {
    return this.handle.memoryStats();
  }

  memoryStatsDetailed(): unknown {
    return this.handle.memoryStatsDetailed();
  }

  /** Run `targetId`'s Aggregate functions over the registry: core's result. */
  applyAggregateFunctions(targetId: string): unknown {
    return this.handle.applyAggregateFunctions(targetId);
  }

  /** Fold `addedIds` into `targetId`'s Aggregates: core's result. */
  applyAggregateAdditions(targetId: string, addedIds: string[]): unknown {
    return this.handle.applyAggregateAdditions(targetId, addedIds);
  }

  markAggregatePending(targetId: string, count: number): unknown {
    return this.handle.markAggregatePending(targetId, count);
  }

  /** As `mergeFromResources`, from the resources' JSON text. */
  mergeFromResourcesJson(resourcesJson: string, storeFull?: boolean, includeCaches?: boolean): void {
    this.handle.mergeFromResourcesJson(resourcesJson, storeFull, includeCaches);
  }

  /** Build the resources' caches (descriptors, relationships) against the
   *  registered graph `graphId`, as core does: its result, as the backend
   *  gives it. */
  populateCachesFromJson(
    resourcesJson: string,
    graphId: string,
    enrichRelationships?: boolean,
    strict?: boolean,
    recomputeDescriptors?: boolean,
  ): unknown {
    return this.handle.populateCachesFromJson(resourcesJson, graphId, enrichRelationships, strict, recomputeDescriptors);
  }
}
