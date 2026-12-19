import type { StaticGraphMeta as StaticGraphMetaJson } from "./static/data";
import { GraphMeta, ResourceSummary } from "./static/wrappers";
import { Graph, Resource, ResourceRegistry } from "./static/handles";
import type { Tile } from "./static/handles";
import { StaticCollection } from "./rdm";
/** A graph list: each graph's metadata, by graph id. A remote client gives
 *  Arches' JSON for each, which `GraphManager` reads as a `GraphMeta`. */
declare class GraphResult {
    models: {
        [graphId: string]: GraphMeta;
    };
    constructor(jsonData: {
        models: {
            [graphId: string]: Partial<StaticGraphMetaJson>;
        };
    });
}
declare abstract class ArchesClient {
    registry: ResourceRegistry | null;
    abstract getGraphs(): Promise<GraphResult>;
    abstract getGraph(graph: GraphMeta): Promise<Graph | null>;
    abstract getGraphByIdOnly(graphId: string): Promise<Graph | null>;
    abstract getResources(graphId: string, limit: number, reloadIfSeen: boolean): Promise<Resource[]>;
    abstract getResource(resourceId: string): Promise<Resource>;
    abstract getCollection(collectionId: string): Promise<StaticCollection>;
    abstract getResourceSummaries(graphId: string, limit: number): Promise<ResourceSummary[]>;
    abstract getResourceTiles(resourceId: string): Promise<Tile[]>;
}
declare class ArchesClientRemote extends ArchesClient {
    archesUrl: string;
    constructor(archesUrl: string);
    getGraphs(): Promise<GraphResult>;
    getGraph(graph: GraphMeta): Promise<Graph>;
    getGraphByIdOnly(graphId: string): Promise<Graph>;
    getResource(resourceId: string): Promise<Resource>;
    getCollection(collectionId: string): Promise<StaticCollection>;
    getResources(graphId: string, limit: number, _reloadIfSeen: boolean): Promise<Resource[]>;
    getResourceSummaries(graphId: string, limit: number): Promise<ResourceSummary[]>;
    getResourceTiles(resourceId: string): Promise<Tile[]>;
}
declare class ArchesClientRemoteStatic extends ArchesClient {
    archesUrl: string;
    allGraphFile: () => string;
    graphToGraphFile?: (graph: GraphMeta) => string;
    graphIdToGraphFile: (graphId: string) => string;
    graphIdToResourcesFiles: ((graphId: string) => string[]) | ((graphId: string) => Promise<string[]>) | ((graphId: string) => AsyncGenerator<string>);
    resourceIdToFile: (resourceId: string) => string;
    collectionIdToFile: (collectionId: string) => string;
    constructor(archesUrl: string, { allGraphFile, graphToGraphFile, graphIdToResourcesFiles, resourceIdToFile, collectionIdToFile, graphIdToGraphFile, }?: {
        allGraphFile?: () => string;
        graphToGraphFile?: (graph: GraphMeta) => string;
        graphIdToGraphFile?: (graphId: string) => string;
        graphIdToResourcesFiles?: ((graphId: string) => string[]) | ((graphId: string) => Promise<string[]>) | ((graphId: string) => AsyncGenerator<string>);
        resourceIdToFile?: (resourceId: string) => string;
        collectionIdToFile?: (collectionId: string) => string;
    });
    getGraphs(): Promise<GraphResult>;
    getGraph(graph: GraphMeta): Promise<Graph | null>;
    getGraphByIdOnly(graphId: string): Promise<Graph | null>;
    getResource(resourceId: string): Promise<Resource>;
    getCollection(collectionId: string): Promise<StaticCollection>;
    getResources(graphId: string, limit: number, _reloadIfSeen: boolean): Promise<Resource[]>;
    getResourceSummaries(graphId: string, limit: number): Promise<ResourceSummary[]>;
    getResourceTiles(resourceId: string): Promise<Tile[]>;
}
declare class ArchesClientLocal extends ArchesClient {
    allGraphFile: () => string;
    graphToGraphFile?: (graph: GraphMeta) => string;
    graphIdToGraphFile: (graphId: string) => string;
    graphIdToResourcesFiles: ((graphId: string) => string[]) | ((graphId: string) => Promise<string[]>) | ((graphId: string) => AsyncGenerator<string>);
    resourceIdToFile: (resourceId: string) => string;
    collectionIdToFile: (collectionId: string) => string;
    __loadedFileCache: {
        [graphId: string]: string[];
    };
    private ensureFs;
    constructor({ allGraphFile, graphToGraphFile, graphIdToResourcesFiles, resourceIdToFile, collectionIdToFile, graphIdToGraphFile, }?: {
        allGraphFile?: () => string;
        graphToGraphFile?: (graph: GraphMeta) => string;
        graphIdToGraphFile?: (graphId: string) => string;
        graphIdToResourcesFiles?: ((graphId: string) => string[]) | ((graphId: string) => Promise<string[]>) | ((graphId: string) => AsyncGenerator<string>);
        resourceIdToFile?: (resourceId: string) => string;
        collectionIdToFile?: (collectionId: string) => string;
    });
    getGraphs(): Promise<GraphResult>;
    getGraph(graph: GraphMeta): Promise<Graph | null>;
    getGraphByIdOnly(graphId: string): Promise<Graph | null>;
    getResource(resourceId: string): Promise<Resource>;
    getCollection(collectionId: string): Promise<StaticCollection>;
    getResources(graphId: string, limit: number | null, reloadIfSeen: boolean): Promise<Resource[]>;
    getResourceSummaries(graphId: string, limit: number): Promise<ResourceSummary[]>;
    getResourceTiles(resourceId: string): Promise<Tile[]>;
}
declare const archesClient: ArchesClientRemote;
export { archesClient, ArchesClient, ArchesClientRemoteStatic, ArchesClientRemote, ArchesClientLocal, GraphResult, };
