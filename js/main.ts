import * as client from "./client";
import * as interfaces from "./interfaces";
import { RDM } from "./rdm";
import { ResourceModelWrapper, createWKRM, getWKRMClass, graphManager, staticStore, StaticStore, GraphManager, GraphMutator, getWasmTimings } from "./graphManager";
import * as staticTypes from "./static-types";
import { buildGraphFromModelCsvs, validateModelCsvs, buildResourcesFromBusinessCsv, composeResourceLayers } from "./csvModelLoader";
import type { CsvModelDiagnostic, CsvModelBuildResult, BusinessDataResult, ComposedResourceResult } from "./csvModelLoader";
import { resourceLifecycleState, transitionResourceLifecycle } from "./lifecycle";
import type { LifecycleStateReport, TransitionEvent, TransitionResult } from "./lifecycle";
import { cachedConceptValue, extensionCacheEntry, clearLoadedValueCaches } from "./valueCache";
import type { CachedConceptValue } from "./valueCache";
import * as utils from "./utils";
import * as viewModels from "./viewModels";
import { CardViewModel, CardListViewModel, RootCardViewModel } from "./cardViewModels";
import * as renderers from "./renderers";
import * as nodeConfig from "./nodeConfig";
import { initWasm, setWasmURL, ensureWasmRdmCache, parseSkosXml, parseSkosXmlToCollection, collectionToSkosXml, collectionsToSkosXml, registerExtensionHandler, registerDeriveProvider, hasDeriveProvider, registerExtensionMutation, hasExtensionMutation } from "./_wasm";
import { setBackend, setNapiModule, setWasmModule, getBackend, autoDetectBackend, getRdmCache, setDescriptorLanguages, getDescriptorLanguages, createResourceRegistry, getMemoryUsage, formatMemoryUsage, parseStaticGraph, foldMayMatch, setRdmNamespace, getRdmNamespaceRaw, tilesToTree, cardsToTree, batchTilesToTrees, compareNodes, treeToTiles, batchTreesToTiles, mergeResources, batchMergeResources, resourceIdForKey, resourceLinks, layeredGraphWarnings } from "./backend";
import type { BackendType, MemoryUsage, RegistryStats } from "./backend";
import { loadExtensionWasm, extensionWasmLoader } from "./extensionWasm";
import type { ExtensionWasmSource, ExtensionWasmLoader } from "./extensionWasm";
import { resetTimingStats, getTimingStats, logTimingStats } from "./semantic";
import * as tracing from "./tracing";
import { IStringKeyedObject } from "./interfaces";

// Version injected at build time by Vite
declare const __ALIZARIN_VERSION__: string;
export const version: string = __ALIZARIN_VERSION__;

// Register alizarin JS timing getter for unified tracing
tracing.registerAlizarinTimingGetter(getTimingStats);
// Register detailed WASM timing getter
tracing.registerWasmTimingGetter(getWasmTimings);

// Initialize WASM module - deferred to allow consumers to call setWasmURL() first
// Consumers should await wasmReady before using WASM features
let _wasmReadyResolve: () => void;
const wasmReady = new Promise<void>(resolve => { _wasmReadyResolve = resolve; });

// Hook into initWasm so that wasmReady resolves on ANY successful call —
// not just the auto-init. This is critical for consumers like alizarin-loader
// that poison the auto-init URL and retry with a valid one: extensions
// (@alizarin/clm, @alizarin/filelist) do wasmReady.then(...) to register
// handlers, so wasmReady must resolve once WASM is actually available.
const _origInitWasm = initWasm;
const _wrappedInitWasm = async function() {
  await _origInitWasm();
  _wasmReadyResolve();
};
// Replace the export binding
Object.defineProperty(_wrappedInitWasm, 'name', { value: 'initWasm' });

// Auto-init after a microtask, giving consumers a chance to call setWasmURL() synchronously.
// SILENT: initial auto-init failure is expected when URL hasn't been configured yet.
// Consumers must call initWasm() explicitly if auto-init fails (e.g. after setWasmURL()).
// Note: initWasm() itself skips when ALIZARIN_BACKEND=napi.
Promise.resolve().then(() => _wrappedInitWasm().catch((e) => {
  console.debug("[alizarin] Auto-init WASM deferred:", e?.message || e);
}));

const AlizarinModel = viewModels.ResourceInstanceViewModel;
const setCurrentLanguage = utils.setCurrentLanguage;
const getCurrentLanguage = utils.getCurrentLanguage;
const slugify = utils.slugify;
export type {
  IStringKeyedObject,
  CsvModelDiagnostic,
  CsvModelBuildResult,
  BusinessDataResult,
  ComposedResourceResult,
  LifecycleStateReport,
  TransitionEvent,
  TransitionResult,
};
export {
  AlizarinModel,
  client,
  graphManager,
  GraphManager,
  staticTypes,
  utils,
  slugify,
  viewModels,
  CardViewModel,
  CardListViewModel,
  RootCardViewModel,
  staticStore,
  StaticStore,
  RDM,
  renderers,
  interfaces,
  // WKRM factory (replaces direct WASM WKRM import)
  createWKRM,
  getWKRMClass,
  nodeConfig,
  ResourceModelWrapper,
  GraphMutator,
  setCurrentLanguage,
  getCurrentLanguage,
  setDescriptorLanguages,
  getDescriptorLanguages,
  _wrappedInitWasm as initWasm,
  setWasmURL,
  // An extension's WASM, loaded as core's is (for @alizarin/* extensions)
  loadExtensionWasm,
  extensionWasmLoader,
  wasmReady,
  ensureWasmRdmCache,
  // Legacy timing (deprecated - use tracing instead)
  resetTimingStats,
  getTimingStats,
  logTimingStats,
  // New unified tracing
  tracing,
  // SKOS RDF/XML parsing and serialization
  parseSkosXml,
  parseSkosXmlToCollection,
  collectionToSkosXml,
  collectionsToSkosXml,
  // CSV model loader
  buildGraphFromModelCsvs,
  validateModelCsvs,
  buildResourcesFromBusinessCsv,
  composeResourceLayers,
  // The id a record gets from its key (id_key, slug), before converting it
  resourceIdForKey,
  // A resource's links to other resources, each with its property
  resourceLinks,
  layeredGraphWarnings,
  // Resource instance lifecycles
  resourceLifecycleState,
  transitionResourceLifecycle,
  // What loaded value caches (__cache) hold: concepts and extension entries
  cachedConceptValue,
  extensionCacheEntry,
  clearLoadedValueCaches,
  // Extension function
  registerExtensionHandler,
  // Derive providers from extensions (UTM, Gramadán, ...)
  registerDeriveProvider,
  hasDeriveProvider,
  // Graph mutations from extensions (clm.reference_change_collection, ...)
  registerExtensionMutation,
  hasExtensionMutation,
  // Fold summaries: can a summary's values match a predicate? (pruning)
  foldMayMatch,
  // Backend selection (WASM vs NAPI)
  setBackend,
  setNapiModule,
  setWasmModule,
  getBackend,
  autoDetectBackend,
  // The active backend's RDM cache: the one StaticCollection, RDM and
  // forDisplayJson use (on WASM, the same as ensureWasmRdmCache's)
  getRdmCache,
  createResourceRegistry,
  // Backend-aware graph parsing
  parseStaticGraph,
  // RDM namespace: deterministic IDs, and the base URI for SKOS XML
  setRdmNamespace,
  getRdmNamespaceRaw,
  // Tiles to trees, by node or by card (core, on either backend)
  tilesToTree,
  cardsToTree,
  batchTilesToTrees,
  // Trees to tiles, and resource merging (core, on either backend)
  treeToTiles,
  batchTreesToTiles,
  mergeResources,
  batchMergeResources,
  // Whether two nodes are the same apart from ids (core, on either backend)
  compareNodes,
  // Memory diagnostics
  getMemoryUsage,
  formatMemoryUsage,
};

export type { BackendType, MemoryUsage, RegistryStats, ExtensionWasmSource, ExtensionWasmLoader };
export type { CachedConceptValue };
export type { ValueCacheTables, GetMeta, ResourceLink } from "./interfaces";
export type { RelatedResourceEntry } from "./static/handles";
