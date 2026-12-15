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
    loadCollectionsForTree(tree: object | string, graphId: string): Promise<string[]>;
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
