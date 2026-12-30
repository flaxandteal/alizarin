import { ArchesClient } from "./client.ts";
import { Resource, ResourceRegistry } from "./static/handles";
import type { Tile } from "./static/handles";
import type { ResourceMetadata, ResourceSummary } from "./static/wrappers";

/** The registry given, refused if it is a backend's handle rather than a
 *  `ResourceRegistry`. */
function registryWrapper(registry: ResourceRegistry, where: string): ResourceRegistry {
  if (!(registry instanceof ResourceRegistry)) {
    throw TypeError(`${where} takes a ResourceRegistry (new ResourceRegistry()), not a registry handle`);
  }
  return registry;
}

/**
 * StaticStore - Thin wrapper around a ResourceRegistry with optional archesClient fallback
 *
 * Primary mode: Resources are pre-loaded into the registry before use.
 * Fallback mode: If archesClient is set and resource not in registry, loads on-demand.
 *
 * Methods return sync results wrapped in Promises for API compatibility.
 */
class StaticStore {
  private _registry: ResourceRegistry | null = null;
  private _archesClient: ArchesClient | null = null;
  /** Graphs an unchanging client has given this registry every resource of:
   *  another `loadAll` of one needs no fetch. Forgotten with the registry or
   *  the client. */
  private _fetchedInFull = new Set<string>();

  constructor(registry?: ResourceRegistry) {
    if (registry) {
      this._registry = registryWrapper(registry, 'new StaticStore');
    }
  }

  get archesClient(): ArchesClient | null {
    return this._archesClient;
  }

  set archesClient(client: ArchesClient | null) {
    this._archesClient = client;
    this._fetchedInFull.clear();
    if (client) {
      client.registry = this.registry;
    }
  }

  /**
   * Get or create the registry (lazy initialization for WASM timing)
   */
  get registry(): ResourceRegistry {
    if (!this._registry) {
      this._registry = new ResourceRegistry();
    }
    return this._registry;
  }

  /**
   * Set the registry (allows replacing with a pre-populated registry)
   */
  set registry(registry: ResourceRegistry) {
    this._registry = registryWrapper(registry, 'staticStore.registry =');
    this._fetchedInFull.clear();
    // Keep client's registry reference in sync
    if (this._archesClient) {
      this._archesClient.registry = registry;
    }
  }

  /**
   * Get metadata for a resource from the registry (or load via archesClient if available).
   */
  async getMeta(id: string, onlyIfCached: boolean = true): Promise<ResourceMetadata | null> {
    const summary = this.registry.getSummary(id);
    if (summary) {
      return summary.toMetadata();
    }

    // Fallback: load via archesClient if not in registry
    if (!onlyIfCached && this.archesClient) {
      return (await this.loadOne(id)).resourceInstance;
    }
    return null;
  }

  /**
   * Get all full resources for a graph.
   * First yields from registry, then loads remaining via archesClient if available.
   */
  async* loadAll(
    graphId: string,
    limit: number | undefined = undefined,
    useCache: boolean = true
  ): AsyncIterable<Resource> {
    let count = 0;
    const yielded = new Set<string>();

    // First: yield from registry
    if (useCache) {
      const resources = this.registry.getAllFullForGraph(graphId);
      for (const resource of resources) {
        if (limit && count >= limit) return;
        yielded.add(resource.resourceInstance.resourceInstanceId);
        yield resource;
        count++;
      }
    }

    // Second: load remaining via archesClient if available, unless it is
    // unchanging and has given this registry the graph in full already.
    const inFull = useCache && this._fetchedInFull.has(graphId);
    if (this.archesClient && !inFull && (!limit || count < limit)) {
      const client = this.archesClient;
      const remaining = limit ? limit - count : undefined;
      const resources = await client.getResources(graphId, remaining || 0, !useCache);

      for (const resource of resources) {
        if (limit && count >= limit) return;

        const { resourceInstanceId: id, graphId: resourceGraphId } = resource.resourceInstance;
        if (id && yielded.has(id)) continue;
        if (resourceGraphId !== graphId) continue;

        // If not already in registry (remote clients), merge first
        if (!this.registry.hasFull(id)) {
          this.registry.mergeFromResources([resource], true, true);
        }

        const fresh = this.registry.getFull(id);
        if (fresh) {
          yield fresh;
          count++;
        }
      }
      // Recorded only once every one is merged: a consumer that stops early
      // leaves the graph to be fetched again.
      if (!remaining && client.unchanging) {
        this._fetchedInFull.add(graphId);
      }
    }
  }

  /**
   * Get a full resource from the registry (or load via archesClient if available).
   */
  async loadOne(id: string): Promise<Resource> {
    // Check registry first
    const cached = this.registry.getFull(id);
    if (cached) {
      return cached;
    }

    // Fallback: load via archesClient
    if (this.archesClient) {
      return this.fetchIntoRegistry(this.archesClient, id);
    }

    throw new Error(`Resource ${id} not in registry and no archesClient available.`);
  }

  /** Fetch a resource through the client, add it to the registry, and give
   *  the registry's copy. */
  private async fetchIntoRegistry(client: ArchesClient, id: string): Promise<Resource> {
    const resource = await client.getResource(id);
    // The registry keys by resource instance id, not the lookup id (which may be a slug).
    const resourceId = resource.resourceInstance.resourceInstanceId;
    this.registry.mergeFromResources([resource], true, true);
    const fresh = this.registry.getFull(resourceId);
    if (!fresh) {
      throw new Error(`Resource ${id} (${resourceId}) was merged but not found in registry`);
    }
    return fresh;
  }

  /**
   * Get all summaries for a graph.
   */
  async* loadAllSummaries(
    graphId: string,
    limit: number | undefined = undefined,
  ): AsyncIterable<ResourceSummary> {
    let count = 0;
    const yielded = new Set<string>();
    const registry = this.registry;

    // First: yield from registry (convert full resources to summaries)
    for (const resourceId of registry.getFullIdsForGraph(graphId)) {
      if (limit && count >= limit) return;
      yielded.add(resourceId);
      yield registry.getSummary(resourceId)!;
      count++;
    }

    // Second: load summaries via archesClient if available
    if (this.archesClient && (!limit || count < limit)) {
      const remaining = limit ? limit - count : 0;
      const summaries = await this.archesClient.getResourceSummaries(graphId, remaining);

      for (const summary of summaries) {
        if (limit && count >= limit) return;
        if (summary.graphId !== graphId) continue;
        if (yielded.has(summary.resourceInstanceId)) continue;

        // Ensure in registry (remote clients may not have stored yet)
        if (!registry.contains(summary.resourceInstanceId)) {
          registry.insert(summary);
        }

        yield summary;
        count++;
      }
    }
  }

  /**
   * Get tiles for a resource.
   */
  async loadTiles(id: string, nodegroupId?: string | null): Promise<Tile[]> {
    // Try registry first
    const cached = this.registry.getFull(id);
    if (cached && cached.tilesLoaded) {
      const tiles = cached.getTiles();
      return nodegroupId ? tiles.filter(tile => tile.nodegroupId === nodegroupId) : tiles;
    }

    // Fallback: load tiles via archesClient
    if (this.archesClient) {
      const tiles = await this.archesClient.getResourceTiles(id);
      return nodegroupId ? tiles.filter(tile => tile.nodegroupId === nodegroupId) : tiles;
    }

    throw new Error(`Resource ${id} tiles not in registry and no archesClient available.`);
  }

  /**
   * Get a full resource with tiles loaded.
   */
  async ensureFullResource(id: string): Promise<Resource> {
    // Check registry for full resource with tiles
    const cached = this.registry.getFull(id);
    if (cached && cached.tilesLoaded) {
      return cached;
    }

    // Fallback: load via archesClient
    if (this.archesClient) {
      return this.fetchIntoRegistry(this.archesClient, id);
    }

    if (cached) {
      throw new Error(`Resource ${id} in registry but tiles not loaded.`);
    }
    throw new Error(`Resource ${id} not in registry and no archesClient available.`);
  }

  /**
   * Check if a resource exists in the registry.
   */
  contains(id: string): boolean {
    return this.registry.contains(id);
  }

  /**
   * Check if a full resource (with tiles) exists in the registry.
   */
  hasFull(id: string): boolean {
    return this.registry.hasFull(id);
  }
}

// Default instance - registry is lazily initialized when first accessed
const staticStore = new StaticStore();

export { staticStore, StaticStore };
