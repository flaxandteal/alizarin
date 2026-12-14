import { StaticCollection } from "./static-types";
import { ArchesClient } from "./client";
import { isValidUuid } from "./backend";
export { isValidUuid };
declare class ReferenceDataManager {
    archesClient: ArchesClient;
    /** @internal Each collection retrieved or added, by id. */
    collections: Map<string, Promise<StaticCollection>>;
    constructor(archesClient: ArchesClient);
    retrieveCollection(id: string): Promise<StaticCollection>;
    /**
     * Add a pre-loaded collection to the cache.
     */
    addCollection(collection: StaticCollection): void;
    /**
     * Check if a collection is cached.
     */
    hasCollection(id: string): boolean;
    /**
     * Clear all cached collections.
     * Also clears the Rust RDM cache if available.
     */
    clear(): void;
}
declare const RDM: ReferenceDataManager;
export { StaticCollection, ReferenceDataManager, RDM };
