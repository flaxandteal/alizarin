/**
 * Node configuration management.
 *
 * TypeScript wrappers around the Rust/WASM NodeConfigManager.
 * Config parsing and storage is done in Rust, shared with Python bindings.
 */

import { INodeConfig } from './interfaces';
import { StaticDomainValue } from './static-types';
import type { Node } from './static/wrappers';
import type { Graph } from './static/handles';
import { getBackend, safeStringify } from './backend';
import {
  WasmNodeConfigManager,
  WasmNodeConfigBoolean,
  WasmNodeConfigConcept,
  WasmNodeConfigDomain,
  WasmStaticDomainValue,
} from '../pkg/alizarin';

// =============================================================================
// Config Type Adapters
// =============================================================================

class StaticNodeConfigBoolean implements INodeConfig {
  private _wasm: WasmNodeConfigBoolean;

  constructor(wasmConfig: WasmNodeConfigBoolean) {
    this._wasm = wasmConfig;
  }

  get i18n_properties(): string[] {
    return [];
  }

  get falseLabel(): {[key: string]: string} {
    return this._wasm.falseLabel as {[key: string]: string};
  }

  get trueLabel(): {[key: string]: string} {
    return this._wasm.trueLabel as {[key: string]: string};
  }
}

class StaticNodeConfigConcept implements INodeConfig {
  private _wasm: WasmNodeConfigConcept;

  constructor(wasmConfig: WasmNodeConfigConcept) {
    this._wasm = wasmConfig;
  }

  get rdmCollection(): string {
    return this._wasm.rdmCollection;
  }
}

/**
 * Builds an extension datatype's config from the config its registered handler
 * supplies (a plain object whose shape the extension defines).
 */
type NodeConfigAdapter = (config: any) => INodeConfig;

// Core models only its own datatypes' configs; an extension (e.g. @alizarin/clm
// for `reference`) registers an adapter for its own on import.
const extensionAdapters = new Map<string, NodeConfigAdapter>();

/** Register how an extension datatype's node config is presented. */
function registerNodeConfigAdapter(datatype: string, adapter: NodeConfigAdapter): void {
  extensionAdapters.set(datatype, adapter);
}

class StaticNodeConfigDomain implements INodeConfig {
  private _wasm: WasmNodeConfigDomain;
  private _optionsCache: StaticDomainValue[] | null = null;

  constructor(wasmConfig: WasmNodeConfigDomain) {
    this._wasm = wasmConfig;
  }

  get i18n_config(): {[key: string]: string} {
    return {};
  }

  get options(): StaticDomainValue[] {
    if (!this._optionsCache) {
      this._optionsCache = this._wasm.options.map((opt: WasmStaticDomainValue) =>
        new StaticDomainValue({
          id: opt.id,
          selected: opt.selected,
          text: opt.text as {[key: string]: string},
        })
      );
    }
    return this._optionsCache;
  }

  getSelected(): StaticDomainValue | undefined {
    const wasmSelected = this._wasm.getSelected();
    if (!wasmSelected) return undefined;
    return new StaticDomainValue({
      id: wasmSelected.id,
      selected: wasmSelected.selected,
      text: wasmSelected.text as {[key: string]: string},
    });
  }

  valueFromId(id: string): StaticDomainValue | undefined {
    const wasmValue = this._wasm.valueFromId(id);
    if (!wasmValue) return undefined;
    return new StaticDomainValue({
      id: wasmValue.id,
      selected: wasmValue.selected,
      text: wasmValue.text as {[key: string]: string},
    });
  }
}

// =============================================================================
// Node Config Manager
// =============================================================================

type NodeConfigType = StaticNodeConfigBoolean | StaticNodeConfigConcept |
                      StaticNodeConfigDomain | INodeConfig;

class NodeConfigManager {
  // Lazy initialization - manager created on first use (after backend is ready)
  private _backendManager: any = null;
  private _cache = new Map<string, NodeConfigType | null>();
  /** The graph handle each graph id's configs were last loaded from. */
  private _graphsLoaded = new Map<string, unknown>();

  private getBackendManager(): any {
    if (!this._backendManager) {
      if (getBackend() === 'napi') {
        // Dynamic import to avoid hard dependency on napi module at parse time
        const napi = (globalThis as any).__alizarin_napi;
        if (napi) {
          this._backendManager = new napi.NapiNodeConfigManager();
        } else {
          // Fallback: try WASM
          this._backendManager = new WasmNodeConfigManager();
        }
      } else {
        this._backendManager = new WasmNodeConfigManager();
      }
    }
    return this._backendManager;
  }

  /** The backend-native manager (WASM or NAPI). Used by forDisplayJson. */
  get wasmManager(): any {
    return this.getBackendManager();
  }

  /**
   * Load `graph`'s node configs. A graph already loaded is skipped; another
   * graph under the same id (the model with a layer's nodes added, or changed
   * by mutation) is loaded over it, and the per-node cache dropped, as it may
   * hold a node's config from before (or `null`, for a node it lacked).
   */
  loadFromGraph(graph: Graph): void {
    const graphId = graph.graphId;
    if (this._graphsLoaded.get(graphId) === graph.handle) return;
    if (this._graphsLoaded.has(graphId)) this._cache.clear();

    const mgr = this.getBackendManager();
    if (typeof mgr.fromGraph === 'function') {
      // WASM path: direct graph loading
      mgr.fromGraph(graph.handle);
    } else if (typeof mgr.buildFromGraph === 'function') {
      // NAPI path: pass the GraphHandle directly
      mgr.buildFromGraph(graph.handle);
    } else if (typeof mgr.buildFromGraphJson === 'function') {
      mgr.buildFromGraphJson(safeStringify(graph.toJSON()));
    }
    this._graphsLoaded.set(graphId, graph.handle);
  }

  /**
   * Load the node configs of the graph registered under `graphId`, plain or
   * layered (every layer's nodes), over what was loaded for that id; the
   * per-node cache is dropped, as in `loadFromGraph`.
   */
  loadRegisteredGraph(graphId: string): void {
    if (this._graphsLoaded.has(graphId)) this._cache.clear();
    this.getBackendManager().loadRegisteredGraph(graphId);
    // No graph handle: a later loadFromGraph for this id loads over it.
    this._graphsLoaded.set(graphId, null);
  }

  retrieve(node: Node): NodeConfigType | null {
    const { nodeId: nodeid, datatype } = node;

    if (this._cache.has(nodeid)) {
      return this._cache.get(nodeid) ?? null;
    }

    const mgr = this.getBackendManager();
    const config = (typeof mgr.hasConfig === 'function' && mgr.hasConfig(nodeid))
      ? this.getConfigFromWasm(nodeid, datatype)
      : null;

    this._cache.set(nodeid, config);
    return config;
  }

  private getConfigFromWasm(nodeid: string, datatype: string): NodeConfigType | null {
    const wasmManager = this.getBackendManager();
    switch (datatype) {
      case 'boolean': {
        const wasm = wasmManager.getBoolean(nodeid);
        return wasm ? new StaticNodeConfigBoolean(wasm) : null;
      }
      case 'domain-value':
      case 'domain-value-list': {
        const wasm = wasmManager.getDomain(nodeid);
        return wasm ? new StaticNodeConfigDomain(wasm) : null;
      }
      case 'concept':
      case 'concept-list': {
        const wasm = wasmManager.getConcept(nodeid);
        return wasm ? new StaticNodeConfigConcept(wasm) : null;
      }
      default: {
        const adapter = extensionAdapters.get(datatype);
        const config = adapter ? wasmManager.getExtensionConfig(nodeid) : null;
        return config ? adapter!(config) : null;
      }
    }
  }

  clear(): void {
    this._cache.clear();
    this._graphsLoaded.clear();
    if (this._backendManager && typeof this._backendManager.clear === 'function') {
      this._backendManager.clear();
    }
  }

  hasGraph(graphId: string): boolean {
    return this._graphsLoaded.has(graphId);
  }
}

const nodeConfigManager = new NodeConfigManager();

export {
  nodeConfigManager,
  StaticNodeConfigDomain,
  StaticNodeConfigBoolean,
  StaticNodeConfigConcept,
  NodeConfigManager,
  registerNodeConfigAdapter,
};
export type { NodeConfigAdapter };
