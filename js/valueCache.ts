/**
 * What loaded value caches (a resource's `__cache`) hold, as core keeps it on
 * either backend. Loading a resource (a registry's `mergeFromResources` with
 * its caches) puts its related resources into that registry as summaries,
 * and its concepts and extension entries into the stores read here.
 */
import {
  cachedConceptValue as wasmCachedConceptValue,
  extensionCacheEntry as wasmExtensionCacheEntry,
  clearLoadedValueCaches as wasmClearLoadedValueCaches,
} from '../pkg/alizarin';
import { getBackend, getNapiModule } from './backend';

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
export function cachedConceptValue(collectionId: string, valueId: string): CachedConceptValue | null {
  if (getBackend() === 'napi') {
    return getNapiModule().cachedConceptValue(collectionId, valueId) ?? null;
  }
  return (wasmCachedConceptValue(collectionId, valueId) as CachedConceptValue | null) ?? null;
}

/**
 * Entry `key` of extension store `store` as loaded value caches hold it
 * (what a handler's `cacheEntries` gave for that key), or null: how an
 * extension's renderer finds what it cached.
 */
export function extensionCacheEntry(store: string, key: string): unknown {
  if (getBackend() === 'napi') {
    return getNapiModule().extensionCacheEntry(store, key) ?? null;
  }
  return wasmExtensionCacheEntry(store, key) ?? null;
}

/** Forget the concepts and extension entries value caches loaded. */
export function clearLoadedValueCaches(): void {
  if (getBackend() === 'napi') {
    getNapiModule().clearLoadedValueCaches();
    return;
  }
  wasmClearLoadedValueCaches();
}
