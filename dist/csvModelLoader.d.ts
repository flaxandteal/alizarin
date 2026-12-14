/**
 * CSV Model Loader
 *
 * Thin TypeScript wrapper over the WASM `buildGraphFromModelCsvs` and
 * `validateModelCsvs` functions. Parses the 3-CSV format (graph.csv,
 * nodes.csv, collections.csv) and builds an Arches resource model graph
 * with SKOS collections.
 *
 * Each function routes to the native NAPI implementation when that backend
 * is active and exposes it.
 *
 * @module csvModelLoader
 */
export interface CsvModelDiagnostic {
    level: 'Error' | 'Warning';
    file: string;
    line: number | null;
    message: string;
}
export interface CsvModelBuildResult {
    graph: any;
    collections: any[];
}
/**
 * Build a graph and collections from the 3-CSV model format.
 *
 * @param graphCsv - Contents of graph.csv
 * @param nodesCsv - Contents of nodes.csv
 * @param collectionsCsv - Contents of collections.csv, or null
 * @param rdmNamespace - RDM namespace string (UUID or URL) for deterministic ID generation
 * @param autocreateCard - Whether to create cards for nodegroups (default true)
 * @param autocreateWidget - Whether to create widgets for nodes (default true)
 * @returns The built graph and collections
 * @throws Error with diagnostics if validation or build fails
 */
export declare function buildGraphFromModelCsvs(graphCsv: string, nodesCsv: string, collectionsCsv: string | null | undefined, rdmNamespace: string, autocreateCard?: boolean, autocreateWidget?: boolean): CsvModelBuildResult;
/**
 * Validate 3-CSV model files without building.
 *
 * @param graphCsv - Contents of graph.csv
 * @param nodesCsv - Contents of nodes.csv
 * @param collectionsCsv - Contents of collections.csv (optional)
 * @returns Array of diagnostics (errors and warnings)
 */
export declare function validateModelCsvs(graphCsv: string, nodesCsv: string, collectionsCsv?: string): CsvModelDiagnostic[];
export interface BusinessDataResult {
    business_data: {
        resources: any[];
    };
}
/**
 * Build resource instances from a business data CSV.
 *
 * Columns are node aliases (not UUIDs). Concept values are labels
 * resolved against the collections. ResourceIDs generate deterministic UUIDs.
 *
 * @param csvData - Business data CSV with ResourceID as first column
 * @param graph - Built graph JSON (from buildGraphFromModelCsvs)
 * @param collections - Built collections array (from buildGraphFromModelCsvs)
 * @param defaultLanguage - Default language code (default "en")
 * @param strictConcepts - Error on unresolved concept labels (default true)
 * @param uuidNamespace - Layer namespace (a UUID). Given, multi-valued tile IDs are
 *   derived, so the same CSV always yields the same IDs; each layer must use its
 *   own. Omitted, they are random (never colliding across layers, not reproducible).
 * @returns Business data wrapper with resources array
 */
export declare function buildResourcesFromBusinessCsv(csvData: string, graph: any, collections: any[], defaultLanguage?: string, strictConcepts?: boolean, uuidNamespace?: string): BusinessDataResult;
/** The composed resource plus any merge/unify warnings. */
export interface ComposedResourceResult {
    resource: unknown;
    warnings: string[];
}
/**
 * Compose one resource across an ordered layer stack, entirely in memory (no
 * DuckDB) — the binding form of the substrate's `hydrate_layers`.
 *
 * @param resources - The same resource as it appears in each layer, TOPMOST-FIRST
 *   (highest-priority layer first). Tiles are merged (identical tiles deduped,
 *   topmost wins), then cardinality-1 nodegroups are unified PerNodegroup: the
 *   topmost layer overrides a single-valued group whole (no field-by-field
 *   inheritance), while multi-valued nodegroups accumulate across layers.
 * @param baseGraph - The base model `StaticGraph`.
 * @param overlayGraphs - Overlay `StaticGraph`s bottom-to-top (default `[]`);
 *   composition runs against the merged model via `LayeredGraph`.
 * @param strict - Make a cross-layer conflict on a single-valued group an error.
 * @returns `{ resource, warnings }`.
 */
export declare function composeResourceLayers(resources: unknown[], baseGraph: unknown, overlayGraphs?: unknown[], strict?: boolean): ComposedResourceResult;
