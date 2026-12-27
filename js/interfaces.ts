import { StaticCollection } from "./static-types";
import type { GraphMeta, Node, Nodegroup, ResourceDescriptors } from "./static/wrappers";
import type { StaticTile as StaticTileJson } from "./static/data";
import type { RelatedResourceEntry, Resource, Tile } from "./static/handles";
import { AttrPromise } from "./utils";

/**
 * A resource's value cache (`__cache`), as core builds it: what its values
 * need to be rendered without fetching, each kept once. Related resources
 * by id; the concepts it uses, by collection (only those, not whole
 * collections); extension entries by store and key.
 */
interface ValueCacheTables {
  resources: { [resourceId: string]: RelatedResourceEntry };
  concepts: { [collectionId: string]: { id: string; name: unknown; concepts: unknown[] } };
  extensions: { [store: string]: { [key: string]: unknown } };
}

type ResourceInstanceViewModelConstructor<T extends IRIVM<T>> =
  new (
    id: string,
    modelWrapper: IModelWrapper<T> | null,
    instanceWrapperFactory: ((rivm: T) => IInstanceWrapper<T>) | null,
    cacheEntry: object | null
  ) => T;

interface IRIVM<T extends IRIVM<T>> {
  [key: string]: any;
  id: string
  then: undefined;
  $: IInstanceWrapper<T> | null;
  __: IModelWrapper<T> | null;
  __parentPseudo: IPseudo | undefined;
}

interface IStringKeyedObject {
  [key: string | symbol]: any
}

/**
 * The `meta` a caller keeps with a related resource in a value cache, given
 * the resource's entry (`null` or `undefined` for none).
 */
type GetMeta =
  | ((entry: RelatedResourceEntry) => IStringKeyedObject | null | undefined | Promise<IStringKeyedObject | null | undefined>)
  | undefined;

/**
 * Conditional permission rule for filtering tiles by data values.
 * Tiles are permitted if the value at `path` is in the `allowed` set.
 */
interface ConditionalPermission {
  /** JSON path to evaluate (e.g., ".data.uuid.field.name") */
  path: string;
  /** Set of allowed values - tile is permitted if value at path is in this set */
  allowed: string[];
}

/** Permission value: boolean for simple allow/deny, or conditional rule */
type PermissionValue = boolean | ConditionalPermission;

interface IViewModel {
  _: IViewModel | undefined | Promise<IViewModel | null>;
  __parentPseudo: IPseudo | undefined;
  forJson(): {[key: string]: any} | {[key: string]: any}[] | string | number | boolean | null;
  // static __create(
  //   tile: Tile,
  //   node: Node,
  //   value: any,
  //   cacheEntry: IViewModel | null
  // ): Promise<IViewModel | null>;
}

interface IInstanceWrapper<T extends IRIVM<T>> {
  resource?: Resource | null | false;
  model: IModelWrapper<T>;
  /** The backend's instance wrapper (WASM's or NAPI's), which holds the
   *  resource's tiles and pseudos in core. */
  handle: any;
  getDescriptors(update?: boolean): ResourceDescriptors;
  loadNodes(aliases: Array<string>): Promise<void>;
  fetchNodegroupTiles(nodegroupId: string | null): Promise<void>;
  ensureTilesLoaded(): Promise<void>;
  fetchNodegroups(nodegroupIds: string[]): Promise<void>;
  assign(tile: Tile | null, node: Node | null, key: string, value: any): void;
  pendingValue(tileId: string | null | undefined, key: string): { value: any } | undefined;
  setPendingValue(tileId: string | null | undefined, key: string, value: any): void;
  recordEdit(op: any): number;
  hasPendingEdits(): boolean;
  commitEdits(): { upserted: StaticTileJson[]; removed: string[] };
  discardEdits(): void;
  allEntries(): MapIterator<[string, Array<IPseudo> | false | null]>;
  setOrmAttribute(key: string, value: any): Promise<void>;
  getOrmAttribute(key: string): Promise<any>;
  getValueCache(build: boolean, getMeta: GetMeta): Promise<ValueCacheTables | undefined>;
  getRoot(): Promise<IPseudo | undefined>;
  getRootViewModel(): Promise<IStringKeyedObject>;
  populate(lazy: boolean): Promise<void>;
  // Direct Rust delegation methods (replaces ValueList)
  retrievePseudo(key: string, dflt?: any, raiseError?: boolean): Promise<Array<IPseudo> | null>;
  hasPseudo(key: string): Promise<boolean>;
  setPseudo(key: string, value: any): void;
  setDefaultPseudo(key: string, value: any): Promise<any>;
};


class INodeConfig {
};

interface IWKRM {
  readonly modelName: string;
  readonly modelClassName: string;
  readonly graphId: string;
  readonly meta: GraphMeta;
};

/**
 * Backend interface for graph schema operations.
 * Implemented by both WASMResourceModelWrapper and NapiResourceModelWrapper.
 *
 * This is the contract that the TS ResourceModelWrapper delegates to.
 * WASM returns JS Maps from getters; NAPI returns plain objects.
 * The TS layer normalizes to Maps via the ResourceModelWrapper property getters.
 */
interface IModelWrapperBackend {
  // Node/edge/nodegroup cache getters (may return Map or plain object). The
  // nodes and nodegroups are the backend's own (WASM's classes, NAPI's core
  // JSON): ResourceModelWrapper wraps them as `Node`s and `Nodegroup`s.
  graph: any;
  readonly nodes: Map<string, unknown> | Record<string, unknown> | null;
  readonly nodesByAlias: Map<string, unknown> | Record<string, unknown> | null;
  readonly edges: Map<string, string[]> | Record<string, string[]> | null;
  readonly nodegroups: Map<string, unknown> | Record<string, unknown> | null;

  // Build / lifecycle
  buildNodes(): void;
  getGraphId(): string;
  /** This wrapper's own core model id (its permissions and prunes). */
  readonly modelId: string;

  // Node accessors
  getRootNode(): unknown;
  getNodeObjects(): Map<string, unknown> | Record<string, unknown>;
  getNodeObjectsByAlias(): Map<string, unknown> | Record<string, unknown>;
  getNodeObjectFromAlias(alias: string): unknown;
  getNodeObjectFromId(id: string): unknown;
  getChildNodes(nodeId: string): Map<string, unknown> | Record<string, unknown>;
  getChildNodeAliases(nodeId: string): string[];
  getNodeIdFromAlias(alias: string): string;
  /** The model's tree of aliases: core's. */
  asTree(): {[key: string]: any};

  // Edge/nodegroup accessors
  getEdges(): Map<string, string[]> | Record<string, string[]>;
  getNodegroupObjects(): Map<string, unknown> | Record<string, unknown>;
  getNodegroupIds(): string[];
  getNodegroupName(nodegroupId: string): string;

  // Permissions
  setPermittedNodegroups(permissions: any): void;
  getPermittedNodegroups(): Record<string, PermissionValue>;
  isNodegroupPermitted(nodegroupId: string, tile?: unknown): boolean;
  setDefaultAllowAllNodegroups?(defaultAllow: boolean): void;

  // Graph pruning
  pruneGraph(keepFunctions?: string[]): void;

  // PseudoNode creation (on WASM and NAPI)
  createPseudoNode(alias?: string | null): any;
  createPseudoNodeChild(childNode: string, parent: any): any;
};

interface IModelWrapper<T extends IRIVM<T>> {
  all(params: { limit?: number; lazy?: boolean } | undefined): Promise<Array<T>>;
  // Supports both boolean and conditional permission rules
  getPermittedNodegroups(): Map<string | null, PermissionValue>;
  isNodegroupPermitted(nodegroupId: string, tile: Tile | null): boolean;
  getChildNodes(nodeId: string): Map<string, Node>;
  getChildNodeAliases(nodeId: string): string[];
  getNodeObjectsByAlias(): Map<string, Node>;
  getNodeObjectFromAlias(alias: string): Node;
  getNodeObjects(): Map<string, Node>;
  getNodegroupObjects(): Map<string, Nodegroup>;
  getEdges(): Map<string, string[]>;
  wkrm: IWKRM;
  getNodegroupName(nodegroupId: string): string;
};

interface IReferenceDataManager {
  retrieveCollection(id: string): Promise<StaticCollection>;
};

interface IPseudo {
  parentValue: IPseudo | null;
  getValue(): AttrPromise<IViewModel | null | Array<IViewModel>>;
  forJson(): {[key: string]: any} | {[key: string]: any}[] | string | number | boolean | null;
  isIterable(): boolean;
  tile: any;
  node: any;
  describeField: () => string;
  describeFieldGroup: () => string;
}

// A semantic node's view model. (Its `update` was declared but never
// implemented: core sets children, through edits or tree-to-tiles.)
type ISemantic = IViewModel;

interface IGraphManager {
  getResource<T extends IRIVM<T>>(resourceId: string, lazy: boolean): Promise<T>;
}

// A render by core's renderers (core's `RenderRequest`): where to start,
// how deep, the language, and how to link. Keys are taken in camelCase or
// snake_case.
interface RenderRequest {
  /** The start node, by alias or id (default: the root). */
  node?: string;
  /** The tile of the start node's value, where the node repeats. */
  tile?: string;
  /** How far below the start node (default 50; renderValue is 0). */
  maxDepth?: number;
  /** Default: the current language. */
  language?: string;
  /** URL templates per link kind, `{field}` from the link's request. */
  templates?: {
    /** By graph id, `"*"` for any other graph. */
    resource?: { [graphId: string]: string };
    concept?: string;
    domainValue?: string;
    node?: string;
    geojson?: string;
  };
  /** What GeoJSON links name (default: this resource's id). */
  resourceId?: string;
  /**
   * The elements format's tag prefix (default `az`: `<az-node>`, ...): a
   * lowercase letter, then lowercase letters and digits.
   */
  elementPrefix?: string;
}

/** What `renderResource` gives: the tree (default), or a renderer's output. */
type RenderFormat = 'tree' | 'markdown' | 'flat_markdown' | 'elements' | 'value';

/** A link from a resource to another (core's `ResourceLink`), null where unknown. */
interface ResourceLink {
  from: string;
  to: string;
  toGraph: string | null;
  /** The node holding the value, by id. */
  node: string;
  alias: string | null;
  tile: string | null;
  property: string | null;
  inverseProperty: string | null;
}

export type { ConditionalPermission, PermissionValue, ISemantic, ResourceInstanceViewModelConstructor, GetMeta, ValueCacheTables, IInstanceWrapper, IModelWrapper, IModelWrapperBackend, IRIVM, IWKRM, IStringKeyedObject, IReferenceDataManager, IViewModel, IPseudo, INodeConfig, IGraphManager, RenderRequest, RenderFormat, ResourceLink };
