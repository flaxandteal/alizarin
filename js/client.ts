import type { StaticGraphMeta as StaticGraphMetaJson, StaticResource as StaticResourceJson } from "./static/data";
import { GraphMeta, ResourceSummary } from "./static/wrappers";
import { Graph, Resource, ResourceRegistry } from "./static/handles";
import type { Tile } from "./static/handles";
import { StaticCollection } from "./rdm";
import { parseStaticResources, getBackend, getNapiModule, readSkosCollectionJson } from "./backend";

/**
 * Collection `collectionId` from its file's JSON, read by core, so each
 * label and note is `{id, value}` however the file wrote it (Arches' JSON
 * literals, bare strings, `{value, direction}`). A field core could not read
 * is dropped, with a warning naming it; the rest of the collection loads.
 */
function collectionFromJson(collectionId: string, json: string): StaticCollection {
  const { collections, dropped } = readSkosCollectionJson(json);
  if (dropped.length > 0) {
    console.warn(`Collection ${collectionId}: dropped what could not be read: ${dropped.join("; ")}`);
  }
  const collection = collections.find((c) => c.id === collectionId) ?? collections[0];
  if (collection === undefined) {
    throw new Error(`Collection ${collectionId} not found: its file holds no collection`);
  }
  return collection;
}

/** The resources in a business_data file (or a bare resource), read by core. */
function resourcesFromJson(jsonText: string, source: string): Resource[] {
  return parseStaticResources(jsonText).map((handle) => {
    // Where the client read it, for debugging; the registry's copy drops it.
    handle.__source = source;
    return new Resource(handle);
  });
}

/** A graph list: each graph's metadata, by graph id. A remote client gives
 *  Arches' JSON for each, which `GraphManager` reads as a `GraphMeta`. */
class GraphResult {
  models: {[graphId: string]: GraphMeta};

  constructor(jsonData: { models: {[graphId: string]: Partial<StaticGraphMetaJson>} }) {
    this.models = Object.fromEntries(
      Object.entries(jsonData.models).map(([k, v]) => {
        // Inject graphid from the key if not present in the value
        const data = { graphid: k, ...v };
        return [k, GraphMeta.create(data)];
      })
    );
  }
}

abstract class ArchesClient {
  registry: ResourceRegistry | null = null;

  /** Whether what it serves never changes once fetched (static files), so a
   *  graph's resources, fetched in full once, need no fetching again. */
  readonly unchanging: boolean = false;

  abstract getGraphs(): Promise<GraphResult>;

  abstract getGraph(graph: GraphMeta): Promise<Graph | null>;

  abstract getGraphByIdOnly(graphId: string): Promise<Graph | null>;

  abstract getResources(
    graphId: string,
    limit: number,
    reloadIfSeen: boolean
  ): Promise<Resource[]>;

  abstract getResource(resourceId: string): Promise<Resource>;

  abstract getCollection(collectionId: string): Promise<StaticCollection>;

  // New summary-based methods for performance optimization
  abstract getResourceSummaries(
    graphId: string,
    limit: number,
  ): Promise<ResourceSummary[]>;

  abstract getResourceTiles(resourceId: string): Promise<Tile[]>;
}

class ArchesClientRemote extends ArchesClient {
  archesUrl: string;

  constructor(archesUrl: string) {
    super();
    this.archesUrl = archesUrl;
  }

  async getGraphs(): Promise<GraphResult> {
    const response = await fetch(
      `${this.archesUrl}/api/arches/graphs?format=arches-json&hide_empty_nodes=false&compact=false`,
    );
    return new GraphResult(await response.json());
  }

  async getGraph(graph: GraphMeta): Promise<Graph> {
    return this.getGraphByIdOnly(graph.graphId);
  }

  async getGraphByIdOnly(graphId: string): Promise<Graph> {
    const response = await fetch(
      `${this.archesUrl}/graphs/${graphId}?format=arches-json&gen=`,
    );
    const jsonText = await response.text();
    return Graph.fromJson(jsonText);
  }

  async getResource(resourceId: string): Promise<Resource> {
    throw Error(`Not implemented yet: getResource(${resourceId}`);
  }

  async getCollection(collectionId: string): Promise<StaticCollection> {
    throw Error(`Not implemented yet: getCollection(${collectionId}`);
  }

  async getResources(
    graphId: string,
    limit: number,
    _reloadIfSeen: boolean
  ): Promise<Resource[]> {
    const response = await fetch(
      `${this.archesUrl}/resources?graph_uuid=${graphId}&format=arches-json&hide_empty_nodes=false&compact=false&limit=${limit}`,
    );
    const resources: StaticResourceJson[] = await response.json();
    return resources.map((resource) => Resource.create(resource));
  }

  async getResourceSummaries(
    graphId: string,
    limit: number,
  ): Promise<ResourceSummary[]> {
    // For remote client, this would ideally be a separate endpoint
    // For now, fall back to getting full resources and extracting summaries
    const resources = await this.getResources(graphId, limit, false);
    return resources.map(resource => {
      const instance = resource.resourceInstance.toJSON();
      return ResourceSummary.create({
        resourceinstanceid: instance.resourceinstanceid,
        graph_id: instance.graph_id,
        name: instance.name,
        descriptors: instance.descriptors || {},
        metadata: resource.metadata || {},
        publication_id: instance.publication_id,
        principaluser_id: instance.principaluser_id,
        legacyid: instance.legacyid,
        graph_publication_id: instance.graph_publication_id
      });
    });
  }

  async getResourceTiles(resourceId: string): Promise<Tile[]> {
    const resource = await this.getResource(resourceId);
    return resource.getTiles();
  }
}

class ArchesClientRemoteStatic extends ArchesClient {
  override readonly unchanging = true;
  archesUrl: string;
  allGraphFile: () => string;
  graphToGraphFile?: (graph: GraphMeta) => string;
  graphIdToGraphFile: (graphId: string) => string;
  graphIdToResourcesFiles: ((graphId: string) => string[]) | ((graphId: string) => Promise<string[]>) | ((graphId: string) => AsyncGenerator<string>);
  resourceIdToFile: (resourceId: string) => string;
  collectionIdToFile: (collectionId: string) => string;

  constructor(
    archesUrl: string,
    {
      allGraphFile,
      graphToGraphFile,
      graphIdToResourcesFiles,
      resourceIdToFile,
      collectionIdToFile,
      graphIdToGraphFile,
    }: {
      allGraphFile?: () => string,
      graphToGraphFile?: (graph: GraphMeta) => string,
      graphIdToGraphFile?: (graphId: string) => string;
      graphIdToResourcesFiles?: ((graphId: string) => string[]) | ((graphId: string) => Promise<string[]>) | ((graphId: string) => AsyncGenerator<string>);
      resourceIdToFile?: (resourceId: string) => string;
      collectionIdToFile?: (collectionId: string) => string;
    } = {},
  ) {
    super();
    this.archesUrl = archesUrl;
    this.allGraphFile = allGraphFile || (() => "resource_models/_all.json");
    this.graphToGraphFile = graphToGraphFile;
    this.graphIdToGraphFile =
      graphIdToGraphFile ||
      ((graphId: string) => `resource_models/${graphId}.json`);
    this.graphIdToResourcesFiles =
      graphIdToResourcesFiles ||
      ((graphId: string) => [`business_data/_${graphId}.json`]);
    this.resourceIdToFile =
      resourceIdToFile ||
      ((resourceId: string) => `business_data/${resourceId}.json`);
    this.collectionIdToFile =
      collectionIdToFile ||
      ((collectionId: string) => `collections/${collectionId}.json`);
  }

  async getGraphs(): Promise<GraphResult> {
    const response = await fetch(`${this.archesUrl}/${this.allGraphFile()}`);
    return new GraphResult(await response.json());
  }

  async getGraph(graph: GraphMeta): Promise<Graph | null> {
    if (!this.graphToGraphFile) {
      return this.getGraphByIdOnly(graph.graphId);
    }
    const response = await fetch(
      `${this.archesUrl}/${this.graphToGraphFile(graph)}`,
    );
    const jsonText = await response.text();
    return Graph.fromJson(jsonText);
  }

  async getGraphByIdOnly(graphId: string): Promise<Graph | null> {
    const response = await fetch(
      `${this.archesUrl}/${this.graphIdToGraphFile(graphId)}`,
    );
    const jsonText = await response.text();
    return Graph.fromJson(jsonText);
  }

  async getResource(resourceId: string): Promise<Resource> {
    const source = `${this.archesUrl}/${this.resourceIdToFile(resourceId)}`;
    const response = await fetch(source);
    const jsonText = await response.text();
    const resource = Resource.create(JSON.parse(jsonText));
    resource.handle.__source = source;
    return resource;
  }

  async getCollection(collectionId: string): Promise<StaticCollection> {
    const jsonUrl = `${this.archesUrl}/${this.collectionIdToFile(collectionId)}`;
    const response = await fetch(jsonUrl);
    if (response.ok) {
      return collectionFromJson(collectionId, await response.text());
    }
    // JSON not available — try SKOS XML fallback
    const xmlUrl = jsonUrl.replace(/\.json$/, '.xml');
    const xmlResponse = await fetch(xmlUrl);
    if (!xmlResponse.ok) {
      throw new Error(`Collection ${collectionId} not found (tried JSON and XML)`);
    }
    const xmlText = await xmlResponse.text();
    const { parseSkosXmlToCollection, getRdmNamespaceRaw } = await import("../pkg/alizarin");
    const baseUri = getRdmNamespaceRaw() || xmlResponse.url;
    return parseSkosXmlToCollection(xmlText, baseUri);
  }

  async getResources(
    graphId: string,
    limit: number,
    _reloadIfSeen: boolean
  ): Promise<Resource[]> {
    const resources: Resource[] = [];
    const result = this.graphIdToResourcesFiles(graphId);
    const files = (typeof result[Symbol.asyncIterator] === 'function' || typeof result[Symbol.iterator] === 'function')
      ? result
      : await result;
    for await (const file of files) {
      const source = `${this.archesUrl}/${file}`;
      const response = await fetch(source);
      // Use bulk parsing in Rust - single JSON string copy, parses all resources at once
      const jsonText = await response.text();
      const resourceSet = resourcesFromJson(jsonText, source);
      resources.push(...(limit ? resourceSet.slice(0, limit) : resourceSet));
      if (limit && resources.length > limit) {
        break;
      }
    }
    return resources;
  }

  async getResourceSummaries(
    graphId: string,
    limit: number,
  ): Promise<ResourceSummary[]> {
    const summaries: ResourceSummary[] = [];
    const result = this.graphIdToResourcesFiles(graphId);
    const files = (typeof result[Symbol.asyncIterator] === 'function' || typeof result[Symbol.iterator] === 'function')
      ? result
      : await result;
    for await (const file of files) {
      const source = `${this.archesUrl}/${file}`;
      const response = await fetch(source);
      // Use bulk parsing in Rust - parses entire file, extracts only summary fields
      const jsonText = await response.text();
      const summarySet = ResourceSummary.fromBusinessData(jsonText);
      summaries.push(...summarySet);

      if (limit && summaries.length >= limit) {
        return summaries.slice(0, limit);
      }
    }
    return limit ? summaries.slice(0, limit) : summaries;
  }

  async getResourceTiles(resourceId: string): Promise<Tile[]> {
    // For static client, we need to load the full resource to get tiles
    const resource = await this.getResource(resourceId);
    return resource.getTiles();
  }
}

class ArchesClientLocal extends ArchesClient {
  override readonly unchanging = true;
  allGraphFile: () => string;
  graphToGraphFile?: (graph: GraphMeta) => string;
  graphIdToGraphFile: (graphId: string) => string;
  graphIdToResourcesFiles: ((graphId: string) => string[]) | ((graphId: string) => Promise<string[]>) | ((graphId: string) => AsyncGenerator<string>);
  resourceIdToFile: (resourceId: string) => string;
  collectionIdToFile: (collectionId: string) => string;
  // This allows reloading of files not searched for a given graphId
  // i.e. only searching each file ONCE for a graphId.
  __loadedFileCache: {[graphId: string]: string[]};

  private async ensureFs() {
    // Only import fs when actually needed, and only in Node.js environment
    if (typeof process === 'undefined' || !process.versions?.node) {
      throw new Error('ArchesClientLocal requires Node.js filesystem access. Use ArchesClientRemoteStatic for browser environments.');
    }
    return import('fs');
  }

  constructor({
      allGraphFile,
      graphToGraphFile,
      graphIdToResourcesFiles,
      resourceIdToFile,
      collectionIdToFile,
      graphIdToGraphFile,
    }: {
      allGraphFile?: () => string,
      graphToGraphFile?: (graph: GraphMeta) => string,
      graphIdToGraphFile?: (graphId: string) => string;
      graphIdToResourcesFiles?: ((graphId: string) => string[]) | ((graphId: string) => Promise<string[]>) | ((graphId: string) => AsyncGenerator<string>);
      resourceIdToFile?: (resourceId: string) => string;
      collectionIdToFile?: (collectionId: string) => string;
    } = {}) {
    super();
    // Defaults mirror ArchesClientRemoteStatic's layout (resource_models/,
    // business_data/, collections/) — NOT the repo's own tests/definitions/
    // fixtures, which leaked into production use (C9). graphToGraphFile is left
    // undefined so getGraph() falls back to graphIdToGraphFile when a caller sets
    // only the id-based resolver.
    this.allGraphFile = allGraphFile || (() => "resource_models/_all.json");
    this.graphToGraphFile = graphToGraphFile;
    this.graphIdToGraphFile =
      graphIdToGraphFile ||
      ((graphId: string) => `resource_models/${graphId}.json`);
    this.graphIdToResourcesFiles =
      graphIdToResourcesFiles ||
      ((graphId: string) => [`business_data/_${graphId}.json`]);
    this.resourceIdToFile =
      resourceIdToFile ||
      ((resourceId: string) => `business_data/${resourceId}.json`);
    this.collectionIdToFile =
      collectionIdToFile ||
      ((collectionId: string) => `collections/${collectionId}.json`);
    this.__loadedFileCache = {};
  }

  async getGraphs(): Promise<GraphResult> {
    const fs = await this.ensureFs();
    const response = await fs.promises.readFile(this.allGraphFile(), "utf8");
    return new GraphResult(await JSON.parse(response));
  }

  async getGraph(graph: GraphMeta): Promise<Graph | null> {
    const fs = await this.ensureFs();
    const graphFile = this.graphToGraphFile ? this.graphToGraphFile(graph) : this.graphIdToGraphFile(graph.graphId);
    if (!graphFile) {
      return null;
    }
    const jsonText = await fs.promises.readFile(
      graphFile,
      "utf8",
    );
    return Graph.fromJson(jsonText);
  }

  async getGraphByIdOnly(graphId: string): Promise<Graph | null> {
    const fs = await this.ensureFs();
    const graphFile = this.graphIdToGraphFile(graphId);
    if (!graphFile) {
      return null;
    }
    const jsonText = await fs.promises.readFile(
      graphFile,
      "utf8",
    );
    return Graph.fromJson(jsonText);
  }

  async getResource(resourceId: string): Promise<Resource> {
    const fs = await this.ensureFs();
    const source = this.resourceIdToFile(resourceId);
    let response: string;
    try {
      response = await fs.promises.readFile(source, "utf8");
    } catch (e: any) {
      if (e?.code !== 'ENOENT') {
        throw e;
      }
      throw new Error(
        `Resource ${resourceId} is not in the registry, and ${source} (from resourceIdToFile) ` +
        `does not exist. Load the business data holding it into the registry ` +
        `(staticStore.registry.loadFromBusinessDataBytes), or point resourceIdToFile at its file.`,
      );
    }
    // A business data file or a bare resource, read by core.
    const resource = resourcesFromJson(response, source)
      .find(resource => resource.resourceInstance.resourceInstanceId === resourceId);
    if (!resource) {
      throw new Error(
        `Resource ${resourceId} is not in ${source} (from resourceIdToFile). ` +
        `Point resourceIdToFile at the file holding it, or load that file into the registry first.`,
      );
    }
    return resource;
  }

  async getCollection(collectionId: string): Promise<StaticCollection> {
    const fs = await this.ensureFs();
    const jsonPath = this.collectionIdToFile(collectionId);
    let json: string | undefined;
    try {
      json = await fs.promises.readFile(jsonPath, "utf8");
    } catch {
      // Read below, so that a file core can't read is reported as such.
    }
    if (json !== undefined) {
      return collectionFromJson(collectionId, json);
    }
    // JSON not available — try SKOS XML fallback
    const xmlPath = jsonPath.replace(/\.json$/, '.xml');
    if (getBackend() === 'napi') {
      const napi = getNapiModule();
      if (napi && typeof napi.parseSkosXmlToCollection === 'function') {
        const xmlContent = await fs.promises.readFile(xmlPath, "utf8");
        const baseUri = napi.getRdmNamespaceRaw() || "http://localhost/";
        return napi.parseSkosXmlToCollection(xmlContent, baseUri);
      }
      throw new Error(`Collection ${collectionId} not found as JSON and SKOS XML parsing unavailable in NAPI mode`);
    }
    const xmlContent = await fs.promises.readFile(xmlPath, "utf8");
    const { parseSkosXmlToCollection, getRdmNamespaceRaw } = await import("../pkg/alizarin");
    const baseUri = getRdmNamespaceRaw() || "http://localhost/";
    return parseSkosXmlToCollection(xmlContent, baseUri);
  }

  async getResources(
    graphId: string,
    limit: number | null,
    reloadIfSeen: boolean
  ): Promise<Resource[]> {
    if (!this.registry) {
      throw new Error('ArchesClientLocal requires a ResourceRegistry — set via staticStore');
    }
    const fs = await this.ensureFs();
    const resources: Resource[] = [];
    const result = this.graphIdToResourcesFiles(graphId);
    const files = (typeof result[Symbol.asyncIterator] === 'function' || typeof result[Symbol.iterator] === 'function')
      ? result
      : await result;
    for await (const file of files) {
      if (this.__loadedFileCache[graphId] && this.__loadedFileCache[graphId].includes(file)) {
        if (!reloadIfSeen) {
          continue;
        }
      } else {
        if (!this.__loadedFileCache[graphId]) {
          this.__loadedFileCache[graphId] = [];
        }
        this.__loadedFileCache[graphId].push(file);
      }
      // Read as raw bytes — no UTF-8 string, no V8 string length limit.
      // Parsing happens entirely in Rust via loadFromBusinessDataBytes.
      const buffer = await fs.promises.readFile(file);
      const bytes = new Uint8Array(buffer.buffer, buffer.byteOffset, buffer.byteLength);
      const refs = this.registry.loadFromBusinessDataBytes(bytes, true, true);

      for (const ref of refs) {
        if (ref.graph_id !== graphId) continue;
        const sr = this.registry.getFull(ref.resourceinstanceid);
        if (sr) {
          resources.push(sr);
          if (limit && resources.length >= limit) {
            break;
          }
        }
      }
      if (limit && resources.length >= limit) {
        break;
      }
    }
    return resources;
  }

  async getResourceSummaries(
    graphId: string,
    limit: number,
  ): Promise<ResourceSummary[]> {
    if (!this.registry) {
      throw new Error('ArchesClientLocal requires a ResourceRegistry — set via staticStore');
    }
    const fs = await this.ensureFs();
    const registry = this.registry;
    const summaries: ResourceSummary[] = [];
    const result = this.graphIdToResourcesFiles(graphId);
    const files = (typeof result[Symbol.asyncIterator] === 'function' || typeof result[Symbol.iterator] === 'function')
      ? result
      : await result;
    for await (const file of files) {
      const buffer = await fs.promises.readFile(file);
      const bytes = new Uint8Array(buffer.buffer, buffer.byteOffset, buffer.byteLength);
      const refs = registry.loadFromBusinessDataBytes(bytes, false, true);

      for (const ref of refs) {
        if (ref.graph_id !== graphId) continue;
        const summary = registry.getSummary(ref.resourceinstanceid);
        if (summary) {
          summaries.push(summary);
          if (limit && summaries.length >= limit) {
            return summaries;
          }
        }
      }
    }
    return limit ? summaries.slice(0, limit) : summaries;
  }

  async getResourceTiles(resourceId: string): Promise<Tile[]> {
    const resource = await this.getResource(resourceId);
    return resource.getTiles();
  }
}

const archesClient = new ArchesClientRemote("http://localhost:8000");

export {
  archesClient,
  ArchesClient,
  ArchesClientRemoteStatic,
  ArchesClientRemote,
  ArchesClientLocal,
  GraphResult,
};
