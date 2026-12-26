import { StaticCollection } from "./static-types";
import { ArchesClient, archesClient } from "./client";
import {
  addToGlobalRdmCacheFromSkosJson,
  collectionsForTree,
  getRdmCache,
  globalRdmHasCollection,
  isValidUuid,
} from "./backend";

// Re-export WASM utilities
export { isValidUuid };

class ReferenceDataManager {
  archesClient: ArchesClient;
  /** @internal Each collection retrieved or added, by id. */
  collections: Map<string, Promise<StaticCollection>>;

  constructor(archesClient: ArchesClient) {
    this.archesClient = archesClient;
    this.collections = new Map<string, Promise<StaticCollection>>();
  }

  retrieveCollection(id: string): Promise<StaticCollection> {
    let collection = this.collections.get(id);
    if (collection !== undefined) {
      return collection;
    }
    collection = this.archesClient
      .getCollection(id)
      .then((jsonData) => new StaticCollection(jsonData));
    this.collections.set(id, collection);
    return collection;
  }

  /**
   * Load the collections a tree's values are looked up in, before tree to
   * tiles reads it: each resolvable node's collection (extension datatypes
   * included) where the tree has a value, against registered graph
   * `graphId`. Those not yet in core's global RDM cache are retrieved, as
   * `retrieveCollection` does, and added to it. Resolves to the ids the tree
   * needs, sorted. As Python's `RDM.load_collections_for_tree`.
   *
   * @example
   * ```typescript
   * await RDM.loadCollectionsForTree(tree, graphId);
   * const tiles = treeToTiles(JSON.stringify(tree), graphId);
   * ```
   */
  async loadCollectionsForTree(tree: object | string, graphId: string): Promise<string[]> {
    const treeJson = typeof tree === "string" ? tree : JSON.stringify(tree);
    const ids = collectionsForTree(treeJson, graphId);
    const missing = ids.filter((id) => !globalRdmHasCollection(id));
    const collections = await Promise.all(missing.map((id) => this.retrieveCollection(id)));
    if (collections.length > 0) {
      // Alizarin's collection JSON, without StaticCollection's own indexes.
      addToGlobalRdmCacheFromSkosJson(
        JSON.stringify(collections, (key, value) => (key.startsWith("__") ? undefined : value)),
      );
    }
    return ids;
  }

  /**
   * Put every collection retrieved or added that core's global RDM cache
   * doesn't hold yet into it, for core's own lookups (its renderers, as
   * `loadCollectionsForTree` does for tree to tiles).
   */
  async addToGlobalCache(): Promise<void> {
    const ids = [...this.collections.keys()].filter((id) => !globalRdmHasCollection(id));
    if (ids.length === 0) {
      return;
    }
    const collections = await Promise.all(ids.map((id) => this.collections.get(id)!));
    // Alizarin's collection JSON, without StaticCollection's own indexes.
    addToGlobalRdmCacheFromSkosJson(
      JSON.stringify(collections, (key, value) => (key.startsWith("__") ? undefined : value)),
    );
  }

  /**
   * Add a pre-loaded collection to the cache.
   */
  addCollection(collection: StaticCollection): void {
    this.collections.set(collection.id, Promise.resolve(collection));
  }

  /**
   * Check if a collection is cached.
   */
  hasCollection(id: string): boolean {
    return this.collections.has(id);
  }

  /**
   * Clear all cached collections.
   * Also clears the Rust RDM cache if available.
   */
  clear(): void {
    this.collections.clear();
    // Also clear Rust cache
    try {
      getRdmCache().clear();
    } catch {
      // Ignore errors - cache may not be initialized yet
    }
  }
}

const RDM = new ReferenceDataManager(archesClient);

export { StaticCollection, ReferenceDataManager, RDM };
