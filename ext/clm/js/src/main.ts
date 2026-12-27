import { RDM, nodeConfig, utils, viewModels, registerExtensionHandler, registerExtensionMutation, wasmReady, getBackend, extensionWasmLoader } from "alizarin";
import type { interfaces, staticTypes, ExtensionWasmSource } from "alizarin";
import initClmWasm, {
  renderReferenceDisplay,
  referenceNodeConfig,
  referenceDisplayAsList,
  rewriteReferenceConcepts,
  referenceDeclarations,
  coerceReference,
  coerceReferenceJson,
  renderReferenceDisplayJson,
  resolveReferenceMarkers,
  referenceIndexSpec,
  referenceRenderLeavesJson,
  buildItemUri,
  referenceChangeCollection,
  setClmBaseUri as setWasmClmBaseUri,
  getClmBaseUri as getWasmClmBaseUri,
  clearClmBaseUri as clearWasmClmBaseUri,
} from "../../wasm/pkg/alizarin_clm_wasm";
type IPseudo = interfaces.IPseudo;
type IViewModel = interfaces.IViewModel;
// The ORM's tile: a Tile over core's handle.
type StaticTile = staticTypes.Tile;
// The ORM's node: core's JSON, read camelCase.
type StaticNode = staticTypes.Node;

// =============================================================================
// CLM Reference Helpers
// =============================================================================
// These functions convert SKOS concepts to CLM StaticReference format.
// They work with StaticCollection without modifying the core type.

interface StaticReferenceData {
  labels: Array<{
    id: string;
    language_id: string;
    list_item_id: string;
    value: string;
    valuetype_id: string;
  }>;
  list_id: string;
  uri: string;
  id: string;
}

/**
 * Get a CLM-compatible reference value by concept ID from a collection.
 */
function getReferenceValueFromCollection(collection: any, conceptId: string): StaticReferenceData | null {
  const concept = collection.__allConcepts?.[conceptId];
  if (!concept) {
    return null;
  }

  // Convert SKOS concept to CLM StaticReference format
  const labels = [];
  for (const [langId, prefLabel] of Object.entries(concept.prefLabels || {})) {
    const pLabel = prefLabel as any;
    labels.push({
      id: pLabel.id,
      language_id: langId,
      list_item_id: concept.id,
      value: pLabel.value,
      valuetype_id: 'prefLabel'
    });
  }

  return {
    labels,
    list_id: collection.id,
    // Its own URI, or one built on the base URI by clm's Rust, as on every backend.
    uri: concept.source || (requireClmWasm(), buildItemUri(concept.id)),
    id: concept.id
  };
}

// =============================================================================
// The clm WASM module, and its base URI
// =============================================================================

// The clm WASM: `alizarin_clm_wasm_bg.wasm` beside this bundle (fetched in a
// browser, read in Node), unless setWasmURL names another source; the
// `/inline` build gives its bytes. Loaded once core's is.
const wasm = extensionWasmLoader("@alizarin/clm", initClmWasm, import.meta.url, [
  "alizarin_clm_wasm_bg.wasm",
  "../../wasm/pkg/alizarin_clm_wasm_bg.wasm",
]);
const clmWasmLoaded = wasmReady.then(() => wasm.load());

/**
 * Where the clm WASM comes from, before it loads (as core's `setWasmURL`):
 * call it straight after importing.
 */
const setWasmURL: (source: ExtensionWasmSource) => void = wasm.setWasmURL;

/** Refuse, clearly, a use of the clm WASM before it has loaded. */
function requireClmWasm(): void {
  if (!wasm.loaded) {
    throw new Error("@alizarin/clm's WASM has not loaded yet: await its `ready` first");
  }
}

/**
 * A base URI set before the WASM has loaded (null: cleared), applied to it
 * once loaded; undefined when none was.
 */
let pendingBaseUri: string | null | undefined;

/** The NAPI ext, when that backend is in use (see the end of this module). */
let napiExt: { setClmBaseUri(uri: string): void; clearClmBaseUri(): void } | null = null;

/**
 * Set the base URI reference item URIs are built on, e.g. Arches'
 * `PUBLIC_SERVER_ADDRESS` + `plugins/controlled-list-manager/item/`: for the
 * view models here and, on the NAPI backend, for core's marker resolution. As
 * Python's `alizarin_clm.set_clm_base_uri`.
 */
function setClmBaseUri(uri: string): void {
  if (wasm.loaded) {
    setWasmClmBaseUri(uri);
  } else {
    pendingBaseUri = uri;
  }
  napiExt?.setClmBaseUri(uri);
}

/** The base URI set with {@link setClmBaseUri}, or null. */
function getClmBaseUri(): string | null {
  return wasm.loaded ? getWasmClmBaseUri() ?? null : pendingBaseUri ?? null;
}

/** Clear the base URI, back to clm's default. */
function clearClmBaseUri(): void {
  if (wasm.loaded) {
    clearWasmClmBaseUri();
  } else {
    pendingBaseUri = null;
  }
  napiExt?.clearClmBaseUri();
}

/**
 * Get a CLM-compatible reference value by label string from a collection.
 * Performs case-insensitive label matching with whitespace trimming.
 */
function getReferenceValueByLabelFromCollection(collection: any, label: string): StaticReferenceData | null {
  // Find concept by matching any prefLabel value (case-insensitive, trimmed)
  const trimmedLabel = label.trim().toLowerCase();
  const values = collection.__values || {};
  const matchingValue = Object.values(values).find(
    (value: any) => value.value?.trim().toLowerCase() === trimmedLabel
  ) as any;

  if (!matchingValue || !matchingValue.__concept) {
    return null;
  }

  return getReferenceValueFromCollection(collection, matchingValue.__concept.id);
}

// =============================================================================

// Register extension handlers after WASM is ready
const wasmRegistered = clmWasmLoaded.then(() => {
  if (typeof pendingBaseUri === "string") {
    setWasmClmBaseUri(pendingBaseUri);
  } else if (pendingBaseUri === null) {
    clearWasmClmBaseUri();
  }
  pendingBaseUri = undefined;

  // The 'reference' datatype handles both single and multi-value references
  // (the latter is configured via the node's `multiValue` config flag). There is
  // no separate 'reference-list' datatype in Arches. Display rendering delegates
  // to alizarin-clm-core (WASM) — one source of truth shared with the napi/python
  // backends, including tolerance of unresolved __needs_rdm_label_lookup markers.
  registerExtensionHandler('reference', {
    // Coercion is the native handlers' own (alizarin_clm_core), so WASM takes
    // and refuses the same values NAPI and Python do.
    coerce: (value: unknown, config: unknown) => coerceReference(value, config),
    // The same over JSON text, which the host uses when it has it: the
    // value goes straight from core to the WASM and back, with no JS object
    // built between them (coerce and renderDisplay stay, for an older host).
    coerceJson: (value: string, config: string | null) => coerceReferenceJson(value, config),
    renderDisplayJson: (tileData: string | null, language: string) =>
      renderReferenceDisplayJson(tileData, language) ?? null,
    // Its markers resolve to references as the native handlers' do, the
    // concepts looked up through the host's `lookups` (the call's caches); a
    // bare id in the node's collection (`config`).
    resolveMarkers: (tileData: unknown, language: string, lookups: unknown, config: unknown) =>
      resolveReferenceMarkers(tileData, language, lookups, config ?? null),
    renderDisplay: (tileData: unknown, language: string) =>
      renderReferenceDisplay(tileData, language) ?? null,
    // The reference node config, supplied to core at runtime (core models only
    // its own datatypes). Same Rust as the napi/python handlers.
    nodeConfig: (config: unknown) => referenceNodeConfig(config),
    displayAsList: (config: unknown) => referenceDisplayAsList(config),
    // Its concepts, as the native handlers' index_spec gives them: core caches
    // them in a resource's __cache from it.
    indexSpec: (value: unknown, config: unknown) => referenceIndexSpec(value, config ?? null),
    // Each reference as a concept_value leaf for core's renderers to link, as
    // the native handlers' render_leaves gives it: a node's values in one
    // call, as JSON text from core's WASM to CLM's and back.
    renderLeavesJson: (valuesJson: string, language: string, configJson: string | null) =>
      referenceRenderLeavesJson(valuesJson, language, configJson ?? undefined),
    // A realignment that deletes or relabels a list item rewrites the
    // references holding it, as the native handlers' rewrite_concepts does.
    rewriteConcepts: (value: unknown, _config: unknown, rewrite: unknown) =>
      rewriteReferenceConcepts(value, rewrite),
    // A reference value is a list; its widget. The native handlers' own
    // declarations (alizarin_clm_core::DECLARATIONS).
    declarations: referenceDeclarations(),
  });
  // Pointing a reference node at another list: the same Rust as the native
  // mutation, which @alizarin/clm-napi registers on the NAPI backend.
  if (getBackend() !== "napi") {
    registerExtensionMutation(
      "clm.reference_change_collection",
      (graph: unknown, params: unknown) => referenceChangeCollection(graph, params),
      "AlwaysConformant",
    );
  }
});

/**
 * A reference node's config, as `nodeConfigManager.retrieve` returns it. Built
 * from what the reference handler supplies:
 * `{controlledList, rdmCollection, multiValue, collectionId}`.
 */
class StaticNodeConfigReference implements interfaces.INodeConfig {
  private _config: {
    controlledList: string | null;
    rdmCollection: string | null;
    multiValue: boolean;
    collectionId: string | null;
  };

  constructor(config: StaticNodeConfigReference['_config']) {
    this._config = config;
  }

  get controlledList(): string {
    return this._config.controlledList ?? '';
  }

  get rdmCollection(): string {
    return this._config.rdmCollection ?? '';
  }

  get multiValue(): boolean {
    return this._config.multiValue;
  }

  getCollectionId(): string | undefined {
    return this._config.collectionId ?? undefined;
  }
}

nodeConfig.registerNodeConfigAdapter('reference', (config) => new StaticNodeConfigReference(config));

class StaticReferenceLabel {
  id: string
  language_id: string
  list_item_id: string
  value: string
  valuetype_id: string

  constructor(label: StaticReferenceLabel) {
    this.id = label.id;
    this.language_id = label.language_id;
    this.list_item_id = label.list_item_id;
    this.value = label.value;
    this.valuetype_id = label.valuetype_id;
  }

  toJSON() {
    return {
      id: this.id,
      language_id: this.language_id,
      list_item_id: this.list_item_id,
      value: this.value,
      valuetype_id: this.valuetype_id
    };
  }
};

class StaticReference {
  labels: StaticReferenceLabel[]
  list_id: string
  uri: string

  constructor(reference: StaticReference) {
    this.list_id = reference.list_id;
    this.uri = reference.uri;
    this.labels = [];
    for (const label of reference.labels) {
      if (label instanceof StaticReferenceLabel) {
        this.labels.push(label);
      } else {
        this.labels.push(new StaticReferenceLabel(label));
      }
    }
  }

  toJSON() {
    return {
      labels: this.labels.map(l => l.toJSON()),
      list_id: this.list_id,
      uri: this.uri
    };
  }
};

function referenceToString(reference: StaticReference): string {
  if (reference.labels.length == 1) {
    return reference.labels[0].value;
  }
  let prefLabel: string | undefined;
  const lang = utils.getCurrentLanguage();
  for (const label of reference.labels) {
    if (label.valuetype_id === "prefLabel") {
      prefLabel = label.value;
      if (label.language_id === lang) {
        return prefLabel;
      }
    }
  }
  return prefLabel || "(undefined)";
}

// Types for pending lookups (lazy loading)
interface PendingUuidLookup {
  type: 'uuid';
  uuid: string;
  collectionId: string;
}

interface PendingLabelLookup {
  type: 'label';
  label: string;
  collectionId: string;
}

type PendingLookup = PendingUuidLookup | PendingLabelLookup;

class ReferenceValueViewModel extends String implements IViewModel {
  _: IViewModel | Promise<IViewModel> | undefined = undefined;
  __parentPseudo: IPseudo | undefined;

  describeField = () => (this.__parentPseudo ? this.__parentPseudo.describeField() : null)
  describeFieldGroup = () => (this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null)

  _ref: StaticReference | null;
  _pendingLookup: PendingLookup | null = null;
  _resolvedRef: StaticReference | null = null;
  _resolutionPromise: Promise<StaticReference | null> | null = null;
  _tile: StaticTile | null = null;
  _nodeid: string | null = null;
  _collectionId: string | null = null;

  get [Symbol.toStringTag]() {
    return 'ReferenceValue';
  }

  constructor(reference: StaticReference | null, pendingLookup?: PendingLookup, tile?: StaticTile, nodeid?: string, collectionId?: string) {
    // If we have a resolved reference, use its display string; otherwise use placeholder
    super(reference ? referenceToString(reference) : (pendingLookup?.type === 'label' ? pendingLookup.label : '(pending)'));
    this._ref = reference;
    this._pendingLookup = pendingLookup || null;
    this._tile = tile || null;
    this._nodeid = nodeid || null;
    this._collectionId = collectionId ?? (pendingLookup?.collectionId ?? null);
  }

  async getParent(): Promise<ReferenceValueViewModel | null> {
      // The parent's URI may be built by the clm WASM.
      await clmWasmLoaded;
      const ref = await this._resolvePending();
      if (!ref || !this._collectionId) {
        return null;
      }

      // Get the concept ID from one of the labels
      const conceptId = ref.labels[0]?.list_item_id;
      if (!conceptId) {
        return null;
      }

      const collection = await RDM.retrieveCollection(this._collectionId);
      if (!collection.getParentId) {
        throw new Error(
          `Collection ${this._collectionId} does not support hierarchy lookups. ` +
          'Ensure WASM is initialized and the collection is a StaticCollection.'
        );
      }

      const parentId = collection.getParentId(conceptId);
      if (!parentId) {
        return null; // Top-level concept
      }

      const parentRef = getReferenceValueFromCollection(collection, parentId);
      if (!parentRef) {
        return null;
      }

      return new ReferenceValueViewModel(new StaticReference(parentRef as any), undefined, undefined, undefined, this._collectionId);
  }

  /**
   * Get the parent reference value, if this reference has a parent in the hierarchy.
   * @returns A new ReferenceValueViewModel for the parent, or null if no parent
   * @throws Error if the collection doesn't support hierarchy lookups
   */
  get parent(): Promise<ReferenceValueViewModel | null> {
    return this.getParent();
  }

  /**
   * Get all ancestor reference values, from immediate parent to root.
   * @returns Array of ReferenceValueViewModels for ancestors
   */
  async getAncestors(): Promise<ReferenceValueViewModel[]> {
    const result: ReferenceValueViewModel[] = [];
    let current: ReferenceValueViewModel | null = await this.parent;

    while (current !== null) {
      result.push(current);
      current = await current.parent;
    }

    return result;
  }

  /**
   * Get all ancestor reference values, from immediate parent to root.
   * @returns Array of ReferenceValueViewModels for ancestors
   */
  get ancestors(): Promise<ReferenceValueViewModel[]> {
    return this.getAncestors();
  }

  /**
   * Resolve any pending lookup. Called lazily when the resolved value is needed.
   */
  private async _resolvePending(): Promise<StaticReference | null> {
    // Already resolved
    if (this._resolvedRef) {
      return this._resolvedRef;
    }

    // Already have a reference (no pending lookup)
    if (this._ref) {
      this._resolvedRef = this._ref;
      return this._ref;
    }

    // No pending lookup
    if (!this._pendingLookup) {
      return null;
    }

    // Avoid duplicate resolution
    if (this._resolutionPromise) {
      return this._resolutionPromise;
    }

    this._resolutionPromise = (async () => {
      // The reference's URI may be built by the clm WASM.
      await clmWasmLoaded;
      const lookup = this._pendingLookup!;
      const collection = await RDM.retrieveCollection(lookup.collectionId);

      let val: StaticReferenceData | null = null;
      if (lookup.type === 'uuid') {
        val = getReferenceValueFromCollection(collection, lookup.uuid);
        if (!val) {
          console.error("Could not find reference for UUID", lookup.uuid, "in collection", lookup.collectionId);
        }
      } else if (lookup.type === 'label') {
        val = getReferenceValueByLabelFromCollection(collection, lookup.label);
        if (!val) {
          console.error("Could not find reference for label", lookup.label, "in collection", lookup.collectionId);
        }
      }

      if (val) {
        // Its tile form follows (__asTileData); the tile's data is a copy, so
        // it is not written here, as in alizarin's own view models.
        this._resolvedRef = new StaticReference(val as any);
      }

      return this._resolvedRef;
    })();

    return this._resolutionPromise;
  }

  async forJson(): Promise<any> {
    const ref = await this._resolvePending();
    // Return plain object for WASM compatibility
    return ref && typeof ref.toJSON === 'function' ? ref.toJSON() : ref;
  }

  async getValue(): Promise<StaticReference | null> {
    return this._resolvePending();
  }

  /**
   * Get the display string, resolving lazily if needed.
   * For sync contexts, returns the placeholder until resolved.
   */
  async getDisplay(): Promise<string> {
    const ref = await this._resolvePending();
    return ref ? referenceToString(ref) : '(unresolved)';
  }

  // For JSON serialization, return the plain reference object (sync version)
  // IMPORTANT: This must return the reference object, NOT the string value,
  // even though ReferenceValueViewModel extends String.
  toJSON(): any {
    // If we have a resolved ref, use it
    if (this._resolvedRef) {
      return this._resolvedRef.toJSON();
    }
    // If we have an original ref, use it
    if (this._ref) {
      return this._ref.toJSON();
    }
    // If pending lookup, return the marker so it can be resolved later
    if (this._pendingLookup) {
      // The marker keys are the protocol core's marker resolution reads.
      if (this._pendingLookup.type === 'uuid') {
        // eslint-disable-next-line @typescript-eslint/naming-convention -- core's marker key
        return { __needs_rdm_lookup: true, uuid: this._pendingLookup.uuid };
      } else {
        // eslint-disable-next-line @typescript-eslint/naming-convention -- core's marker key
        return { __needs_rdm_label_lookup: true, label: this._pendingLookup.label, controlledList: this._pendingLookup.collectionId };
      }
    }
    return null;
  }

  // Convert to one-element array for tile data serialization
  // (even multiValue=false references use array format in tile data)
  async __asTileData(): Promise<any> {
    const ref = await this._resolvePending();
    const plain = ref && typeof ref.toJSON === 'function' ? ref.toJSON() : ref;
    return plain ? [plain] : null;
  }

  static async __create(
    tile: StaticTile,
    node: StaticNode,
    value: any,
    _cacheEntry: object
  ): Promise<ReferenceValueViewModel | null> {
    const nodeid = node.nodeId;
    const collectionId = node.config?.controlledList || node.config?.rdmCollection;
    if (!collectionId) {
      throw Error(`Node ${node.alias} (${node.nodeId}) missing controlledList or rdmCollection in config`);
    }
    // Built from core's value for this node; the tile's data is a copy, so
    // it is neither read nor written here.
    if (tile) {
      if (value !== null) {
        // Unwrap single-element arrays (tile data is always stored as array,
        // but ReferenceValueViewModel works with the inner value)
        if (Array.isArray(value)) {
          if (value.length === 1) {
            value = value[0];
          } else if (value.length === 0) {
            return null;
          }
        }
        if (value instanceof Promise) {
          return value.then((value) => {
            return ReferenceValueViewModel.__create(tile, node, value, _cacheEntry);
          });
        } else if (typeof value == "string") {
          if (
            /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.exec(
              value,
            )
          ) {
            // UUID string - create lazy lookup (no fetch yet)
            const pendingLookup: PendingUuidLookup = { type: 'uuid', uuid: value, collectionId };
            return new ReferenceValueViewModel(null, pendingLookup, tile, nodeid, collectionId);
          } else {
            throw Error(
              `Set references using values from collections, not strings: ${value}`,
            );
          }
        } else if (typeof value === "object" && value !== null && value.__needs_rdm_lookup && value.uuid) {
          // UUID marked for RDM lookup by the coercion layer - create lazy lookup (no fetch yet)
          const pendingLookup: PendingUuidLookup = { type: 'uuid', uuid: value.uuid, collectionId };
          return new ReferenceValueViewModel(null, pendingLookup, tile, nodeid, collectionId);
        } else if (typeof value === "object" && value !== null && value.__needs_rdm_label_lookup && value.label) {
          // Label string marked for RDM lookup - create lazy lookup (no fetch yet)
          const lookupCollectionId = value.controlledList || collectionId;
          const pendingLookup: PendingLabelLookup = { type: 'label', label: value.label, collectionId: lookupCollectionId };
          return new ReferenceValueViewModel(null, pendingLookup, tile, nodeid, lookupCollectionId);
        } else if (Array.isArray(value) && value.length > 0 && "labels" in value[0]) {
          // Handle array of pre-formatted reference values from business data
          // For now, just use the first value
          const ref = new StaticReference(value[0]);
          return new ReferenceValueViewModel(ref, undefined, undefined, undefined, collectionId);
        } else if (typeof value === "object" && value !== null && "labels" in value) {
          // Handle single pre-formatted reference value from business data
          const ref = new StaticReference(value);
          return new ReferenceValueViewModel(ref, undefined, undefined, undefined, collectionId);
        } else {
          throw Error("Could not set reference from this data: " + JSON.stringify(value));
        }
      }
    }

    if (!tile || !value) {
      return null;
    }
    const str = new ReferenceValueViewModel(value, undefined, undefined, undefined, collectionId);
    return str;
  }
}

class ReferenceListViewModel extends Array<ReferenceValueViewModel> implements IViewModel {
  _: IViewModel | Promise<IViewModel> | undefined = undefined;
  __parentPseudo: IPseudo | undefined;

  describeField = () => (this.__parentPseudo ? this.__parentPseudo.describeField() : null)
  describeFieldGroup = () => (this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null)
  _value: Promise<(ReferenceValueViewModel | null)[]> | null = null;

  get [Symbol.toStringTag]() {
    return 'ReferenceList';
  }

  // Return comma-separated labels for string coercion (template rendering)
  toString(): string {
    return this.map(v => v?.toString() ?? '').filter(s => s).join(', ');
  }

  // Allow string comparison to reference type
  includes(value: ReferenceValueViewModel | string): boolean {
    return this.some(item => item == value);
  }

  // For JSON serialization, return the array of plain reference objects
  toJSON(): any[] {
    // Use Array.from to ensure we iterate properly over this Array subclass
    const result: any[] = [];
    for (let i = 0; i < this.length; i++) {
      const v = this[i] as ReferenceValueViewModel;
      if (v && v._ref) {
        // Access _ref directly - it's a StaticReference with toJSON method
        const ref = v._ref;
        if (typeof (ref as any).toJSON === 'function') {
          result.push((ref as any).toJSON());
        } else {
          result.push(ref);
        }
      } else if (v) {
        // Fallback: if it's a ReferenceValueViewModel (extends String),
        // avoid returning the string primitive
        result.push(null);
      }
    }
    return result;
  }

  async forJson(): Promise<any[] | null> {
    const value = await this._value;
    if (!value) return null;
    // Await each forJson call since they're async
    const results = await Promise.all(value.map((v) => (v ? v.forJson() : null)));
    // Filter out nulls and return flat array of reference objects
    return results.filter(r => r !== null);
  }

  static async __create(
    tile: StaticTile,
    node: StaticNode,
    value: any,
    _cacheEntry: object | null = null
  ): Promise<ReferenceListViewModel> {
    const nodeid = node.nodeId;
    // Built from core's value for this node; the tile's data is a copy, so
    // it is neither read nor written here.
    if (value === null) {
      const str = new ReferenceListViewModel();
      str._value = Promise.resolve([]);
      return str;
    }

    if (!Array.isArray(value)) {
      throw Error(
        `Cannot set an (entire) reference list value on node ${nodeid} except via an array: ${JSON.stringify(value)}`,
      );
    }

    // Create all view models (may be promises)
    const viewModelPromises = value.map((c, _i) => {
      if (c instanceof ReferenceValueViewModel) {
        return Promise.resolve(c);
      }
      return ReferenceValueViewModel.__create(tile, node, c, {});
    });

    // Await all view models to resolve
    const resolvedViewModels = await Promise.all(viewModelPromises);
    const validViewModels = resolvedViewModels.filter((v): v is ReferenceValueViewModel => v !== null);

    // Create the list view model with resolved values (lookups stay lazy)
    const str = new ReferenceListViewModel();
    str.push(...validViewModels);
    str._value = Promise.resolve(validViewModels);
    return str;
  }

  async __asTileData() {
    if (!this._value) return null;
    const values = await this._value;
    // Convert each ReferenceValueViewModel to plain object for WASM compatibility
    return Promise.all(values.map(async (v) => {
      if (!v) return null;
      return v.__asTileData ? await v.__asTileData() : v;
    }));
  }
}

class ReferenceMergedDataType {
  static async __create(
    tile: StaticTile,
    node: StaticNode,
    value: any,
    _cacheEntry: object
  ): Promise<ReferenceValueViewModel | ReferenceListViewModel | null> {
    // A reference node's config is CLM's own adapter (registered above).
    const config = nodeConfig.nodeConfigManager.retrieve(node) as unknown as StaticNodeConfigReference | null;
    if (config && config.multiValue) {
      return ReferenceListViewModel.__create(tile, node, value, _cacheEntry);
    }
    return ReferenceValueViewModel.__create(tile, node, value, _cacheEntry);
  }
}

viewModels.CUSTOM_DATATYPES.set("reference", ReferenceMergedDataType);

// Also register with the NAPI backend, when it is in use and the native ext
// (@alizarin/clm-napi) is installed. Both are OPTIONAL peers: a WASM/browser
// consumer has neither, so the import fails and this is skipped — no native
// binary is pulled. A napi consumer adds @alizarin/clm-napi to its deps, whose
// import registers it with @alizarin/napi (its register.js), so
// `import '@alizarin/clm'` covers both backends.
const napiRegistered = (async () => {
  try {
    // A variable specifier so the bundler/tsc don't try to resolve this optional
    // peer at build time — it's loaded (and typed `any`) only at runtime.
    const extPkg = "@alizarin/clm-napi";
    const ext = await import(extPkg);
    napiExt = ext;
    // A base URI set before the ext loaded applies to it too.
    const base = getClmBaseUri();
    if (base !== null) {
      ext.setClmBaseUri(base);
    }
  } catch {
    // Not using the napi backend, or the native ext isn't installed — nothing to do.
  }
})();

/**
 * Resolves once the reference handler and mutation are registered (on
 * WASM, and on NAPI where the native ext is installed): await it before
 * loading a graph that uses them.
 */
export const ready: Promise<void> = Promise.all([wasmRegistered, napiRegistered]).then(() => undefined);

export { StaticNodeConfigReference, setClmBaseUri, getClmBaseUri, clearClmBaseUri, setWasmURL };
