import { StaticCollection } from "./static-types";
import { ArchesClient, archesClient } from "./client";
import { getRdmCache, isValidUuid } from "./backend";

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
