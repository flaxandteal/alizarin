/** A concept's value as a value cache holds it. */
export interface CachedConceptValue {
    id: string;
    value: string;
    conceptId: string;
    language: string;
}
/**
 * Value `valueId` of collection `collectionId` as loaded value caches hold
 * it, or null. A cache holds only the concepts its resource uses: null is
 * "not cached", not "not in the collection". A renderer's fallback for when
 * the RDM lacks the collection, never a source for validation.
 */
export declare function cachedConceptValue(collectionId: string, valueId: string): CachedConceptValue | null;
/**
 * Entry `key` of extension store `store` as loaded value caches hold it
 * (what a handler's `cacheEntries` gave for that key), or null: how an
 * extension's renderer finds what it cached.
 */
export declare function extensionCacheEntry(store: string, key: string): unknown;
/** Forget the concepts and extension entries value caches loaded. */
export declare function clearLoadedValueCaches(): void;
