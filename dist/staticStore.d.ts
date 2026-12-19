import { ArchesClient } from "./client.ts";
import { Resource, ResourceRegistry } from "./static/handles";
import type { Tile } from "./static/handles";
import type { ResourceMetadata, ResourceSummary } from "./static/wrappers";
/**
 * StaticStore - Thin wrapper around a ResourceRegistry with optional archesClient fallback
 *
 * Primary mode: Resources are pre-loaded into the registry before use.
 * Fallback mode: If archesClient is set and resource not in registry, loads on-demand.
 *
 * Methods return sync results wrapped in Promises for API compatibility.
 */
declare class StaticStore {
    private _registry;
    private _archesClient;
    constructor(registry?: ResourceRegistry);
    get archesClient(): ArchesClient | null;
    set archesClient(client: ArchesClient | null);
    /**
     * Get or create the registry (lazy initialization for WASM timing)
     */
    get registry(): ResourceRegistry;
    /**
     * Set the registry (allows replacing with a pre-populated registry)
     */
    set registry(registry: ResourceRegistry);
    /**
     * Get metadata for a resource from the registry (or load via archesClient if available).
     */
    getMeta(id: string, onlyIfCached?: boolean): Promise<ResourceMetadata | null>;
    /**
     * Get all full resources for a graph.
     * First yields from registry, then loads remaining via archesClient if available.
     */
    loadAll(graphId: string, limit?: number | undefined, useCache?: boolean): AsyncIterable<Resource>;
    /**
     * Get a full resource from the registry (or load via archesClient if available).
     */
    loadOne(id: string): Promise<Resource>;
    /** Fetch a resource through the client, add it to the registry, and give
     *  the registry's copy. */
    private fetchIntoRegistry;
    /**
     * Get all summaries for a graph.
     */
    loadAllSummaries(graphId: string, limit?: number | undefined): AsyncIterable<ResourceSummary>;
    /**
     * Get tiles for a resource.
     */
    loadTiles(id: string, nodegroupId?: string | null): Promise<Tile[]>;
    /**
     * Get a full resource with tiles loaded.
     */
    ensureFullResource(id: string): Promise<Resource>;
    /**
     * Check if a resource exists in the registry.
     */
    contains(id: string): boolean;
    /**
     * Check if a full resource (with tiles) exists in the registry.
     */
    hasFull(id: string): boolean;
}
declare const staticStore: StaticStore;
export { staticStore, StaticStore };
