var __defProp = Object.defineProperty;
var __getProtoOf = Object.getPrototypeOf;
var __reflectGet = Reflect.get;
var __typeError = (msg) => {
  throw TypeError(msg);
};
var __defNormalProp = (obj, key, value) => key in obj ? __defProp(obj, key, { enumerable: true, configurable: true, writable: true, value }) : obj[key] = value;
var __publicField = (obj, key, value) => __defNormalProp(obj, typeof key !== "symbol" ? key + "" : key, value);
var __accessCheck = (obj, member, msg) => member.has(obj) || __typeError("Cannot " + msg);
var __privateGet = (obj, member, getter) => (__accessCheck(obj, member, "read from private field"), getter ? getter.call(obj) : member.get(obj));
var __privateAdd = (obj, member, value) => member.has(obj) ? __typeError("Cannot add the same private member more than once") : member instanceof WeakSet ? member.add(obj) : member.set(obj, value);
var __privateSet = (obj, member, value, setter) => (__accessCheck(obj, member, "write to private field"), setter ? setter.call(obj, value) : member.set(obj, value), value);
var __privateMethod = (obj, member, method) => (__accessCheck(obj, member, "access private method"), method);
var __superGet = (cls, obj, key) => __reflectGet(__getProtoOf(cls), key, obj);
let parseStaticGraph, AlizarinModel, createWKRM, CUSTOM_DATATYPES, ensureWasmRdmCache, extensionCacheEntry, foldMayMatch$1, GraphManager, formatMemoryUsage, getCurrentLanguage, getDescriptorLanguages$1, getMemoryUsage, getRdmNamespaceRaw$1, getTimingStats, getWKRMClass, graphManager, hasDeriveProvider$1, hasExtensionMutation$1, RDM, StaticStore, _wrappedInitWasm, interfaces, logTimingStats, mergeResources$1, nodeConfig, _parseSkosXml, _parseSkosXmlToCollection, _collectionToSkosXml, getBackend, registerDeriveProvider$1, renderers, resetTimingStats, resourceLifecycleState, setBackend, setCurrentLanguage, setDescriptorLanguages$1, setNapiModule, setRdmNamespace$1, setWasmModule, setWasmURL, slugify, staticStore, staticTypes, tilesToTree$1, index, transitionResourceLifecycle, treeToTiles$1, utils, validateModelCsvs, version, viewModels, registerExtensionMutation$1, registerNodeConfigAdapter, CardListViewModel, CardViewModel, GraphMutator, getCurrentLanguage$2, ResourceModelWrapper, RootCardViewModel, autoDetectBackend, batchMergeResources$1, batchTilesToTrees$1, batchTreesToTiles$1, nodeConfigManager, buildGraphFromModelCsvs, buildResourcesFromBusinessCsv, cachedConceptValue, registerExtensionHandler$1, cardsToTree$1, clearLoadedValueCaches, client, _collectionsToSkosXml, wasmReady, compareNodes, composeResourceLayers, createResourceRegistry;
let __tla = (async () => {
  var _tile, _unsorted, _TileDataMap_instances, sort_fn, _a, _b, _c, _d;
  let _backend = "wasm";
  let _napiModule = null;
  let _wasmModule = null;
  setWasmModule = function(mod) {
    _wasmModule = mod;
    installTileData(mod.TileHandle);
    applyCoreLanguage();
  };
  function compareKeys(a, b) {
    const ai = a[Symbol.iterator]();
    const bi = b[Symbol.iterator]();
    for (; ; ) {
      const x = ai.next();
      const y = bi.next();
      if (x.done || y.done) return x.done === y.done ? 0 : x.done ? -1 : 1;
      const d = x.value.codePointAt(0) - y.value.codePointAt(0);
      if (d !== 0) return d;
    }
  }
  const _TileDataMap = class _TileDataMap extends Map {
    constructor(tile, entries) {
      super();
      __privateAdd(this, _TileDataMap_instances);
      __privateAdd(this, _tile);
      __privateAdd(this, _unsorted, false);
      __privateSet(this, _tile, tile);
      for (const [key, value] of entries) super.set(key, value);
    }
    set(key, value) {
      __privateGet(this, _tile).setDataEntry(key, value);
      if (!super.has(key)) __privateSet(this, _unsorted, true);
      super.set(key, value);
      return this;
    }
    entries() {
      __privateMethod(this, _TileDataMap_instances, sort_fn).call(this);
      return super.entries();
    }
    keys() {
      __privateMethod(this, _TileDataMap_instances, sort_fn).call(this);
      return super.keys();
    }
    values() {
      __privateMethod(this, _TileDataMap_instances, sort_fn).call(this);
      return super.values();
    }
    forEach(callback, thisArg) {
      __privateMethod(this, _TileDataMap_instances, sort_fn).call(this);
      super.forEach(callback, thisArg);
    }
    [Symbol.iterator]() {
      return this.entries();
    }
    delete(key) {
      __privateGet(this, _tile).deleteDataEntry(key);
      return super.delete(key);
    }
    clear() {
      for (const key of [
        ...this.keys()
      ]) __privateGet(this, _tile).deleteDataEntry(key);
      super.clear();
    }
  };
  _tile = new WeakMap();
  _unsorted = new WeakMap();
  _TileDataMap_instances = new WeakSet();
  sort_fn = function() {
    if (!__privateGet(this, _unsorted)) return;
    const entries = [
      ...__superGet(_TileDataMap.prototype, this, "entries").call(this)
    ].sort((a, b) => compareKeys(a[0], b[0]));
    __superGet(_TileDataMap.prototype, this, "clear").call(this);
    for (const [k, v] of entries) __superGet(_TileDataMap.prototype, this, "set").call(this, k, v);
    __privateSet(this, _unsorted, false);
  };
  let TileDataMap = _TileDataMap;
  const _tileDataMaps = /* @__PURE__ */ new WeakMap();
  const _tileDataInstalled = Symbol("alizarin.tileData");
  function installTileData(TileClass) {
    if (!TileClass || TileClass.prototype[_tileDataInstalled]) return;
    const native = Object.getOwnPropertyDescriptor(TileClass.prototype, "data");
    if (!(native == null ? void 0 : native.get) || !native.set) return;
    Object.defineProperty(TileClass.prototype, "data", {
      configurable: true,
      enumerable: native.enumerable,
      get() {
        let map = _tileDataMaps.get(this);
        if (!map) {
          const copy = native.get.call(this);
          map = new TileDataMap(this, copy instanceof Map ? copy : Object.entries(copy ?? {}));
          _tileDataMaps.set(this, map);
        }
        return map;
      },
      set(value) {
        native.set.call(this, value instanceof Map ? Object.fromEntries(value) : value);
        _tileDataMaps.delete(this);
      }
    });
    TileClass.prototype[_tileDataInstalled] = true;
  }
  function getWasmModule() {
    if (!_wasmModule) {
      throw new Error('WASM module not loaded. Call initWasm() first, or use setBackend("napi").');
    }
    return _wasmModule;
  }
  setBackend = function(backend) {
    _backend = backend;
    if (backend === "napi") {
      _napiModule = getNapiModule();
    }
  };
  getBackend = function() {
    return _backend;
  };
  function getNapiModule() {
    if (_napiModule) return _napiModule;
    if (globalThis.__alizarin_napi) {
      _napiModule = globalThis.__alizarin_napi;
      installTileData(_napiModule.TileHandle);
      return _napiModule;
    }
    return null;
  }
  setNapiModule = function(mod) {
    _napiModule = mod;
    _backend = "napi";
    installTileData(mod.TileHandle);
    globalThis.__alizarin_napi = mod;
    applyCoreLanguage();
  };
  let _coreLanguage;
  function setCoreLanguage(lang) {
    _coreLanguage = lang;
    applyCoreLanguage();
  }
  function applyCoreLanguage() {
    for (const mod of [
      _wasmModule,
      getNapiModule()
    ]) {
      if (_coreLanguage !== void 0 && mod && typeof mod.setCurrentLanguage === "function") {
        mod.setCurrentLanguage(_coreLanguage);
      }
      if (_descriptorLanguages !== void 0 && mod && typeof mod.setDescriptorLanguages === "function") {
        mod.setDescriptorLanguages(_descriptorLanguages);
      }
    }
  }
  let _descriptorLanguages;
  setDescriptorLanguages$1 = function(languages) {
    if (languages.length === 0 || languages.some((l) => !l.trim() || l === "slug" || l === "point")) {
      throw new Error(`Not languages descriptors can be kept in: ${JSON.stringify(languages)}`);
    }
    _descriptorLanguages = [
      ...languages
    ];
    applyCoreLanguage();
  };
  getDescriptorLanguages$1 = function() {
    return _descriptorLanguages ? [
      ..._descriptorLanguages
    ] : [
      "en"
    ];
  };
  function safeStringify(value) {
    if (value === null || value === void 0) return JSON.stringify(value);
    if (typeof value === "string") return value;
    const isNapiObject = value.constructor && value.constructor.name !== "Object" && value.constructor.name !== "Array" && JSON.stringify(value) === "{}";
    if (isNapiObject) {
      throw new Error(`Cannot JSON.stringify a ${value.constructor.name} instance \u2014 NAPI class getters are not enumerable. Use a direct method instead.`);
    }
    return JSON.stringify(value);
  }
  function createInstanceWrapperForResource(resource, registry, modelId) {
    if (_backend === "napi") {
      const napi = getNapiModule();
      if (!napi) throw new Error("NAPI backend selected but @alizarin/napi not available");
      const wrapper = new napi.NapiResourceInstanceWrapper(modelId ?? resource.resourceinstance.graph_id);
      const resourceId = resource.resourceinstance.resourceinstanceid;
      if (registry && typeof wrapper.loadFromRegistry === "function") {
        const loaded = wrapper.loadFromRegistry(resourceId, registry);
        if (!loaded) {
          loadTilesFromResource(wrapper, resource);
        }
      } else {
        loadTilesFromResource(wrapper, resource);
      }
      return wrapper;
    }
    const { newWASMResourceInstanceWrapperForResource: newWASMResourceInstanceWrapperForResource2 } = getWasmModule();
    return newWASMResourceInstanceWrapperForResource2(resource, modelId ?? null);
  }
  function loadTilesFromResource(wrapper, resource, assumeComprehensive) {
    if (_backend === "napi") {
      const isHandle = resource instanceof getNapiModule().ResourceHandle;
      wrapper.loadTilesFromResource(isHandle ? resource : JSON.stringify(resource), assumeComprehensive);
    } else if (resource instanceof getWasmModule().ResourceHandle) {
      wrapper.loadTilesFromResource(resource, assumeComprehensive);
    } else {
      wrapper.loadTiles(resource.tiles || []);
    }
  }
  function createInstanceWrapperForModel(graphId, resourceId) {
    if (_backend === "napi") {
      const napi = getNapiModule();
      if (!napi) throw new Error("NAPI backend selected but @alizarin/napi not available");
      return new napi.NapiResourceInstanceWrapper(graphId, resourceId ?? null);
    }
    const { newWASMResourceInstanceWrapperForModel: newWASMResourceInstanceWrapperForModel2 } = getWasmModule();
    return newWASMResourceInstanceWrapperForModel2(graphId, resourceId ?? null);
  }
  createResourceRegistry = function() {
    if (_backend === "napi") {
      const napi = getNapiModule();
      if (!napi) throw new Error("NAPI backend selected but @alizarin/napi not available");
      return new napi.RegistryHandle();
    }
    return new (getWasmModule()).RegistryHandle();
  };
  let _rdmCache = null;
  function getRdmCache() {
    if (_rdmCache) return _rdmCache;
    if (_backend === "napi") {
      const napi = getNapiModule();
      if (!napi) throw new Error("NAPI backend selected but @alizarin/napi not available");
      _rdmCache = new napi.NapiRdmCache();
    } else {
      const { WasmRdmCache: WasmRdmCache2 } = getWasmModule();
      _rdmCache = new WasmRdmCache2();
    }
    return _rdmCache;
  }
  registerExtensionHandler$1 = function(datatype, handler) {
    if (_backend === "napi") {
      const napi = getNapiModule();
      if (napi && typeof napi.hasExtensionHandler === "function") {
        if (!napi.hasExtensionHandler(datatype)) {
          console.warn(`[alizarin] Extension handler for '${datatype}' not found in NAPI binary`);
        }
      }
      return;
    }
    const mod = getWasmModule();
    mod.registerExtensionHandler(datatype, handler);
  };
  registerDeriveProvider$1 = function(providerId, provider) {
    if (_backend === "napi") {
      const napi = getNapiModule();
      if (typeof provider !== "bigint") {
        throw new Error(`On the NAPI backend, register ${providerId} with its native module's pointer`);
      }
      const registered = napi.registerDeriveProvider(provider);
      if (registered !== providerId) {
        throw new Error(`Expected derive provider ${providerId}, the native module provides ${registered}`);
      }
      return;
    }
    getWasmModule().registerDeriveProvider(providerId, provider);
  };
  registerExtensionMutation$1 = function(name, handler, conformance) {
    if (_backend === "napi") {
      if (typeof handler !== "bigint") {
        throw new Error(`On the NAPI backend, register ${name} with its native module's pointer`);
      }
      const registered = getNapiModule().registerExtensionMutation(handler);
      if (registered !== name) {
        throw new Error(`Expected extension mutation ${name}, the native module provides ${registered}`);
      }
      return;
    }
    getWasmModule().registerExtensionMutation(name, handler, conformance);
  };
  hasExtensionMutation$1 = function(name) {
    const mod = _backend === "napi" ? getNapiModule() : getWasmModule();
    return mod.hasExtensionMutation(name);
  };
  hasDeriveProvider$1 = function(providerId) {
    const mod = _backend === "napi" ? getNapiModule() : getWasmModule();
    return mod.hasDeriveProvider(providerId);
  };
  foldMayMatch$1 = function(datatype, summary, predicate, config) {
    if (_backend === "napi") {
      const napi = getNapiModule();
      if (!napi) throw new Error("NAPI backend selected but @alizarin/napi not available");
      return napi.foldMayMatch(datatype, summary ?? null, predicate, config ?? null);
    }
    return getWasmModule().foldMayMatch(datatype, summary ?? null, predicate, config ?? null);
  };
  function createResourceModelWrapper(wkrm, graph, defaultAllow) {
    if (_backend === "napi") {
      const napi = getNapiModule();
      if (!napi) throw new Error("NAPI backend selected but @alizarin/napi not available");
      if (napi.GraphHandle && graph instanceof napi.GraphHandle && napi.NapiResourceModelWrapper.fromGraph) {
        return napi.NapiResourceModelWrapper.fromGraph(graph, defaultAllow);
      }
      const graphJson = typeof graph === "string" ? graph : safeStringify(graph);
      return new napi.NapiResourceModelWrapper(graphJson, defaultAllow);
    }
    const { WASMResourceModelWrapper: WASMResourceModelWrapper2, WKRM: WasmWKRM } = getWasmModule();
    return new WASMResourceModelWrapper2(new WasmWKRM(wkrm.meta.toJSON()), graph, defaultAllow);
  }
  function toPascalCase(s) {
    return s.replace(/[_-]/g, " ").split(/\s+/).filter((word) => word.length > 0).map((word) => word.charAt(0).toUpperCase() + word.slice(1)).join("");
  }
  let WKRM$1 = class WKRM {
    constructor(meta) {
      __publicField(this, "graphId");
      __publicField(this, "modelName");
      __publicField(this, "modelClassName");
      __publicField(this, "meta");
      var _a2;
      this.meta = meta instanceof GraphMeta ? meta : GraphMeta.create(meta);
      this.graphId = this.meta.graphId;
      this.modelName = ((_a2 = this.meta.name) == null ? void 0 : _a2.toString()) || "Unnamed";
      this.modelClassName = toPascalCase(this.meta.slug || this.modelName);
    }
  };
  createWKRM = function(meta) {
    return new WKRM$1(meta);
  };
  getWKRMClass = function() {
    return WKRM$1;
  };
  const STATIC_KINDS = /* @__PURE__ */ new Map([
    [
      "StaticGraphMeta",
      "graph_meta"
    ],
    [
      "StaticNode",
      "node"
    ],
    [
      "StaticNodegroup",
      "nodegroup"
    ],
    [
      "StaticEdge",
      "edge"
    ],
    [
      "StaticCard",
      "card"
    ],
    [
      "StaticCardsXNodesXWidgets",
      "cards_x_nodes_x_widgets"
    ],
    [
      "StaticPublication",
      "publication"
    ]
  ]);
  const HANDLE_NAMES = /* @__PURE__ */ new Map([
    [
      "StaticGraph",
      "GraphHandle"
    ],
    [
      "StaticResource",
      "ResourceHandle"
    ],
    [
      "StaticTile",
      "TileHandle"
    ],
    [
      "StaticResourceRegistry",
      "RegistryHandle"
    ]
  ]);
  function createWasmType(className, data) {
    if (_backend === "napi") {
      if (className === "StaticResource") {
        return new (getNapiModule()).ResourceHandle(data);
      }
      const kind = STATIC_KINDS.get(className);
      if (!kind) throw new Error(`Unknown static type: ${className}`);
      return getNapiModule().constructStatic(kind, data);
    }
    const Cls = getWasmModule()[HANDLE_NAMES.get(className) ?? className];
    if (!Cls) throw new Error(`Unknown WASM type: ${className}`);
    return new Cls(data);
  }
  function constructStatic$1(kind, data) {
    return (_backend === "napi" ? getNapiModule() : getWasmModule()).constructStatic(kind, data);
  }
  function summariesFromBusinessDataJson$1(json) {
    return (_backend === "napi" ? getNapiModule() : getWasmModule()).summariesFromBusinessDataJson(json);
  }
  function createStaticGraph(data) {
    if (_backend === "napi") {
      return getNapiModule().GraphHandle.fromJsonString(JSON.stringify(data));
    }
    return new (getWasmModule()).GraphHandle(data);
  }
  function createStaticTile(data) {
    if (_backend === "napi") {
      const napi = getNapiModule();
      const tile = new napi.TileHandle(data.nodegroup_id || "", data.tileid || null, data.sortorder ?? null, data.resourceinstance_id || "", data.parenttile_id || null, data.provisionaledits ?? null);
      if (data.data) {
        tile.data = data.data;
      }
      return tile;
    }
    return createWasmType("StaticTile", data);
  }
  function createStaticResource(data) {
    return createWasmType("StaticResource", data);
  }
  function summaryToMetadata$1(summary) {
    const json = typeof (summary == null ? void 0 : summary.toJSON) === "function" ? summary.toJSON() : summary;
    if (_backend === "napi") {
      const napi = getNapiModule();
      if (!napi) throw new Error("NAPI backend selected but @alizarin/napi not available");
      return napi.summaryToMetadata(json);
    }
    return getWasmModule().summaryToMetadata(json);
  }
  function createStaticResourceFromSummary(summary) {
    const json = typeof (summary == null ? void 0 : summary.toJSON) === "function" ? summary.toJSON() : summary;
    if (_backend === "napi") {
      const napi = getNapiModule();
      if (!napi) throw new Error("NAPI backend selected but @alizarin/napi not available");
      return napi.staticResourceFromSummary(json);
    }
    return getWasmModule().staticResourceFromSummary(json);
  }
  parseStaticGraph = function(jsonText) {
    var _a2;
    if (_backend === "napi") {
      const napi = getNapiModule();
      if ((_a2 = napi == null ? void 0 : napi.GraphHandle) == null ? void 0 : _a2.fromJsonString) {
        return napi.GraphHandle.fromJsonString(jsonText);
      }
      const parsed = JSON.parse(jsonText);
      if (parsed.graph && Array.isArray(parsed.graph) && parsed.graph.length === 1) {
        return parsed.graph[0];
      }
      return parsed;
    }
    return getWasmModule().GraphHandle.fromJsonString(jsonText);
  };
  function applyGraphMutations(graph, mutationsJson) {
    const module2 = _backend === "napi" ? getNapiModule() : getWasmModule();
    return module2.applyMutationsFromJson(graph, mutationsJson);
  }
  function applyGraphMutationsCreate(mutationsJson) {
    const module2 = _backend === "napi" ? getNapiModule() : getWasmModule();
    return module2.applyMutationsCreate(mutationsJson, null);
  }
  function describeField$1(modelName, nodeName, list) {
    const module2 = _backend === "napi" ? getNapiModule() : getWasmModule();
    return module2.describeField(modelName, nodeName, list);
  }
  function describeFieldGroup$1(modelName, nodeName, nodegroupName, list) {
    const module2 = _backend === "napi" ? getNapiModule() : getWasmModule();
    return module2.describeFieldGroup(modelName, nodeName, nodegroupName, list);
  }
  function renderMarkdownFragment$1(input) {
    const module2 = _backend === "napi" ? getNapiModule() : getWasmModule();
    return module2.renderMarkdownFragment(JSON.stringify(input));
  }
  treeToTiles$1 = function(treeJson, graphId, resourceId, idKey, fromCamel, strict, randomIds, scopes, tileNamespace) {
    const module2 = _backend === "napi" ? getNapiModule() : getWasmModule();
    return module2.treeToTiles(treeJson, graphId, resourceId, idKey, fromCamel, strict, randomIds, scopes, tileNamespace);
  };
  batchTreesToTiles$1 = function(treesJson, graphId, idKeys, fromCamel, strict, randomIds, resolveMarkers, scopes, skipExtensions, tileNamespace) {
    const module2 = _backend === "napi" ? getNapiModule() : getWasmModule();
    return module2.batchTreesToTiles(treesJson, graphId, idKeys, fromCamel, strict, randomIds, resolveMarkers, scopes, skipExtensions, tileNamespace);
  };
  mergeResources$1 = function(resourcesJson) {
    const module2 = _backend === "napi" ? getNapiModule() : getWasmModule();
    return module2.mergeResources(resourcesJson);
  };
  batchMergeResources$1 = function(batchesJson, recomputeDescriptors, strict) {
    const module2 = _backend === "napi" ? getNapiModule() : getWasmModule();
    return module2.batchMergeResources(batchesJson, recomputeDescriptors, strict);
  };
  compareNodes = function(a, b) {
    if (_backend === "napi") {
      return getNapiModule().compareNodes(a, b);
    }
    return getWasmModule().StaticNode.compare(a, b);
  };
  function parseStaticResources(jsonText) {
    if (_backend === "napi") {
      return getNapiModule().resourcesFromBusinessDataJson(jsonText);
    }
    return getWasmModule().ResourceHandle.fromBusinessDataJsonString(jsonText);
  }
  function collectionsForTree$1(treeJson, graphId) {
    const module2 = _backend === "napi" ? getNapiModule() : getWasmModule();
    return module2.collectionsForTree(treeJson, graphId);
  }
  function globalRdmHasCollection$1(collectionId) {
    const module2 = _backend === "napi" ? getNapiModule() : getWasmModule();
    return module2.globalRdmHasCollection(collectionId);
  }
  function addToGlobalRdmCacheFromSkosJson$1(json) {
    const module2 = _backend === "napi" ? getNapiModule() : getWasmModule();
    return module2.addToGlobalRdmCacheFromSkosJson(json);
  }
  setRdmNamespace$1 = function(namespace) {
    if (_backend === "napi") {
      const napi = getNapiModule();
      if (!napi) throw new Error("NAPI backend selected but @alizarin/napi not available");
      napi.setRdmNamespace(namespace);
      return;
    }
    getWasmModule().setRdmNamespace(namespace);
  };
  getRdmNamespaceRaw$1 = function() {
    if (_backend === "napi") {
      const napi = getNapiModule();
      if (!napi) throw new Error("NAPI backend selected but @alizarin/napi not available");
      return napi.getRdmNamespaceRaw();
    }
    return getWasmModule().getRdmNamespaceRaw();
  };
  tilesToTree$1 = function(resourceJson) {
    const module2 = _backend === "napi" ? getNapiModule() : getWasmModule();
    return module2.tilesToTree(resourceJson);
  };
  cardsToTree$1 = function(resourceJson) {
    const module2 = _backend === "napi" ? getNapiModule() : getWasmModule();
    return module2.cardsToTree(resourceJson);
  };
  batchTilesToTrees$1 = function(resourcesJson, strict) {
    const module2 = _backend === "napi" ? getNapiModule() : getWasmModule();
    return module2.batchTilesToTrees(resourcesJson, strict);
  };
  getMemoryUsage = function(registry) {
    let jsHeapUsed = 0;
    let jsHeapTotal = 0;
    let rss = 0;
    let wasmMemory = 0;
    if (typeof process !== "undefined" && process.memoryUsage) {
      const mem = process.memoryUsage();
      jsHeapUsed = mem.heapUsed;
      jsHeapTotal = mem.heapTotal;
      rss = mem.rss;
      if (_backend === "wasm") {
        wasmMemory = mem.arrayBuffers || 0;
      }
    }
    const nativeEstimate = Math.max(0, rss - jsHeapTotal - wasmMemory);
    let registryStats;
    if (registry && typeof registry.memoryStats === "function") {
      try {
        registryStats = registry.memoryStats();
      } catch {
      }
    }
    return {
      backend: _backend,
      jsHeapUsed,
      jsHeapTotal,
      wasmMemory,
      rss,
      nativeEstimate,
      registry: registryStats
    };
  };
  formatMemoryUsage = function(memOrRegistry) {
    let mem;
    if (!memOrRegistry) {
      mem = getMemoryUsage();
    } else if (memOrRegistry.backend) {
      mem = memOrRegistry;
    } else {
      mem = getMemoryUsage(memOrRegistry);
    }
    const mb = (bytes) => (bytes / 1024 / 1024).toFixed(0);
    let base;
    if (mem.backend === "wasm") {
      base = `[mem] JS heap: ${mb(mem.jsHeapUsed)}/${mb(mem.jsHeapTotal)}MB | WASM: ${mb(mem.wasmMemory)}MB | RSS: ${mb(mem.rss)}MB`;
    } else {
      base = `[mem] JS heap: ${mb(mem.jsHeapUsed)}/${mb(mem.jsHeapTotal)}MB | native(est): ${mb(mem.nativeEstimate)}MB | RSS: ${mb(mem.rss)}MB`;
    }
    if (mem.registry) {
      const r = mem.registry;
      base += ` | registry: ${r.total} entries (${r.full_count} full, ${r.summary_count} summaries, ${r.total_tiles} tiles)`;
      if (r.tile_bytes_est > 0 || r.cache_bytes_est > 0) {
        base += ` | data est: tiles ~${mb(r.tile_bytes_est)}MB, __cache ~${mb(r.cache_bytes_est)}MB (${r.cache_entries} resources)`;
      }
    }
    return base;
  };
  autoDetectBackend = function() {
    var _a2, _b2;
    if (typeof process !== "undefined" && ((_a2 = process.env) == null ? void 0 : _a2.ALIZARIN_BACKEND)) {
      const env = process.env.ALIZARIN_BACKEND.toLowerCase();
      if (env === "napi" || env === "wasm") return env;
    }
    if (typeof process !== "undefined" && ((_b2 = process.versions) == null ? void 0 : _b2.node)) {
      const napi = getNapiModule();
      if (napi) return "napi";
    }
    return "wasm";
  };
  const REGEX = /^(?:[0-9a-f]{8}-[0-9a-f]{4}-[1-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}|00000000-0000-0000-0000-000000000000|ffffffff-ffff-ffff-ffff-ffffffffffff)$/i;
  function validate(uuid) {
    return typeof uuid === "string" && REGEX.test(uuid);
  }
  function parse(uuid) {
    if (!validate(uuid)) {
      throw TypeError("Invalid UUID");
    }
    let v;
    return Uint8Array.of((v = parseInt(uuid.slice(0, 8), 16)) >>> 24, v >>> 16 & 255, v >>> 8 & 255, v & 255, (v = parseInt(uuid.slice(9, 13), 16)) >>> 8, v & 255, (v = parseInt(uuid.slice(14, 18), 16)) >>> 8, v & 255, (v = parseInt(uuid.slice(19, 23), 16)) >>> 8, v & 255, (v = parseInt(uuid.slice(24, 36), 16)) / 1099511627776 & 255, v / 4294967296 & 255, v >>> 24 & 255, v >>> 16 & 255, v >>> 8 & 255, v & 255);
  }
  const byteToHex = [];
  for (let i = 0; i < 256; ++i) {
    byteToHex.push((i + 256).toString(16).slice(1));
  }
  function unsafeStringify(arr, offset = 0) {
    return (byteToHex[arr[offset + 0]] + byteToHex[arr[offset + 1]] + byteToHex[arr[offset + 2]] + byteToHex[arr[offset + 3]] + "-" + byteToHex[arr[offset + 4]] + byteToHex[arr[offset + 5]] + "-" + byteToHex[arr[offset + 6]] + byteToHex[arr[offset + 7]] + "-" + byteToHex[arr[offset + 8]] + byteToHex[arr[offset + 9]] + "-" + byteToHex[arr[offset + 10]] + byteToHex[arr[offset + 11]] + byteToHex[arr[offset + 12]] + byteToHex[arr[offset + 13]] + byteToHex[arr[offset + 14]] + byteToHex[arr[offset + 15]]).toLowerCase();
  }
  function stringToBytes(str) {
    str = unescape(encodeURIComponent(str));
    const bytes = new Uint8Array(str.length);
    for (let i = 0; i < str.length; ++i) {
      bytes[i] = str.charCodeAt(i);
    }
    return bytes;
  }
  const DNS = "6ba7b810-9dad-11d1-80b4-00c04fd430c8";
  const URL$1 = "6ba7b811-9dad-11d1-80b4-00c04fd430c8";
  function v35(version2, hash, value, namespace, buf, offset) {
    const valueBytes = typeof value === "string" ? stringToBytes(value) : value;
    const namespaceBytes = typeof namespace === "string" ? parse(namespace) : namespace;
    if (typeof namespace === "string") {
      namespace = parse(namespace);
    }
    if ((namespace == null ? void 0 : namespace.length) !== 16) {
      throw TypeError("Namespace must be array-like (16 iterable integer values, 0-255)");
    }
    let bytes = new Uint8Array(16 + valueBytes.length);
    bytes.set(namespaceBytes);
    bytes.set(valueBytes, namespaceBytes.length);
    bytes = hash(bytes);
    bytes[6] = bytes[6] & 15 | version2;
    bytes[8] = bytes[8] & 63 | 128;
    if (buf) {
      offset = offset || 0;
      if (offset < 0 || offset + 16 > buf.length) {
        throw new RangeError(`UUID byte range ${offset}:${offset + 15} is out of buffer bounds`);
      }
      for (let i = 0; i < 16; ++i) {
        buf[offset + i] = bytes[i];
      }
      return buf;
    }
    return unsafeStringify(bytes);
  }
  function f(s, x, y, z) {
    switch (s) {
      case 0:
        return x & y ^ ~x & z;
      case 1:
        return x ^ y ^ z;
      case 2:
        return x & y ^ x & z ^ y & z;
      case 3:
        return x ^ y ^ z;
    }
  }
  function ROTL(x, n) {
    return x << n | x >>> 32 - n;
  }
  function sha1(bytes) {
    const K = [
      1518500249,
      1859775393,
      2400959708,
      3395469782
    ];
    const H = [
      1732584193,
      4023233417,
      2562383102,
      271733878,
      3285377520
    ];
    const newBytes = new Uint8Array(bytes.length + 1);
    newBytes.set(bytes);
    newBytes[bytes.length] = 128;
    bytes = newBytes;
    const l = bytes.length / 4 + 2;
    const N = Math.ceil(l / 16);
    const M = new Array(N);
    for (let i = 0; i < N; ++i) {
      const arr = new Uint32Array(16);
      for (let j = 0; j < 16; ++j) {
        arr[j] = bytes[i * 64 + j * 4] << 24 | bytes[i * 64 + j * 4 + 1] << 16 | bytes[i * 64 + j * 4 + 2] << 8 | bytes[i * 64 + j * 4 + 3];
      }
      M[i] = arr;
    }
    M[N - 1][14] = (bytes.length - 1) * 8 / Math.pow(2, 32);
    M[N - 1][14] = Math.floor(M[N - 1][14]);
    M[N - 1][15] = (bytes.length - 1) * 8 & 4294967295;
    for (let i = 0; i < N; ++i) {
      const W = new Uint32Array(80);
      for (let t = 0; t < 16; ++t) {
        W[t] = M[i][t];
      }
      for (let t = 16; t < 80; ++t) {
        W[t] = ROTL(W[t - 3] ^ W[t - 8] ^ W[t - 14] ^ W[t - 16], 1);
      }
      let a = H[0];
      let b = H[1];
      let c = H[2];
      let d = H[3];
      let e = H[4];
      for (let t = 0; t < 80; ++t) {
        const s = Math.floor(t / 20);
        const T = ROTL(a, 5) + f(s, b, c, d) + e + K[s] + W[t] >>> 0;
        e = d;
        d = c;
        c = ROTL(b, 30) >>> 0;
        b = a;
        a = T;
      }
      H[0] = H[0] + a >>> 0;
      H[1] = H[1] + b >>> 0;
      H[2] = H[2] + c >>> 0;
      H[3] = H[3] + d >>> 0;
      H[4] = H[4] + e >>> 0;
    }
    return Uint8Array.of(H[0] >> 24, H[0] >> 16, H[0] >> 8, H[0], H[1] >> 24, H[1] >> 16, H[1] >> 8, H[1], H[2] >> 24, H[2] >> 16, H[2] >> 8, H[2], H[3] >> 24, H[3] >> 16, H[3] >> 8, H[3], H[4] >> 24, H[4] >> 16, H[4] >> 8, H[4]);
  }
  function v5(value, namespace, buf, offset) {
    return v35(80, sha1, value, namespace, buf, offset);
  }
  v5.DNS = DNS;
  v5.URL = URL$1;
  const DEFAULT_LANGUAGE$1 = "en";
  const SLUG_LENGTH = 20;
  const UUID_NAMESPACE = "1a79f1c8-9505-4bea-a18e-28a053f725ca";
  const UUID_NAMESPACE_COMPRESSION = v5("compression", "1a79f1c8-9505-4bea-a18e-28a053f725ca");
  let currentLanguage;
  getCurrentLanguage$2 = function() {
    return currentLanguage || (typeof navigator != "undefined" && navigator.language || DEFAULT_LANGUAGE$1).slice(0, 2);
  };
  function setCurrentLanguage$2(lang) {
    currentLanguage = lang;
    setCoreLanguage(lang);
  }
  setCoreLanguage(getCurrentLanguage$2());
  function slugify$1(name, maxLength = 100, useUnderscoreForHyphen = false) {
    if (!name || typeof name !== "string") {
      name = `${name}`;
    }
    let slug = name.toLowerCase().trim().replace(/[\s_]+/g, "-").replace(/[^a-z0-9-]/g, "").replace(/-+/g, "-").replace(/^-|-$/g, "").slice(0, maxLength);
    if (useUnderscoreForHyphen) {
      slug = slug.replace("-", "_");
    }
    if (name && !slug) {
      throw new Error(`Slugification resulted in empty string for input: ${name}`);
    }
    slug = slug.substr(0, SLUG_LENGTH);
    return slug;
  }
  class AttrPromise extends Promise {
    [Symbol.toPrimitive](hint) {
      throw new Error(`This value isn't loaded yet: await it before using it as a ${hint === "number" ? "number" : "string"}`);
    }
    toString() {
      return this[Symbol.toPrimitive]("string");
    }
    constructor(executor) {
      super(executor);
      const proxy = new Proxy(this, {
        set: (object, keyObj, value) => {
          if (keyObj.toString() == "id") {
            object.id = value;
          }
          object.then((val) => {
            val[keyObj] = value;
            return val;
          });
          return true;
        },
        get: (object, keyObj) => {
          if (keyObj == "then") {
            return object.then.bind(this);
          }
          if (keyObj == "id") {
            return object.id;
          }
          if (keyObj in object) {
            const value = object[keyObj];
            if (typeof value === "function") {
              return value.bind(object);
            }
            return value;
          }
          const key = keyObj.toString();
          if (key in object) {
            const value = object[key];
            if (typeof value === "function") {
              return value.bind(object);
            }
            return value;
          }
          if (object instanceof Promise) {
            return object.then((val) => {
              return val ? val[keyObj] : val;
            });
          }
          return object[keyObj];
        }
      });
      return proxy;
    }
  }
  const KEY_COMPRESSION_LENGTH = 1e3;
  function generateUuidv5(group, key) {
    if (Array.isArray(key)) {
      let shortKey = "";
      let keyTracker = "";
      key.forEach((k) => {
        if (keyTracker.length + k.length + 1 > KEY_COMPRESSION_LENGTH) {
          shortKey = v5(shortKey + ">" + keyTracker, UUID_NAMESPACE_COMPRESSION);
          keyTracker = k;
        } else {
          keyTracker += ";" + k;
        }
      });
    }
    return v5(`${group[0]}:${group[1]}:${key}`, UUID_NAMESPACE);
  }
  const DESCRIPTOR_FUNCTION_ID = "60000000-0000-0000-0000-000000000001";
  async function buildResourceDescriptors(graph, nodes, wrapper) {
    const { ResourceDescriptors: ResourceDescriptors2 } = await Promise.resolve().then(() => wrappers);
    const descriptors = ResourceDescriptors2.empty();
    const fields = descriptors.toJSON();
    let descriptorConfig = void 0;
    if (graph.functionsXGraphs) {
      const descriptorNode = graph.functionsXGraphs.find((node) => node.functionId === DESCRIPTOR_FUNCTION_ID);
      if (descriptorNode) {
        descriptorConfig = descriptorNode.config;
      }
    }
    if (!descriptorConfig) {
      return descriptors;
    }
    for (const [descriptor, config] of Object.entries(descriptorConfig.descriptor_types)) {
      const semanticNode = nodes.get(config.nodegroup_id);
      let description = config.string_template;
      if (!description) {
        continue;
      }
      let requestedNodes = description.match(/<[A-Za-z _-]*>/g) || [];
      const relevantNodes = [
        ...nodes.values()
      ].filter((node) => node.nodegroupId === config.nodegroup_id && [
        ...requestedNodes
      ].includes(`<${node.name}>`)).map((node) => [
        node.name,
        node.alias || ""
      ]);
      let relevantValues = [];
      if (semanticNode) {
        const retrieved = await wrapper.retrievePseudo(semanticNode.alias || "");
        const pseudo = retrieved ? await retrieved[0] : null;
        let semanticValue = null;
        if (Array.isArray(pseudo)) {
          const item = await pseudo[0];
          semanticValue = item && typeof item.getValue === "function" ? await item.getValue() : item;
        } else if (pseudo) {
          const inner = pseudo.inner;
          if (inner) {
            const outer = await pseudo.getValue();
            relevantValues.push([
              semanticNode.name || "",
              outer ? String(outer) : void 0
            ]);
            semanticValue = await inner.getValue();
          } else {
            semanticValue = await pseudo.getValue();
          }
        }
        if (semanticValue) {
          relevantValues = [
            ...relevantValues,
            ...await Promise.all(relevantNodes.filter(([_, alias]) => semanticValue.__has(alias)).map(([name, alias]) => semanticValue[alias].then((value) => [
              name,
              value
            ])))
          ];
        }
      }
      if (relevantValues) {
        description = relevantValues.reduce((desc, [name, value]) => value ? desc.replace(`<${name}>`, value) : desc, description);
      }
      requestedNodes = description.match(/<[A-Za-z _-]*>/g) || [];
      if (requestedNodes.length) {
        relevantValues = await Promise.all(relevantNodes.map(async ([name, alias]) => {
          const values = await wrapper.retrievePseudo(alias);
          if (!values || values.length === 0) {
            return [
              name,
              void 0
            ];
          }
          const viewModel = values[0];
          const value = viewModel && typeof viewModel.getValue === "function" ? await viewModel.getValue() : viewModel;
          return [
            name,
            typeof value === "string" ? value : void 0
          ];
        }));
        if (relevantValues) {
          description = relevantValues.reduce((desc, [name, value]) => value ? desc.replace(`<${name}>`, value) : desc, description);
        }
      }
      if (descriptor === "name" || descriptor === "description") {
        descriptors.set(descriptor, description);
      } else if (descriptor === "map_popup") {
        descriptors.set("mapPopup", description);
      } else {
        fields[descriptor] = description;
      }
    }
    return descriptors;
  }
  function serializeValuesMap(map) {
    const result = {};
    for (const [key, value] of map.entries()) {
      if (value === void 0) {
        result[key] = null;
      } else if (value === false) {
        result[key] = false;
      } else {
        result[key] = true;
      }
    }
    return result;
  }
  utils = Object.freeze(Object.defineProperty({
    __proto__: null,
    AttrPromise,
    DESCRIPTOR_FUNCTION_ID,
    buildResourceDescriptors,
    generateUuidv5,
    getCurrentLanguage: getCurrentLanguage$2,
    serializeValuesMap,
    setCurrentLanguage: setCurrentLanguage$2,
    slugify: slugify$1
  }, Symbol.toStringTag, {
    value: "Module"
  }));
  class JsonWrapper {
    constructor(json) {
      __publicField(this, "json");
      this.json = json;
    }
    toJSON() {
      return this.json;
    }
  }
  function optional(value) {
    return value === void 0 ? null : value;
  }
  function setOptional(json, key, value) {
    if (value === null || value === void 0) {
      delete json[key];
    } else {
      json[key] = value;
    }
  }
  function unwrap(value) {
    return value instanceof JsonWrapper ? value.toJSON() : value;
  }
  class TranslatableString extends JsonWrapper {
    static from(value, lang = getCurrentLanguage$2()) {
      if (value instanceof TranslatableString) {
        return value;
      }
      if (typeof value === "string") {
        return new TranslatableString({
          [lang]: value
        });
      }
      return new TranslatableString({
        ...value
      });
    }
    get(lang = getCurrentLanguage$2()) {
      const json = this.json;
      if (typeof json[lang] === "string") return json[lang];
      if (typeof json.en === "string") return json.en;
      const lowest = Object.keys(json).sort()[0];
      return lowest === void 0 ? "" : json[lowest];
    }
    set(text, lang = getCurrentLanguage$2()) {
      this.json[lang] = text;
    }
    get languages() {
      return Object.keys(this.json);
    }
    toString() {
      return this.get();
    }
  }
  function translatable$1(existing, value) {
    if (typeof value === "string") {
      return {
        ...existing ?? {},
        [getCurrentLanguage$2()]: value
      };
    }
    return unwrap(value);
  }
  function readTranslatable(value) {
    return value === null || value === void 0 ? null : new TranslatableString(value);
  }
  class Node extends JsonWrapper {
    static create(json) {
      return new Node(constructStatic$1("node", json));
    }
    static compare(a, b) {
      return compareNodes(unwrap(a), unwrap(b));
    }
    copy() {
      return new Node(structuredClone(this.json));
    }
    get nodeId() {
      return this.json.nodeid;
    }
    set nodeId(value) {
      this.json.nodeid = value;
    }
    get name() {
      return this.json.name;
    }
    set name(value) {
      this.json.name = value;
    }
    get alias() {
      return this.json.alias;
    }
    set alias(value) {
      this.json.alias = value;
    }
    get datatype() {
      return this.json.datatype;
    }
    set datatype(value) {
      this.json.datatype = value;
    }
    get nodegroupId() {
      return this.json.nodegroup_id;
    }
    set nodegroupId(value) {
      this.json.nodegroup_id = value;
    }
    get graphId() {
      return this.json.graph_id;
    }
    set graphId(value) {
      this.json.graph_id = value;
    }
    get isCollector() {
      return this.json.is_collector;
    }
    set isCollector(value) {
      this.json.is_collector = value;
    }
    get isRequired() {
      return this.json.isrequired;
    }
    set isRequired(value) {
      this.json.isrequired = value;
    }
    get exportable() {
      return this.json.exportable;
    }
    set exportable(value) {
      this.json.exportable = value;
    }
    get sortOrder() {
      return this.json.sortorder;
    }
    set sortOrder(value) {
      this.json.sortorder = value;
    }
    get config() {
      return this.json.config;
    }
    set config(value) {
      this.json.config = value;
    }
    get parentProperty() {
      return this.json.parentproperty;
    }
    set parentProperty(value) {
      this.json.parentproperty = value;
    }
    get ontologyClass() {
      return this.json.ontologyclass;
    }
    set ontologyClass(value) {
      this.json.ontologyclass = value;
    }
    get description() {
      return readTranslatable(this.json.description);
    }
    set description(value) {
      this.json.description = value === null ? null : translatable$1(this.json.description, value);
    }
    get fieldName() {
      return this.json.fieldname;
    }
    set fieldName(value) {
      this.json.fieldname = value;
    }
    get hasCustomAlias() {
      return this.json.hascustomalias;
    }
    set hasCustomAlias(value) {
      this.json.hascustomalias = value;
    }
    get isSearchable() {
      return this.json.issearchable;
    }
    set isSearchable(value) {
      this.json.issearchable = value;
    }
    get isTopNode() {
      return this.json.istopnode;
    }
    set isTopNode(value) {
      this.json.istopnode = value;
    }
    get sourceBranchPublicationId() {
      return this.json.sourcebranchpublication_id;
    }
    set sourceBranchPublicationId(value) {
      this.json.sourcebranchpublication_id = value;
    }
    get sourceIdentifierId() {
      return optional(this.json.source_identifier_id);
    }
    set sourceIdentifierId(value) {
      setOptional(this.json, "source_identifier_id", value);
    }
    get isImmutable() {
      return optional(this.json.is_immutable);
    }
    set isImmutable(value) {
      setOptional(this.json, "is_immutable", value);
    }
  }
  class Nodegroup extends JsonWrapper {
    static create(json) {
      return new Nodegroup(constructStatic$1("nodegroup", json));
    }
    copy() {
      return new Nodegroup(structuredClone(this.json));
    }
    get nodegroupId() {
      return this.json.nodegroupid;
    }
    set nodegroupId(value) {
      this.json.nodegroupid = value;
    }
    get cardinality() {
      return this.json.cardinality;
    }
    set cardinality(value) {
      this.json.cardinality = value;
    }
    get parentNodegroupId() {
      return this.json.parentnodegroup_id;
    }
    set parentNodegroupId(value) {
      this.json.parentnodegroup_id = value;
    }
    get legacyGroupId() {
      return this.json.legacygroupid;
    }
    set legacyGroupId(value) {
      this.json.legacygroupid = value;
    }
    get groupingNodeId() {
      return optional(this.json.grouping_node_id);
    }
    set groupingNodeId(value) {
      setOptional(this.json, "grouping_node_id", value);
    }
    get sourceBranchGraphId() {
      return optional(this.json.sourcebranch_graph_id);
    }
    set sourceBranchGraphId(value) {
      setOptional(this.json, "sourcebranch_graph_id", value);
    }
  }
  class Edge extends JsonWrapper {
    static create(json) {
      return new Edge(constructStatic$1("edge", json));
    }
    copy() {
      return new Edge(structuredClone(this.json));
    }
    get domainNodeId() {
      return this.json.domainnode_id;
    }
    set domainNodeId(value) {
      this.json.domainnode_id = value;
    }
    get rangeNodeId() {
      return this.json.rangenode_id;
    }
    set rangeNodeId(value) {
      this.json.rangenode_id = value;
    }
    get edgeId() {
      return this.json.edgeid;
    }
    set edgeId(value) {
      this.json.edgeid = value;
    }
    get graphId() {
      return this.json.graph_id;
    }
    set graphId(value) {
      this.json.graph_id = value;
    }
    get name() {
      return this.json.name;
    }
    set name(value) {
      this.json.name = value;
    }
    get ontologyProperty() {
      return this.json.ontologyproperty;
    }
    set ontologyProperty(value) {
      this.json.ontologyproperty = value;
    }
    get description() {
      return this.json.description;
    }
    set description(value) {
      this.json.description = value;
    }
    get sourceIdentifierId() {
      return optional(this.json.source_identifier_id);
    }
    set sourceIdentifierId(value) {
      setOptional(this.json, "source_identifier_id", value);
    }
  }
  class Constraint extends JsonWrapper {
    static create(json) {
      return new Constraint(constructStatic$1("constraint", json));
    }
    get cardId() {
      return this.json.card_id;
    }
    set cardId(value) {
      this.json.card_id = value;
    }
    get constraintId() {
      return this.json.constraintid;
    }
    set constraintId(value) {
      this.json.constraintid = value;
    }
    get nodes() {
      return this.json.nodes;
    }
    set nodes(value) {
      this.json.nodes = value;
    }
    get uniqueToAllInstances() {
      return this.json.uniquetoallinstances;
    }
    set uniqueToAllInstances(value) {
      this.json.uniquetoallinstances = value;
    }
  }
  class Card extends JsonWrapper {
    static create(json) {
      return new Card(constructStatic$1("card", json));
    }
    get active() {
      return this.json.active;
    }
    set active(value) {
      this.json.active = value;
    }
    get cardId() {
      return this.json.cardid;
    }
    set cardId(value) {
      this.json.cardid = value;
    }
    get componentId() {
      return this.json.component_id;
    }
    set componentId(value) {
      this.json.component_id = value;
    }
    get config() {
      return optional(this.json.config);
    }
    set config(value) {
      setOptional(this.json, "config", value);
    }
    get constraints() {
      return this.json.constraints.map((c) => new Constraint(c));
    }
    set constraints(value) {
      this.json.constraints = value.map(unwrap);
    }
    get cssClass() {
      return optional(this.json.cssclass);
    }
    set cssClass(value) {
      setOptional(this.json, "cssclass", value);
    }
    get description() {
      return readTranslatable(this.json.description);
    }
    set description(value) {
      this.json.description = value === null ? null : translatable$1(this.json.description, value);
    }
    get graphId() {
      return this.json.graph_id;
    }
    set graphId(value) {
      this.json.graph_id = value;
    }
    get helpEnabled() {
      return this.json.helpenabled;
    }
    set helpEnabled(value) {
      this.json.helpenabled = value;
    }
    get helpText() {
      return new TranslatableString(this.json.helptext);
    }
    set helpText(value) {
      this.json.helptext = translatable$1(this.json.helptext, value);
    }
    get helpTitle() {
      return new TranslatableString(this.json.helptitle);
    }
    set helpTitle(value) {
      this.json.helptitle = translatable$1(this.json.helptitle, value);
    }
    get instructions() {
      return new TranslatableString(this.json.instructions);
    }
    set instructions(value) {
      this.json.instructions = translatable$1(this.json.instructions, value);
    }
    get isEditable() {
      return this.json.is_editable;
    }
    set isEditable(value) {
      this.json.is_editable = value;
    }
    get name() {
      return new TranslatableString(this.json.name);
    }
    set name(value) {
      this.json.name = translatable$1(this.json.name, value);
    }
    get nodegroupId() {
      return this.json.nodegroup_id;
    }
    set nodegroupId(value) {
      this.json.nodegroup_id = value;
    }
    get sortOrder() {
      return this.json.sortorder;
    }
    set sortOrder(value) {
      this.json.sortorder = value;
    }
    get visible() {
      return this.json.visible;
    }
    set visible(value) {
      this.json.visible = value;
    }
    get sourceIdentifierId() {
      return optional(this.json.source_identifier_id);
    }
    set sourceIdentifierId(value) {
      setOptional(this.json, "source_identifier_id", value);
    }
  }
  class CardsXNodesXWidgets extends JsonWrapper {
    static create(json) {
      return new CardsXNodesXWidgets(constructStatic$1("cards_x_nodes_x_widgets", json));
    }
    get cardId() {
      return this.json.card_id;
    }
    set cardId(value) {
      this.json.card_id = value;
    }
    get config() {
      return this.json.config;
    }
    set config(value) {
      this.json.config = value;
    }
    get id() {
      return this.json.id;
    }
    set id(value) {
      this.json.id = value;
    }
    get label() {
      return new TranslatableString(this.json.label);
    }
    set label(value) {
      this.json.label = translatable$1(this.json.label, value);
    }
    get nodeId() {
      return this.json.node_id;
    }
    set nodeId(value) {
      this.json.node_id = value;
    }
    get sortOrder() {
      return this.json.sortorder;
    }
    set sortOrder(value) {
      this.json.sortorder = value;
    }
    get visible() {
      return this.json.visible;
    }
    set visible(value) {
      this.json.visible = value;
    }
    get widgetId() {
      return this.json.widget_id;
    }
    set widgetId(value) {
      this.json.widget_id = value;
    }
    get sourceIdentifierId() {
      return optional(this.json.source_identifier_id);
    }
    set sourceIdentifierId(value) {
      setOptional(this.json, "source_identifier_id", value);
    }
  }
  class FunctionsXGraphs extends JsonWrapper {
    static create(json) {
      return new FunctionsXGraphs(constructStatic$1("functions_x_graphs", json));
    }
    copy() {
      return new FunctionsXGraphs(structuredClone(this.json));
    }
    get config() {
      return this.json.config;
    }
    set config(value) {
      this.json.config = value;
    }
    get functionId() {
      return this.json.function_id;
    }
    set functionId(value) {
      this.json.function_id = value;
    }
    get graphId() {
      return this.json.graph_id;
    }
    set graphId(value) {
      this.json.graph_id = value;
    }
    get id() {
      return this.json.id;
    }
    set id(value) {
      this.json.id = value;
    }
  }
  class Publication extends JsonWrapper {
    static create(json) {
      return new Publication(constructStatic$1("publication", json));
    }
    copy() {
      return new Publication(structuredClone(this.json));
    }
    get graphId() {
      return this.json.graph_id;
    }
    set graphId(value) {
      this.json.graph_id = value;
    }
    get notes() {
      return this.json.notes;
    }
    set notes(value) {
      this.json.notes = value;
    }
    get publicationId() {
      return this.json.publicationid;
    }
    set publicationId(value) {
      this.json.publicationid = value;
    }
    get publishedTime() {
      return this.json.published_time;
    }
    set publishedTime(value) {
      this.json.published_time = value;
    }
  }
  class GraphMeta extends JsonWrapper {
    static create(json) {
      return new GraphMeta(constructStatic$1("graph_meta", json));
    }
    extra(name) {
      return optional(this.json[name]);
    }
    get graphId() {
      return this.json.graphid;
    }
    set graphId(value) {
      this.json.graphid = value;
    }
    get author() {
      return this.json.author;
    }
    set author(value) {
      this.json.author = value;
    }
    get cards() {
      return this.json.cards;
    }
    set cards(value) {
      this.json.cards = value;
    }
    get cardsXNodesXWidgets() {
      return this.json.cards_x_nodes_x_widgets;
    }
    set cardsXNodesXWidgets(value) {
      this.json.cards_x_nodes_x_widgets = value;
    }
    get color() {
      return this.json.color;
    }
    set color(value) {
      this.json.color = value;
    }
    get description() {
      return readTranslatable(this.json.description);
    }
    set description(value) {
      this.json.description = value === null ? null : translatable$1(this.json.description, value);
    }
    get edges() {
      return this.json.edges;
    }
    set edges(value) {
      this.json.edges = value;
    }
    get iconClass() {
      return this.json.iconclass;
    }
    set iconClass(value) {
      this.json.iconclass = value;
    }
    get isEditable() {
      return this.json.is_editable;
    }
    set isEditable(value) {
      this.json.is_editable = value;
    }
    get isResource() {
      return this.json.isresource;
    }
    set isResource(value) {
      this.json.isresource = value;
    }
    get jsonLdContext() {
      return this.json.jsonldcontext;
    }
    set jsonLdContext(value) {
      this.json.jsonldcontext = value;
    }
    get name() {
      return readTranslatable(this.json.name);
    }
    set name(value) {
      this.json.name = value === null ? null : translatable$1(this.json.name, value);
    }
    get nodegroups() {
      return this.json.nodegroups;
    }
    set nodegroups(value) {
      this.json.nodegroups = value;
    }
    get nodes() {
      return this.json.nodes;
    }
    set nodes(value) {
      this.json.nodes = value;
    }
    get ontologyId() {
      return this.json.ontology_id;
    }
    set ontologyId(value) {
      this.json.ontology_id = value;
    }
    get publication() {
      return this.json.publication;
    }
    set publication(value) {
      this.json.publication = value;
    }
    get relatableResourceModelIds() {
      return this.json.relatable_resource_model_ids;
    }
    set relatableResourceModelIds(value) {
      this.json.relatable_resource_model_ids = value;
    }
    get resource2ResourceConstraints() {
      return this.json.resource_2_resource_constraints;
    }
    set resource2ResourceConstraints(value) {
      this.json.resource_2_resource_constraints = value;
    }
    get root() {
      return this.json.root === null ? null : new Node(this.json.root);
    }
    set root(value) {
      this.json.root = value === null ? null : unwrap(value);
    }
    get slug() {
      return this.json.slug;
    }
    set slug(value) {
      this.json.slug = value;
    }
    get subtitle() {
      return readTranslatable(this.json.subtitle);
    }
    set subtitle(value) {
      this.json.subtitle = value === null ? null : translatable$1(this.json.subtitle, value);
    }
    get version() {
      return this.json.version;
    }
    set version(value) {
      this.json.version = value;
    }
  }
  function resolveLanguage(held, lang) {
    const find = (l) => {
      const trimmed = l == null ? void 0 : l.trim();
      return trimmed && held.includes(trimmed) ? trimmed : void 0;
    };
    return find(lang) ?? find(getCurrentLanguage$2()) ?? find("en") ?? [
      ...held
    ].sort()[0];
  }
  class DescriptorString extends String {
    constructor(byLanguage, lang) {
      const language = resolveLanguage(Object.keys(byLanguage), lang) ?? "";
      super(byLanguage[language] ?? "");
      __publicField(this, "language");
      __publicField(this, "byLanguage");
      this.language = language;
      this.byLanguage = {
        ...byLanguage
      };
    }
    get(lang) {
      const language = resolveLanguage(Object.keys(this.byLanguage), lang);
      return language === void 0 ? "" : this.byLanguage[language];
    }
    get languages() {
      return Object.keys(this.byLanguage).sort();
    }
    get translations() {
      return {
        ...this.byLanguage
      };
    }
  }
  const DESCRIPTOR_KEYS = [
    "name",
    "map_popup",
    "description"
  ];
  const DESCRIPTOR_FIELD_KEYS = {
    name: "name",
    mapPopup: "map_popup",
    description: "description"
  };
  class ResourceDescriptors extends JsonWrapper {
    static create(json) {
      return new ResourceDescriptors(constructStatic$1("resource_descriptors", json));
    }
    static empty() {
      return new ResourceDescriptors({});
    }
    isEmpty() {
      return this.entries().every(([, entry]) => DESCRIPTOR_KEYS.every((key) => entry[key] == null)) && this.json.slug == null && this.json.point == null;
    }
    copy() {
      return new ResourceDescriptors(structuredClone(this.json));
    }
    get languages() {
      return this.entries().map(([language]) => language).sort();
    }
    get(field, lang) {
      const byLanguage = {};
      for (const [language, entry] of this.entries()) {
        const text = entry[DESCRIPTOR_FIELD_KEYS[field]];
        if (typeof text === "string") byLanguage[language] = text;
      }
      return Object.keys(byLanguage).length ? new DescriptorString(byLanguage, lang) : null;
    }
    set(field, value) {
      const key = DESCRIPTOR_FIELD_KEYS[field];
      const byLanguage = typeof value === "string" ? {
        [getCurrentLanguage$2()]: value
      } : value;
      if (typeof value !== "string") {
        for (const [, entry] of this.entries()) delete entry[key];
      }
      const translations = byLanguage instanceof DescriptorString ? byLanguage.translations : byLanguage;
      for (const [language, text] of Object.entries(translations ?? {})) {
        const entry = this.json[language];
        if (typeof entry === "object") {
          entry[key] = text;
        } else {
          this.json[language] = {
            [key]: text
          };
        }
      }
    }
    entries() {
      return Object.entries(this.json).filter((pair) => typeof pair[1] === "object" && pair[1] !== null);
    }
    get name() {
      return this.get("name");
    }
    set name(value) {
      this.set("name", value);
    }
    get mapPopup() {
      return this.get("mapPopup");
    }
    set mapPopup(value) {
      this.set("mapPopup", value);
    }
    get description() {
      return this.get("description");
    }
    set description(value) {
      this.set("description", value);
    }
    get slug() {
      return optional(this.json.slug);
    }
    set slug(value) {
      setOptional(this.json, "slug", value);
    }
    get point() {
      return optional(this.json.point);
    }
    set point(value) {
      setOptional(this.json, "point", value);
    }
  }
  function readDescriptors(json) {
    return json === void 0 ? null : new ResourceDescriptors(json);
  }
  class ResourceSummary extends JsonWrapper {
    static create(json) {
      return new ResourceSummary(constructStatic$1("resource_summary", json));
    }
    static fromBusinessData(json) {
      return summariesFromBusinessDataJson$1(json).map((s) => new ResourceSummary(s));
    }
    copy() {
      return new ResourceSummary(structuredClone(this.json));
    }
    toMetadata() {
      return new ResourceMetadata(summaryToMetadata$1(this.json));
    }
    get resourceInstanceId() {
      return this.json.resourceinstanceid;
    }
    set resourceInstanceId(value) {
      this.json.resourceinstanceid = value;
    }
    get graphId() {
      return this.json.graph_id;
    }
    set graphId(value) {
      this.json.graph_id = value;
    }
    get name() {
      return this.json.name;
    }
    set name(value) {
      this.json.name = value;
    }
    get descriptors() {
      return readDescriptors(this.json.descriptors);
    }
    set descriptors(value) {
      setOptional(this.json, "descriptors", value === null ? null : unwrap(value));
    }
    get metadata() {
      return this.json.metadata;
    }
    set metadata(value) {
      this.json.metadata = value;
    }
    get createdTime() {
      return optional(this.json.createdtime);
    }
    set createdTime(value) {
      setOptional(this.json, "createdtime", value);
    }
    get lastModified() {
      return optional(this.json.lastmodified);
    }
    set lastModified(value) {
      setOptional(this.json, "lastmodified", value);
    }
    get publicationId() {
      return optional(this.json.publication_id);
    }
    set publicationId(value) {
      setOptional(this.json, "publication_id", value);
    }
    get principalUserId() {
      return optional(this.json.principaluser_id);
    }
    set principalUserId(value) {
      setOptional(this.json, "principaluser_id", value);
    }
    get legacyId() {
      return this.json.legacyid;
    }
    set legacyId(value) {
      this.json.legacyid = value;
    }
    get graphPublicationId() {
      return optional(this.json.graph_publication_id);
    }
    set graphPublicationId(value) {
      setOptional(this.json, "graph_publication_id", value);
    }
    get resourceInstanceLifecycleStateId() {
      return optional(this.json.resource_instance_lifecycle_state_id);
    }
    set resourceInstanceLifecycleStateId(value) {
      setOptional(this.json, "resource_instance_lifecycle_state_id", value);
    }
    get lifecycleStateConflict() {
      return this.json.lifecycle_state_conflict ?? [];
    }
    set lifecycleStateConflict(value) {
      setOptional(this.json, "lifecycle_state_conflict", value.length ? value : null);
    }
  }
  class ResourceMetadata extends JsonWrapper {
    static create(json) {
      return new ResourceMetadata(constructStatic$1("resource_metadata", json));
    }
    copy() {
      return new ResourceMetadata(structuredClone(this.json));
    }
    get descriptors() {
      return new ResourceDescriptors(this.json.descriptors);
    }
    set descriptors(value) {
      this.json.descriptors = unwrap(value);
    }
    get graphId() {
      return this.json.graph_id;
    }
    set graphId(value) {
      this.json.graph_id = value;
    }
    get name() {
      return this.json.name;
    }
    set name(value) {
      this.json.name = value;
    }
    get resourceInstanceId() {
      return this.json.resourceinstanceid;
    }
    set resourceInstanceId(value) {
      this.json.resourceinstanceid = value;
    }
    get publicationId() {
      return optional(this.json.publication_id);
    }
    set publicationId(value) {
      setOptional(this.json, "publication_id", value);
    }
    get principalUserId() {
      return optional(this.json.principaluser_id);
    }
    set principalUserId(value) {
      setOptional(this.json, "principaluser_id", value);
    }
    get legacyId() {
      return this.json.legacyid;
    }
    set legacyId(value) {
      this.json.legacyid = value;
    }
    get graphPublicationId() {
      return optional(this.json.graph_publication_id);
    }
    set graphPublicationId(value) {
      setOptional(this.json, "graph_publication_id", value);
    }
    get createdTime() {
      return optional(this.json.createdtime);
    }
    set createdTime(value) {
      setOptional(this.json, "createdtime", value);
    }
    get lastModified() {
      return optional(this.json.lastmodified);
    }
    set lastModified(value) {
      setOptional(this.json, "lastmodified", value);
    }
    get resourceInstanceLifecycleStateId() {
      return optional(this.json.resource_instance_lifecycle_state_id);
    }
    set resourceInstanceLifecycleStateId(value) {
      setOptional(this.json, "resource_instance_lifecycle_state_id", value);
    }
    get lifecycleStateConflict() {
      return this.json.lifecycle_state_conflict ?? [];
    }
    set lifecycleStateConflict(value) {
      setOptional(this.json, "lifecycle_state_conflict", value.length ? value : null);
    }
  }
  class ResourceReference extends JsonWrapper {
    static create(json) {
      return new ResourceReference(constructStatic$1("resource_reference", json));
    }
    copy() {
      return new ResourceReference(structuredClone(this.json));
    }
    get id() {
      return this.json.id;
    }
    set id(value) {
      this.json.id = value;
    }
    get graphId() {
      return this.json.graphId;
    }
    set graphId(value) {
      this.json.graphId = value;
    }
    get type() {
      return optional(this.json.type);
    }
    set type(value) {
      setOptional(this.json, "type", value);
    }
    get title() {
      return optional(this.json.title);
    }
    set title(value) {
      setOptional(this.json, "title", value);
    }
    get root() {
      return optional(this.json.root);
    }
    set root(value) {
      setOptional(this.json, "root", value);
    }
    get meta() {
      return optional(this.json.meta);
    }
    set meta(value) {
      setOptional(this.json, "meta", value);
    }
  }
  const wrappers = Object.freeze(Object.defineProperty({
    __proto__: null,
    Card,
    CardsXNodesXWidgets,
    Constraint,
    DescriptorString,
    Edge,
    FunctionsXGraphs,
    GraphMeta,
    JsonWrapper,
    Node,
    Nodegroup,
    Publication,
    ResourceDescriptors,
    ResourceMetadata,
    ResourceReference,
    ResourceSummary,
    TranslatableString,
    resolveLanguage
  }, Symbol.toStringTag, {
    value: "Module"
  }));
  function plain(value) {
    if (Array.isArray(value)) return value.map(plain);
    const native = value;
    if (native && typeof native.free === "function" && typeof native.toJSON === "function") {
      const json = native.toJSON();
      native.free();
      return json;
    }
    return value === void 0 ? null : value;
  }
  function deepFreeze(value) {
    if (value !== null && typeof value === "object" && !Object.isFrozen(value)) {
      Object.freeze(value);
      for (const inner of Object.values(value)) deepFreeze(inner);
    }
    return value;
  }
  function tileJson(tile) {
    return tile instanceof Tile ? tile.toJSON() : tile;
  }
  const _Graph = class _Graph {
    constructor(handle) {
      __publicField(this, "fields", /* @__PURE__ */ new Map());
      __publicField(this, "wrapped", /* @__PURE__ */ new Map());
      __publicField(this, "whole", null);
      __publicField(this, "byAlias", null);
      __publicField(this, "byId", null);
      __publicField(this, "nodegroupById", null);
      __publicField(this, "childEdges", null);
      this.handle = handle;
    }
    static from(handle) {
      let graph = _Graph.byHandle.get(handle);
      if (!graph) {
        graph = new _Graph(handle);
        _Graph.byHandle.set(handle, graph);
      }
      return graph;
    }
    static fromJson(text) {
      return _Graph.from(parseStaticGraph(text));
    }
    static create(json) {
      return _Graph.from(createStaticGraph(json));
    }
    static new(params, published = true) {
      return _Graph.from(applyGraphMutationsCreate(JSON.stringify({
        mutations: [
          {
            ["CreateGraph"]: {
              name: params.name,
              is_resource: params.isResource,
              root_alias: params.rootAlias,
              root_ontology_class: params.rootOntologyClass ?? null,
              graph_id: params.graphId,
              author: params.author,
              description: params.description,
              ontology_id: params.ontologyId ?? null
            }
          }
        ],
        options: {
          skip_publication: !published
        }
      })));
    }
    field(key) {
      if (!this.fields.has(key)) {
        const value = key in this.handle ? plain(this.handle[key]) : this.toJSON()[key] ?? null;
        this.fields.set(key, deepFreeze(value));
      }
      return this.fields.get(key);
    }
    wrap(key, make) {
      if (!this.wrapped.has(key)) {
        const json = this.field(key);
        this.wrapped.set(key, json === null ? null : make(json));
      }
      return this.wrapped.get(key);
    }
    list(key, Wrapper) {
      return this.wrap(key, (items) => Object.freeze(items.map((item) => new Wrapper(item))));
    }
    toJSON() {
      if (this.whole === null) {
        this.whole = deepFreeze(plain(this.handle.toJSON()));
      }
      return this.whole;
    }
    copy() {
      return _Graph.from(this.handle.copy());
    }
    overrideDescriptorTemplate(descriptorType, template) {
      this.handle.overrideDescriptorTemplate(descriptorType, template);
      this.fields.clear();
      this.wrapped.clear();
      this.whole = null;
      this.byAlias = this.byId = this.nodegroupById = this.childEdges = null;
    }
    schema() {
      return this.handle.getSchema();
    }
    register() {
      this.handle.register();
    }
    getNode(nodeId) {
      if (!this.byId) {
        this.byId = new Map(this.nodes.map((n) => [
          n.nodeId,
          n
        ]));
      }
      return this.byId.get(nodeId) ?? null;
    }
    getNodeByAlias(alias) {
      if (!this.byAlias) {
        this.byAlias = new Map(this.nodes.flatMap((n) => n.alias === null ? [] : [
          [
            n.alias,
            n
          ]
        ]));
      }
      return this.byAlias.get(alias) ?? null;
    }
    getNodegroup(nodegroupId) {
      if (!this.nodegroupById) {
        this.nodegroupById = new Map(this.nodegroups.map((ng) => [
          ng.nodegroupId,
          ng
        ]));
      }
      return this.nodegroupById.get(nodegroupId) ?? null;
    }
    getChildEdges(nodeId) {
      if (!this.childEdges) {
        this.childEdges = /* @__PURE__ */ new Map();
        for (const edge of this.edges) {
          const children = this.childEdges.get(edge.domainNodeId) ?? [];
          children.push(edge);
          this.childEdges.set(edge.domainNodeId, children);
        }
      }
      return this.childEdges.get(nodeId) ?? [];
    }
    get meta() {
      return new GraphMeta(constructStatic$1("graph_meta", this.toJSON()));
    }
    get graphId() {
      return this.field("graphid");
    }
    get author() {
      return this.field("author");
    }
    get cards() {
      return this.list("cards", Card);
    }
    get cardsXNodesXWidgets() {
      return this.list("cards_x_nodes_x_widgets", CardsXNodesXWidgets);
    }
    get color() {
      return this.field("color");
    }
    get config() {
      return this.field("config");
    }
    get deploymentDate() {
      return this.field("deploymentdate");
    }
    get deploymentFile() {
      return this.field("deploymentfile");
    }
    get description() {
      return this.wrap("description", (json) => new TranslatableString(json));
    }
    get edges() {
      return this.list("edges", Edge) ?? [];
    }
    get functionsXGraphs() {
      return this.list("functions_x_graphs", FunctionsXGraphs);
    }
    get groupPermissions() {
      return this.field("group_permissions");
    }
    get hasUnpublishedChanges() {
      return this.field("has_unpublished_changes");
    }
    get iconClass() {
      return this.field("iconclass");
    }
    get isActive() {
      return this.field("is_active");
    }
    get isCopyImmutable() {
      return this.field("is_copy_immutable");
    }
    get isEditable() {
      return this.field("is_editable");
    }
    get isResource() {
      return this.field("isresource");
    }
    get jsonLdContext() {
      return this.field("jsonldcontext");
    }
    get name() {
      return this.wrap("name", (json) => new TranslatableString(json));
    }
    get nodegroups() {
      return this.list("nodegroups", Nodegroup) ?? [];
    }
    get nodes() {
      return this.list("nodes", Node) ?? [];
    }
    get ontologyId() {
      return this.field("ontology_id");
    }
    get publication() {
      return this.field("publication");
    }
    get relatableResourceModelIds() {
      return this.field("relatable_resource_model_ids");
    }
    get resource2ResourceConstraints() {
      return this.field("resource_2_resource_constraints");
    }
    get resourceInstanceLifecycle() {
      return this.field("resource_instance_lifecycle");
    }
    get root() {
      return this.wrap("root", (json) => new Node(json));
    }
    get slug() {
      return this.field("slug");
    }
    get sourceIdentifierId() {
      return this.field("source_identifier_id");
    }
    get spatialViews() {
      return this.field("spatial_views");
    }
    get subtitle() {
      return this.wrap("subtitle", (json) => new TranslatableString(json));
    }
    get templateId() {
      return this.field("template_id");
    }
    get userPermissions() {
      return this.field("user_permissions");
    }
    get version() {
      return this.field("version");
    }
  };
  __publicField(_Graph, "byHandle", /* @__PURE__ */ new WeakMap());
  let Graph = _Graph;
  class Tile {
    constructor(handle) {
      this.handle = handle;
    }
    static create(json) {
      return new Tile(createStaticTile(json));
    }
    copy() {
      return Tile.create(structuredClone(this.toJSON()));
    }
    toJSON() {
      return this.handle.toJSON();
    }
    get tileId() {
      return this.handle.tileid ?? null;
    }
    set tileId(value) {
      this.handle.tileid = value;
    }
    get nodegroupId() {
      return this.handle.nodegroup_id;
    }
    set nodegroupId(value) {
      this.handle.nodegroup_id = value;
    }
    get resourceInstanceId() {
      return this.handle.resourceinstance_id;
    }
    set resourceInstanceId(value) {
      this.handle.resourceinstance_id = value;
    }
    get parentTileId() {
      return this.handle.parenttile_id ?? null;
    }
    set parentTileId(value) {
      this.handle.parenttile_id = value;
    }
    get sortOrder() {
      return this.handle.sortorder ?? null;
    }
    set sortOrder(value) {
      this.handle.sortorder = value;
    }
    get provisionalEdits() {
      return this.handle.provisionaledits ?? null;
    }
    set provisionalEdits(value) {
      this.handle.provisionaledits = value;
    }
    get data() {
      return this.handle.data;
    }
    set data(value) {
      this.handle.data = value;
    }
  }
  class Resource {
    constructor(handle) {
      this.handle = handle;
    }
    static create(json) {
      return new Resource(createStaticResource(json));
    }
    copy() {
      return new Resource(this.handle.copy());
    }
    toJSON() {
      return plain(this.handle.toJSON());
    }
    get resourceInstance() {
      return new ResourceMetadata(plain(this.handle.resourceinstance));
    }
    set resourceInstance(value) {
      this.handle.resourceinstance = value instanceof ResourceMetadata ? value.toJSON() : value;
    }
    get metadata() {
      return plain(this.handle.metadata);
    }
    set metadata(value) {
      this.handle.metadata = value;
    }
    get tiles() {
      const tiles = this.handle.tiles;
      return tiles === null || tiles === void 0 ? null : tiles.map((tile) => new Tile(tile));
    }
    set tiles(value) {
      this.handle.tiles = value === null ? null : value.map(tileJson);
    }
    get tilesLoaded() {
      return this.handle.tilesLoaded;
    }
    getTiles() {
      return this.tiles ?? [];
    }
  }
  class ResourceRegistry {
    constructor(handle = createResourceRegistry()) {
      this.handle = handle;
    }
    get length() {
      return this.handle.length;
    }
    get isEmpty() {
      return this.handle.isEmpty;
    }
    contains(resourceId) {
      return this.handle.contains(resourceId);
    }
    hasFull(resourceId) {
      return this.handle.hasFull(resourceId);
    }
    getFull(resourceId) {
      const resource = this.handle.getFull(resourceId);
      return resource ? new Resource(resource) : null;
    }
    getAllFull() {
      return this.handle.getAllFull().map((resource) => new Resource(resource));
    }
    getAllFullForGraph(graphId) {
      return this.handle.getAllFullForGraph(graphId).map((resource) => new Resource(resource));
    }
    getFullIdsForGraph(graphId) {
      return this.handle.getFullIdsForGraph(graphId);
    }
    getSummary(resourceId) {
      const summary = plain(this.handle.getSummary(resourceId));
      return summary ? new ResourceSummary(summary) : null;
    }
    relatedEntry(resourceId) {
      return plain(this.handle.relatedEntry(resourceId)) ?? null;
    }
    getGraphId(resourceId) {
      return this.handle.getGraphId(resourceId) ?? null;
    }
    insert(summary) {
      this.handle.insert(summary instanceof ResourceSummary ? summary.toJSON() : summary);
    }
    mergeFromResources(resources, storeFull, includeCaches) {
      this.handle.mergeFromResources(resources.map((r) => (r instanceof Resource ? r : Resource.create(r)).handle), storeFull, includeCaches);
    }
    loadFromBusinessDataBytes(bytes, storeFull, includeCaches) {
      return this.handle.loadFromBusinessDataBytes(bytes, storeFull, includeCaches);
    }
    getFilteredTileValues(graphId, filterNode, filterValues, extractNode, flattenLocalized, requiredScope) {
      return this.handle.getFilteredTileValues(graphId, filterNode, filterValues, extractNode, flattenLocalized, requiredScope);
    }
    getNodeValuesIndex(graphId, nodeIdentifier) {
      return this.handle.getNodeValuesIndex(graphId, nodeIdentifier);
    }
    getValueToResourcesIndex(graphId, nodeIdentifier, flattenLocalized) {
      return plain(this.handle.getValueToResourcesIndex(graphId, nodeIdentifier, flattenLocalized));
    }
    memoryStats() {
      return this.handle.memoryStats();
    }
    memoryStatsDetailed() {
      return this.handle.memoryStatsDetailed();
    }
    applyAggregateFunctions(targetId) {
      return this.handle.applyAggregateFunctions(targetId);
    }
    applyAggregateAdditions(targetId, addedIds) {
      return this.handle.applyAggregateAdditions(targetId, addedIds);
    }
    markAggregatePending(targetId, count) {
      return this.handle.markAggregatePending(targetId, count);
    }
    mergeFromResourcesJson(resourcesJson, storeFull, includeCaches) {
      this.handle.mergeFromResourcesJson(resourcesJson, storeFull, includeCaches);
    }
    populateCachesFromJson(resourcesJson, graphId, enrichRelationships, strict, recomputeDescriptors) {
      return this.handle.populateCachesFromJson(resourcesJson, graphId, enrichRelationships, strict, recomputeDescriptors);
    }
  }
  function resourcesFromJson(jsonText, source) {
    return parseStaticResources(jsonText).map((handle) => {
      handle.__source = source;
      return new Resource(handle);
    });
  }
  class GraphResult {
    constructor(jsonData) {
      __publicField(this, "models");
      this.models = Object.fromEntries(Object.entries(jsonData.models).map(([k, v]) => {
        const data = {
          graphid: k,
          ...v
        };
        return [
          k,
          GraphMeta.create(data)
        ];
      }));
    }
  }
  class ArchesClient {
    constructor() {
      __publicField(this, "registry", null);
    }
  }
  class ArchesClientRemote extends ArchesClient {
    constructor(archesUrl) {
      super();
      __publicField(this, "archesUrl");
      this.archesUrl = archesUrl;
    }
    async getGraphs() {
      const response = await fetch(`${this.archesUrl}/api/arches/graphs?format=arches-json&hide_empty_nodes=false&compact=false`);
      return new GraphResult(await response.json());
    }
    async getGraph(graph) {
      return this.getGraphByIdOnly(graph.graphId);
    }
    async getGraphByIdOnly(graphId) {
      const response = await fetch(`${this.archesUrl}/graphs/${graphId}?format=arches-json&gen=`);
      const jsonText = await response.text();
      return Graph.fromJson(jsonText);
    }
    async getResource(resourceId) {
      throw Error(`Not implemented yet: getResource(${resourceId}`);
    }
    async getCollection(collectionId) {
      throw Error(`Not implemented yet: getCollection(${collectionId}`);
    }
    async getResources(graphId, limit, _reloadIfSeen) {
      const response = await fetch(`${this.archesUrl}/resources?graph_uuid=${graphId}&format=arches-json&hide_empty_nodes=false&compact=false&limit=${limit}`);
      const resources = await response.json();
      return resources.map((resource) => Resource.create(resource));
    }
    async getResourceSummaries(graphId, limit) {
      const resources = await this.getResources(graphId, limit, false);
      return resources.map((resource) => {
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
    async getResourceTiles(resourceId) {
      const resource = await this.getResource(resourceId);
      return resource.getTiles();
    }
  }
  class ArchesClientRemoteStatic extends ArchesClient {
    constructor(archesUrl, { allGraphFile, graphToGraphFile, graphIdToResourcesFiles, resourceIdToFile, collectionIdToFile, graphIdToGraphFile } = {}) {
      super();
      __publicField(this, "archesUrl");
      __publicField(this, "allGraphFile");
      __publicField(this, "graphToGraphFile");
      __publicField(this, "graphIdToGraphFile");
      __publicField(this, "graphIdToResourcesFiles");
      __publicField(this, "resourceIdToFile");
      __publicField(this, "collectionIdToFile");
      this.archesUrl = archesUrl;
      this.allGraphFile = allGraphFile || (() => "resource_models/_all.json");
      this.graphToGraphFile = graphToGraphFile;
      this.graphIdToGraphFile = graphIdToGraphFile || ((graphId) => `resource_models/${graphId}.json`);
      this.graphIdToResourcesFiles = graphIdToResourcesFiles || ((graphId) => [
        `business_data/_${graphId}.json`
      ]);
      this.resourceIdToFile = resourceIdToFile || ((resourceId) => `business_data/${resourceId}.json`);
      this.collectionIdToFile = collectionIdToFile || ((collectionId) => `collections/${collectionId}.json`);
    }
    async getGraphs() {
      const response = await fetch(`${this.archesUrl}/${this.allGraphFile()}`);
      return new GraphResult(await response.json());
    }
    async getGraph(graph) {
      if (!this.graphToGraphFile) {
        return this.getGraphByIdOnly(graph.graphId);
      }
      const response = await fetch(`${this.archesUrl}/${this.graphToGraphFile(graph)}`);
      const jsonText = await response.text();
      return Graph.fromJson(jsonText);
    }
    async getGraphByIdOnly(graphId) {
      const response = await fetch(`${this.archesUrl}/${this.graphIdToGraphFile(graphId)}`);
      const jsonText = await response.text();
      return Graph.fromJson(jsonText);
    }
    async getResource(resourceId) {
      const source = `${this.archesUrl}/${this.resourceIdToFile(resourceId)}`;
      const response = await fetch(source);
      const jsonText = await response.text();
      const resource = Resource.create(JSON.parse(jsonText));
      resource.handle.__source = source;
      return resource;
    }
    async getCollection(collectionId) {
      const jsonUrl = `${this.archesUrl}/${this.collectionIdToFile(collectionId)}`;
      const response = await fetch(jsonUrl);
      if (response.ok) {
        return await response.json();
      }
      const xmlUrl = jsonUrl.replace(/\.json$/, ".xml");
      const xmlResponse = await fetch(xmlUrl);
      if (!xmlResponse.ok) {
        throw new Error(`Collection ${collectionId} not found (tried JSON and XML)`);
      }
      const xmlText = await xmlResponse.text();
      const { parseSkosXmlToCollection: parseSkosXmlToCollection2, getRdmNamespaceRaw: getRdmNamespaceRaw2 } = await Promise.resolve().then(() => wasmPkg);
      const baseUri = getRdmNamespaceRaw2() || xmlResponse.url;
      return parseSkosXmlToCollection2(xmlText, baseUri);
    }
    async getResources(graphId, limit, _reloadIfSeen) {
      const resources = [];
      const result = this.graphIdToResourcesFiles(graphId);
      const files = typeof result[Symbol.asyncIterator] === "function" || typeof result[Symbol.iterator] === "function" ? result : await result;
      for await (const file of files) {
        const source = `${this.archesUrl}/${file}`;
        const response = await fetch(source);
        const jsonText = await response.text();
        const resourceSet = resourcesFromJson(jsonText, source);
        resources.push(...limit ? resourceSet.slice(0, limit) : resourceSet);
        if (limit && resources.length > limit) {
          break;
        }
      }
      return resources;
    }
    async getResourceSummaries(graphId, limit) {
      const summaries = [];
      const result = this.graphIdToResourcesFiles(graphId);
      const files = typeof result[Symbol.asyncIterator] === "function" || typeof result[Symbol.iterator] === "function" ? result : await result;
      for await (const file of files) {
        const source = `${this.archesUrl}/${file}`;
        const response = await fetch(source);
        const jsonText = await response.text();
        const summarySet = ResourceSummary.fromBusinessData(jsonText);
        summaries.push(...summarySet);
        if (limit && summaries.length >= limit) {
          return summaries.slice(0, limit);
        }
      }
      return limit ? summaries.slice(0, limit) : summaries;
    }
    async getResourceTiles(resourceId) {
      const resource = await this.getResource(resourceId);
      return resource.getTiles();
    }
  }
  class ArchesClientLocal extends ArchesClient {
    constructor({ allGraphFile, graphToGraphFile, graphIdToResourcesFiles, resourceIdToFile, collectionIdToFile, graphIdToGraphFile } = {}) {
      super();
      __publicField(this, "allGraphFile");
      __publicField(this, "graphToGraphFile");
      __publicField(this, "graphIdToGraphFile");
      __publicField(this, "graphIdToResourcesFiles");
      __publicField(this, "resourceIdToFile");
      __publicField(this, "collectionIdToFile");
      __publicField(this, "__loadedFileCache");
      this.allGraphFile = allGraphFile || (() => "resource_models/_all.json");
      this.graphToGraphFile = graphToGraphFile;
      this.graphIdToGraphFile = graphIdToGraphFile || ((graphId) => `resource_models/${graphId}.json`);
      this.graphIdToResourcesFiles = graphIdToResourcesFiles || ((graphId) => [
        `business_data/_${graphId}.json`
      ]);
      this.resourceIdToFile = resourceIdToFile || ((resourceId) => `business_data/${resourceId}.json`);
      this.collectionIdToFile = collectionIdToFile || ((collectionId) => `collections/${collectionId}.json`);
      this.__loadedFileCache = {};
    }
    async ensureFs() {
      var _a2;
      if (typeof process === "undefined" || !((_a2 = process.versions) == null ? void 0 : _a2.node)) {
        throw new Error("ArchesClientLocal requires Node.js filesystem access. Use ArchesClientRemoteStatic for browser environments.");
      }
      return import("fs").then(async (m) => {
        await m.__tla;
        return m;
      });
    }
    async getGraphs() {
      const fs = await this.ensureFs();
      const response = await fs.promises.readFile(this.allGraphFile(), "utf8");
      return new GraphResult(await JSON.parse(response));
    }
    async getGraph(graph) {
      const fs = await this.ensureFs();
      const graphFile = this.graphToGraphFile ? this.graphToGraphFile(graph) : this.graphIdToGraphFile(graph.graphId);
      if (!graphFile) {
        return null;
      }
      const jsonText = await fs.promises.readFile(graphFile, "utf8");
      return Graph.fromJson(jsonText);
    }
    async getGraphByIdOnly(graphId) {
      const fs = await this.ensureFs();
      const graphFile = this.graphIdToGraphFile(graphId);
      if (!graphFile) {
        return null;
      }
      const jsonText = await fs.promises.readFile(graphFile, "utf8");
      return Graph.fromJson(jsonText);
    }
    async getResource(resourceId) {
      const fs = await this.ensureFs();
      const source = this.resourceIdToFile(resourceId);
      let response;
      try {
        response = await fs.promises.readFile(source, "utf8");
      } catch (e) {
        if ((e == null ? void 0 : e.code) !== "ENOENT") {
          throw e;
        }
        throw new Error(`Resource ${resourceId} is not in the registry, and ${source} (from resourceIdToFile) does not exist. Load the business data holding it into the registry (staticStore.registry.loadFromBusinessDataBytes), or point resourceIdToFile at its file.`);
      }
      const resource = resourcesFromJson(response, source).find((resource2) => resource2.resourceInstance.resourceInstanceId === resourceId);
      if (!resource) {
        throw new Error(`Resource ${resourceId} is not in ${source} (from resourceIdToFile). Point resourceIdToFile at the file holding it, or load that file into the registry first.`);
      }
      return resource;
    }
    async getCollection(collectionId) {
      const fs = await this.ensureFs();
      const jsonPath = this.collectionIdToFile(collectionId);
      try {
        const response = await fs.promises.readFile(jsonPath, "utf8");
        return JSON.parse(response);
      } catch {
        if (getBackend() === "napi") {
          const napi = getNapiModule();
          if (napi && typeof napi.parseSkosXmlToCollection === "function") {
            const xmlPath2 = jsonPath.replace(/\.json$/, ".xml");
            const xmlContent2 = await fs.promises.readFile(xmlPath2, "utf8");
            const baseUri2 = napi.getRdmNamespaceRaw() || "http://localhost/";
            return napi.parseSkosXmlToCollection(xmlContent2, baseUri2);
          }
          throw new Error(`Collection ${collectionId} not found as JSON and SKOS XML parsing unavailable in NAPI mode`);
        }
        const xmlPath = jsonPath.replace(/\.json$/, ".xml");
        const xmlContent = await fs.promises.readFile(xmlPath, "utf8");
        const { parseSkosXmlToCollection: parseSkosXmlToCollection2, getRdmNamespaceRaw: getRdmNamespaceRaw2 } = await Promise.resolve().then(() => wasmPkg);
        const baseUri = getRdmNamespaceRaw2() || "http://localhost/";
        return parseSkosXmlToCollection2(xmlContent, baseUri);
      }
    }
    async getResources(graphId, limit, reloadIfSeen) {
      if (!this.registry) {
        throw new Error("ArchesClientLocal requires a ResourceRegistry \u2014 set via staticStore");
      }
      const fs = await this.ensureFs();
      const resources = [];
      const result = this.graphIdToResourcesFiles(graphId);
      const files = typeof result[Symbol.asyncIterator] === "function" || typeof result[Symbol.iterator] === "function" ? result : await result;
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
    async getResourceSummaries(graphId, limit) {
      if (!this.registry) {
        throw new Error("ArchesClientLocal requires a ResourceRegistry \u2014 set via staticStore");
      }
      const fs = await this.ensureFs();
      const registry = this.registry;
      const summaries = [];
      const result = this.graphIdToResourcesFiles(graphId);
      const files = typeof result[Symbol.asyncIterator] === "function" || typeof result[Symbol.iterator] === "function" ? result : await result;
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
    async getResourceTiles(resourceId) {
      const resource = await this.getResource(resourceId);
      return resource.getTiles();
    }
  }
  const archesClient = new ArchesClientRemote("http://localhost:8000");
  client = Object.freeze(Object.defineProperty({
    __proto__: null,
    ArchesClient,
    ArchesClientLocal,
    ArchesClientRemote,
    ArchesClientRemoteStatic,
    GraphResult,
    archesClient
  }, Symbol.toStringTag, {
    value: "Module"
  }));
  interfaces = Object.freeze(Object.defineProperty({
    __proto__: null
  }, Symbol.toStringTag, {
    value: "Module"
  }));
  class StaticValue {
    constructor(jsonData, concept = null) {
      __publicField(this, "id");
      __publicField(this, "value");
      __publicField(this, "__concept");
      __publicField(this, "__conceptId");
      this.id = jsonData.id;
      this.value = jsonData.value;
      if (concept instanceof StaticConcept) {
        this.__concept = concept;
        this.__conceptId = concept ? concept.id : null;
      } else {
        this.__concept = null;
        this.__conceptId = concept;
      }
    }
    toJSON() {
      return {
        id: this.id,
        value: this.value
      };
    }
    toString() {
      return this.value;
    }
    static create(referent, valueType, value, language) {
      const lang = language || getCurrentLanguage$2();
      const referentId = referent instanceof StaticConcept ? referent.id : referent;
      const concept = referent instanceof StaticConcept ? referent : null;
      const id = generateUuidv5([
        "value"
      ], `${referentId}/${valueType}/${value}/${lang}`);
      return new StaticValue({
        id,
        value
      }, concept);
    }
  }
  class StaticConcept {
    constructor(jsonData) {
      __publicField(this, "id");
      __publicField(this, "prefLabels");
      __publicField(this, "altLabels");
      __publicField(this, "hiddenLabels");
      __publicField(this, "scopeNotes");
      __publicField(this, "source");
      __publicField(this, "sortOrder");
      __publicField(this, "children");
      this.id = jsonData.id;
      this.prefLabels = jsonData.prefLabels;
      for (const [lang, value] of Object.entries(this.prefLabels)) {
        if (!(value instanceof StaticValue)) {
          this.prefLabels[lang] = new StaticValue(value, this);
        } else {
          value.__concept = this;
          value.__conceptId = this.id;
        }
      }
      for (const key of [
        "altLabels",
        "hiddenLabels",
        "scopeNotes"
      ]) {
        if (jsonData[key] !== void 0) {
          this[key] = jsonData[key];
        }
      }
      this.source = jsonData.source;
      this.sortOrder = jsonData.sortOrder;
      this.children = jsonData.children;
      if (this.children) {
        this.children = this.children.map((child) => {
          return child instanceof StaticConcept ? child : new StaticConcept(child);
        });
      }
    }
    getPrefLabel() {
      return this.prefLabels[getCurrentLanguage$2()] || Object.values(this.prefLabels)[0];
    }
    toString() {
      if (!this.getPrefLabel) {
        return this.constructor(this).getPrefLabel().value;
      }
      return this.getPrefLabel().value;
    }
    static fromValue(conceptScheme, value, children, config = {}) {
      let lang = (config == null ? void 0 : config.baseLanguage) || getCurrentLanguage$2();
      let tmpValue;
      let prefLabels = null;
      if (typeof value === "string") {
        tmpValue = value;
      } else if (value instanceof StaticValue) {
        tmpValue = value.value;
        prefLabels = {
          [lang]: value
        };
      } else if (lang in value) {
        tmpValue = value[lang].value;
        prefLabels = value;
      } else {
        const firstValue = Object.entries(value).sort()[0];
        if (firstValue === void 0) {
          throw Error("Cannot create a concept from values without a non-empty value");
        }
        lang = firstValue[0];
        tmpValue = firstValue[1].value;
        prefLabels = value;
      }
      const conceptId = generateUuidv5([
        "concept"
      ], `${(conceptScheme == null ? void 0 : conceptScheme.id) || "(none)"}/${tmpValue}`);
      if (prefLabels === null) {
        const valueId = generateUuidv5([
          "value"
        ], `${conceptId}/prefLabel/${tmpValue}/${lang}`);
        prefLabels = {
          [lang]: new StaticValue({
            id: valueId,
            value: tmpValue
          })
        };
      }
      const childConcepts = (children || []).map((child) => {
        if (!(child instanceof StaticConcept)) {
          return StaticConcept.fromValue(conceptScheme, child, [], {
            baseLanguage: config.baseLanguage
          });
        }
        return child;
      });
      return new StaticConcept({
        id: conceptId,
        prefLabels,
        source: config.source || null,
        sortOrder: config.sortOrder || null,
        children: childConcepts
      });
    }
  }
  class StaticCollection {
    constructor(jsonData) {
      __publicField(this, "id");
      __publicField(this, "uri");
      __publicField(this, "prefLabels");
      __publicField(this, "altLabels");
      __publicField(this, "scopeNotes");
      __publicField(this, "nodeType");
      __publicField(this, "concepts");
      __publicField(this, "__allConcepts");
      __publicField(this, "__values");
      __publicField(this, "_syncedToRustCache", false);
      this.id = jsonData.id;
      this.uri = jsonData.uri;
      this.prefLabels = jsonData.prefLabels;
      this.altLabels = jsonData.altLabels;
      this.scopeNotes = jsonData.scopeNotes;
      this.nodeType = jsonData.nodeType || "ConceptScheme";
      this.concepts = jsonData.concepts;
      this.__allConcepts = {};
      this.__values = {};
      const addValues = (concept) => {
        this.__allConcepts[concept.id] = concept;
        for (const [, value] of Object.entries(concept.prefLabels)) {
          this.__values[value.id] = value;
        }
        if (concept.children) {
          for (let child of concept.children) {
            if (!(child instanceof StaticConcept)) {
              child = new StaticConcept(child);
            }
            addValues(child);
          }
        }
      };
      for (const [id, concept] of Object.entries(this.concepts)) {
        if (!(concept instanceof StaticConcept)) {
          this.concepts[id] = new StaticConcept(concept);
        }
        addValues(this.concepts[id]);
      }
    }
    static fromConceptScheme(props) {
      const collectionName = props.name ?? props.conceptScheme.toString();
      return StaticCollection.create({
        collectionid: props.collectionid,
        name: collectionName,
        concepts: props.conceptScheme.children || [],
        nodeType: props.nodeType
      });
    }
    static create(props) {
      let concepts = props.concepts;
      if (Array.isArray(concepts)) {
        concepts = concepts.reduce((acc, c) => {
          acc[c.id] = c;
          return acc;
        }, {});
      }
      const name = typeof props.name === "string" ? StaticValue.create("", "prefLabel", props.name) : props.name;
      let collectionid = props.collectionid;
      if (!collectionid) {
        if (typeof name === "string") {
          collectionid = generateUuidv5([
            "collection"
          ], name);
        } else if (name instanceof StaticValue) {
          collectionid = generateUuidv5([
            "collection"
          ], name.value);
        } else {
          throw Error("Must have a unique name to create a collection ID");
        }
      }
      const prefLabels = name instanceof StaticValue ? {
        [getCurrentLanguage$2()]: name
      } : name;
      return new StaticCollection({
        id: collectionid,
        uri: props.uri,
        prefLabels,
        nodeType: props.nodeType || "ConceptScheme",
        concepts,
        __allConcepts: {},
        __values: {}
      });
    }
    getConceptValue(valueId) {
      return this.__values[valueId];
    }
    getConceptByValue(label) {
      var _a2;
      return (_a2 = Object.values(this.__values).find((value) => value.value == label)) == null ? void 0 : _a2.__concept;
    }
    getParentId(conceptId) {
      const cache = getRdmCache();
      this._ensureInRustCache();
      return cache.getParentId(this.id, conceptId) ?? null;
    }
    _ensureInRustCache() {
      if (this._syncedToRustCache) return;
      const cache = getRdmCache();
      if (cache.hasCollection(this.id)) {
        this._syncedToRustCache = true;
        return;
      }
      const concepts = this._toRustCacheFormat();
      cache.addCollectionFromJson(this.id, JSON.stringify(concepts));
      this._syncedToRustCache = true;
    }
    _toRustCacheFormat() {
      const result = [];
      const addConcept = (concept, parentId) => {
        var _a2;
        const prefLabels = {};
        for (const [lang, value] of Object.entries(concept.prefLabels)) {
          prefLabels[lang] = {
            id: value.id,
            value: value.value
          };
        }
        const broader = parentId ? [
          parentId
        ] : [];
        const narrower = ((_a2 = concept.children) == null ? void 0 : _a2.map((c) => c.id)) || [];
        result.push({
          id: concept.id,
          prefLabels,
          broader,
          narrower
        });
        if (concept.children) {
          for (const child of concept.children) {
            addConcept(child, concept.id);
          }
        }
      };
      for (const concept of Object.values(this.concepts)) {
        addConcept(concept, null);
      }
      return result;
    }
    toString() {
      return (this.prefLabels[getCurrentLanguage$2()] || Object.values(this.prefLabels)[0] || "").toString();
    }
  }
  class StaticDomainValue {
    constructor(jsonData) {
      __publicField(this, "id");
      __publicField(this, "selected");
      __publicField(this, "text");
      this.id = jsonData.id;
      this.selected = jsonData.selected;
      this.text = jsonData.text;
    }
    toString() {
      const lang = getCurrentLanguage$2();
      let localized = this.text[lang];
      if (typeof localized !== "string") {
        localized = Object.values(this.text)[0];
      }
      if (!localized) {
        throw Error(`Could not render domain value ${this.id} in language ${lang}`);
      }
      return localized;
    }
    lang(lang) {
      return this.text[lang];
    }
    async forJson() {
      return {
        id: this.id,
        selected: this.selected,
        text: this.text
      };
    }
  }
  staticTypes = Object.freeze(Object.defineProperty({
    __proto__: null,
    Card,
    CardsXNodesXWidgets,
    Constraint,
    DescriptorString,
    Edge,
    FunctionsXGraphs,
    Graph,
    GraphMeta,
    Node,
    Nodegroup,
    Publication,
    Resource,
    ResourceDescriptors,
    ResourceMetadata,
    ResourceReference,
    ResourceRegistry,
    ResourceSummary,
    StaticCollection,
    StaticConcept,
    StaticDomainValue,
    StaticValue,
    Tile,
    TranslatableString
  }, Symbol.toStringTag, {
    value: "Module"
  }));
  class ReferenceDataManager {
    constructor(archesClient2) {
      __publicField(this, "archesClient");
      __publicField(this, "collections");
      this.archesClient = archesClient2;
      this.collections = /* @__PURE__ */ new Map();
    }
    retrieveCollection(id) {
      let collection = this.collections.get(id);
      if (collection !== void 0) {
        return collection;
      }
      collection = this.archesClient.getCollection(id).then((jsonData) => new StaticCollection(jsonData));
      this.collections.set(id, collection);
      return collection;
    }
    async loadCollectionsForTree(tree, graphId) {
      const treeJson = typeof tree === "string" ? tree : JSON.stringify(tree);
      const ids = collectionsForTree$1(treeJson, graphId);
      const missing = ids.filter((id) => !globalRdmHasCollection$1(id));
      const collections = await Promise.all(missing.map((id) => this.retrieveCollection(id)));
      if (collections.length > 0) {
        addToGlobalRdmCacheFromSkosJson$1(JSON.stringify(collections, (key, value) => key.startsWith("__") ? void 0 : value));
      }
      return ids;
    }
    addCollection(collection) {
      this.collections.set(collection.id, Promise.resolve(collection));
    }
    hasCollection(id) {
      return this.collections.has(id);
    }
    clear() {
      this.collections.clear();
      try {
        getRdmCache().clear();
      } catch {
      }
    }
  }
  RDM = new ReferenceDataManager(archesClient);
  function registryWrapper(registry, where) {
    if (!(registry instanceof ResourceRegistry)) {
      throw TypeError(`${where} takes a ResourceRegistry (new ResourceRegistry()), not a registry handle`);
    }
    return registry;
  }
  StaticStore = class {
    constructor(registry) {
      __publicField(this, "_registry", null);
      __publicField(this, "_archesClient", null);
      if (registry) {
        this._registry = registryWrapper(registry, "new StaticStore");
      }
    }
    get archesClient() {
      return this._archesClient;
    }
    set archesClient(client2) {
      this._archesClient = client2;
      if (client2) {
        client2.registry = this.registry;
      }
    }
    get registry() {
      if (!this._registry) {
        this._registry = new ResourceRegistry();
      }
      return this._registry;
    }
    set registry(registry) {
      this._registry = registryWrapper(registry, "staticStore.registry =");
      if (this._archesClient) {
        this._archesClient.registry = registry;
      }
    }
    async getMeta(id, onlyIfCached = true) {
      const summary = this.registry.getSummary(id);
      if (summary) {
        return summary.toMetadata();
      }
      if (!onlyIfCached && this.archesClient) {
        return (await this.loadOne(id)).resourceInstance;
      }
      return null;
    }
    async *loadAll(graphId, limit = void 0, useCache = true) {
      let count = 0;
      const yielded = /* @__PURE__ */ new Set();
      if (useCache) {
        const resources = this.registry.getAllFullForGraph(graphId);
        for (const resource of resources) {
          if (limit && count >= limit) return;
          yielded.add(resource.resourceInstance.resourceInstanceId);
          yield resource;
          count++;
        }
      }
      if (this.archesClient && (!limit || count < limit)) {
        const remaining = limit ? limit - count : void 0;
        const resources = await this.archesClient.getResources(graphId, remaining || 0, !useCache);
        for (const resource of resources) {
          if (limit && count >= limit) return;
          const { resourceInstanceId: id, graphId: resourceGraphId } = resource.resourceInstance;
          if (id && yielded.has(id)) continue;
          if (resourceGraphId !== graphId) continue;
          if (!this.registry.hasFull(id)) {
            this.registry.mergeFromResources([
              resource
            ], true, true);
          }
          const fresh = this.registry.getFull(id);
          if (fresh) {
            yield fresh;
            count++;
          }
        }
      }
    }
    async loadOne(id) {
      const cached = this.registry.getFull(id);
      if (cached) {
        return cached;
      }
      if (this.archesClient) {
        return this.fetchIntoRegistry(this.archesClient, id);
      }
      throw new Error(`Resource ${id} not in registry and no archesClient available.`);
    }
    async fetchIntoRegistry(client2, id) {
      const resource = await client2.getResource(id);
      const resourceId = resource.resourceInstance.resourceInstanceId;
      this.registry.mergeFromResources([
        resource
      ], true, true);
      const fresh = this.registry.getFull(resourceId);
      if (!fresh) {
        throw new Error(`Resource ${id} (${resourceId}) was merged but not found in registry`);
      }
      return fresh;
    }
    async *loadAllSummaries(graphId, limit = void 0) {
      let count = 0;
      const yielded = /* @__PURE__ */ new Set();
      const registry = this.registry;
      for (const resourceId of registry.getFullIdsForGraph(graphId)) {
        if (limit && count >= limit) return;
        yielded.add(resourceId);
        yield registry.getSummary(resourceId);
        count++;
      }
      if (this.archesClient && (!limit || count < limit)) {
        const remaining = limit ? limit - count : 0;
        const summaries = await this.archesClient.getResourceSummaries(graphId, remaining);
        for (const summary of summaries) {
          if (limit && count >= limit) return;
          if (summary.graphId !== graphId) continue;
          if (yielded.has(summary.resourceInstanceId)) continue;
          if (!registry.contains(summary.resourceInstanceId)) {
            registry.insert(summary);
          }
          yield summary;
          count++;
        }
      }
    }
    async loadTiles(id, nodegroupId) {
      const cached = this.registry.getFull(id);
      if (cached && cached.tilesLoaded) {
        const tiles = cached.getTiles();
        return nodegroupId ? tiles.filter((tile) => tile.nodegroupId === nodegroupId) : tiles;
      }
      if (this.archesClient) {
        const tiles = await this.archesClient.getResourceTiles(id);
        return nodegroupId ? tiles.filter((tile) => tile.nodegroupId === nodegroupId) : tiles;
      }
      throw new Error(`Resource ${id} tiles not in registry and no archesClient available.`);
    }
    async ensureFullResource(id) {
      const cached = this.registry.getFull(id);
      if (cached && cached.tilesLoaded) {
        return cached;
      }
      if (this.archesClient) {
        return this.fetchIntoRegistry(this.archesClient, id);
      }
      if (cached) {
        throw new Error(`Resource ${id} in registry but tiles not loaded.`);
      }
      throw new Error(`Resource ${id} not in registry and no archesClient available.`);
    }
    contains(id) {
      return this.registry.contains(id);
    }
    hasFull(id) {
      return this.registry.hasFull(id);
    }
  };
  staticStore = new StaticStore();
  const DEFAULT_LANGUAGE = "en";
  class ViewContext {
    constructor() {
      __publicField(this, "graphManager");
    }
  }
  const viewContext = new ViewContext();
  CUSTOM_DATATYPES = /* @__PURE__ */ new Map();
  class StringTranslatedLanguage {
    constructor() {
      __publicField(this, "value", "");
    }
  }
  class Url {
    constructor(url, url_label) {
      __publicField(this, "url");
      __publicField(this, "url_label");
      this.url = url;
      this.url_label = url_label;
    }
  }
  class ConceptListCacheEntry {
    constructor({ meta, _ }) {
      __publicField(this, "datatype", "concept-list");
      __publicField(this, "_");
      __publicField(this, "meta");
      this._ = _.map((instance) => {
        if (instance instanceof ConceptValueCacheEntry) {
          return instance;
        } else if (instance) {
          return new ConceptValueCacheEntry(instance);
        }
        return null;
      }).filter((cvce) => cvce !== null);
      this.meta = meta || {};
    }
  }
  class ConceptValueCacheEntry {
    constructor({ meta, id, value, conceptId }) {
      __publicField(this, "datatype", "concept");
      __publicField(this, "id");
      __publicField(this, "value");
      __publicField(this, "conceptId");
      __publicField(this, "meta");
      this.id = id;
      this.value = value;
      this.conceptId = conceptId;
      this.meta = meta || {};
    }
  }
  class ResourceInstanceListCacheEntry {
    constructor(input) {
      __publicField(this, "datatype", "resource-instance-list");
      __publicField(this, "_");
      __publicField(this, "meta");
      let entries;
      if ("_" in input && Array.isArray(input._)) {
        entries = input._;
        this.meta = input.meta || {};
      } else if ("id" in input) {
        entries = [
          input
        ];
        this.meta = input.meta || {};
      } else {
        entries = [];
        this.meta = {};
      }
      this._ = entries.map((instance) => {
        if (instance instanceof ResourceInstanceCacheEntry) {
          return instance;
        }
        return new ResourceInstanceCacheEntry(instance);
      });
    }
  }
  class ResourceInstanceCacheEntry {
    constructor({ meta, id, type, graphId, title, descriptors }) {
      __publicField(this, "datatype", "resource-instance");
      __publicField(this, "id");
      __publicField(this, "type");
      __publicField(this, "graphId");
      __publicField(this, "title");
      __publicField(this, "descriptors");
      __publicField(this, "meta");
      this.id = id;
      this.type = type;
      this.graphId = graphId;
      this.meta = meta || {};
      this.title = this.meta.title || title;
      this.descriptors = descriptors || null;
    }
  }
  const nativeTimings = /* @__PURE__ */ new Map();
  function recordNativeTiming(label, ms) {
    let stats = nativeTimings.get(label);
    if (!stats) {
      stats = {
        count: 0,
        totalMs: 0,
        minMs: Infinity,
        maxMs: -Infinity
      };
      nativeTimings.set(label, stats);
    }
    stats.count++;
    stats.totalMs += ms;
    stats.minMs = Math.min(stats.minMs, ms);
    stats.maxMs = Math.max(stats.maxMs, ms);
  }
  function getNativeTimings() {
    return nativeTimings;
  }
  const getWasmTimings = getNativeTimings;
  function json_text(value) {
    return JSON.stringify(value, (_key, item) => item instanceof Map ? Object.fromEntries(item) : item);
  }
  let wasm;
  let cachedUint8ArrayMemory0 = null;
  function getUint8ArrayMemory0() {
    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
      cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
    }
    return cachedUint8ArrayMemory0;
  }
  let cachedTextDecoder = new TextDecoder("utf-8", {
    ignoreBOM: true,
    fatal: true
  });
  cachedTextDecoder.decode();
  const MAX_SAFARI_DECODE_BYTES = 2146435072;
  let numBytesDecoded = 0;
  function decodeText(ptr, len) {
    numBytesDecoded += len;
    if (numBytesDecoded >= MAX_SAFARI_DECODE_BYTES) {
      cachedTextDecoder = new TextDecoder("utf-8", {
        ignoreBOM: true,
        fatal: true
      });
      cachedTextDecoder.decode();
      numBytesDecoded = len;
    }
    return cachedTextDecoder.decode(getUint8ArrayMemory0().subarray(ptr, ptr + len));
  }
  function getStringFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return decodeText(ptr, len);
  }
  let WASM_VECTOR_LEN = 0;
  const cachedTextEncoder = new TextEncoder();
  if (!("encodeInto" in cachedTextEncoder)) {
    cachedTextEncoder.encodeInto = function(arg, view) {
      const buf = cachedTextEncoder.encode(arg);
      view.set(buf);
      return {
        read: arg.length,
        written: buf.length
      };
    };
  }
  function passStringToWasm0(arg, malloc, realloc) {
    if (realloc === void 0) {
      const buf = cachedTextEncoder.encode(arg);
      const ptr2 = malloc(buf.length, 1) >>> 0;
      getUint8ArrayMemory0().subarray(ptr2, ptr2 + buf.length).set(buf);
      WASM_VECTOR_LEN = buf.length;
      return ptr2;
    }
    let len = arg.length;
    let ptr = malloc(len, 1) >>> 0;
    const mem = getUint8ArrayMemory0();
    let offset = 0;
    for (; offset < len; offset++) {
      const code = arg.charCodeAt(offset);
      if (code > 127) break;
      mem[ptr + offset] = code;
    }
    if (offset !== len) {
      if (offset !== 0) {
        arg = arg.slice(offset);
      }
      ptr = realloc(ptr, len, len = offset + arg.length * 3, 1) >>> 0;
      const view = getUint8ArrayMemory0().subarray(ptr + offset, ptr + len);
      const ret = cachedTextEncoder.encodeInto(arg, view);
      offset += ret.written;
      ptr = realloc(ptr, len, offset, 1) >>> 0;
    }
    WASM_VECTOR_LEN = offset;
    return ptr;
  }
  let cachedDataViewMemory0 = null;
  function getDataViewMemory0() {
    if (cachedDataViewMemory0 === null || cachedDataViewMemory0.buffer.detached === true || cachedDataViewMemory0.buffer.detached === void 0 && cachedDataViewMemory0.buffer !== wasm.memory.buffer) {
      cachedDataViewMemory0 = new DataView(wasm.memory.buffer);
    }
    return cachedDataViewMemory0;
  }
  function addToExternrefTable0(obj) {
    const idx = wasm.__externref_table_alloc();
    wasm.__wbindgen_export_4.set(idx, obj);
    return idx;
  }
  function handleError(f2, args) {
    try {
      return f2.apply(this, args);
    } catch (e) {
      const idx = addToExternrefTable0(e);
      wasm.__wbindgen_exn_store(idx);
    }
  }
  function getArrayU8FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint8ArrayMemory0().subarray(ptr / 1, ptr / 1 + len);
  }
  function isLikeNone(x) {
    return x === void 0 || x === null;
  }
  function debugString(val) {
    const type = typeof val;
    if (type == "number" || type == "boolean" || val == null) {
      return `${val}`;
    }
    if (type == "string") {
      return `"${val}"`;
    }
    if (type == "symbol") {
      const description = val.description;
      if (description == null) {
        return "Symbol";
      } else {
        return `Symbol(${description})`;
      }
    }
    if (type == "function") {
      const name = val.name;
      if (typeof name == "string" && name.length > 0) {
        return `Function(${name})`;
      } else {
        return "Function";
      }
    }
    if (Array.isArray(val)) {
      const length = val.length;
      let debug = "[";
      if (length > 0) {
        debug += debugString(val[0]);
      }
      for (let i = 1; i < length; i++) {
        debug += ", " + debugString(val[i]);
      }
      debug += "]";
      return debug;
    }
    const builtInMatches = /\[object ([^\]]+)\]/.exec(toString.call(val));
    let className;
    if (builtInMatches && builtInMatches.length > 1) {
      className = builtInMatches[1];
    } else {
      return toString.call(val);
    }
    if (className == "Object") {
      try {
        return "Object(" + JSON.stringify(val) + ")";
      } catch (_) {
        return "Object";
      }
    }
    if (val instanceof Error) {
      return `${val.name}: ${val.message}
${val.stack}`;
    }
    return className;
  }
  const CLOSURE_DTORS = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((state) => {
    wasm.__wbindgen_export_6.get(state.dtor)(state.a, state.b);
  });
  function makeMutClosure(arg0, arg1, dtor, f2) {
    const state = {
      a: arg0,
      b: arg1,
      cnt: 1,
      dtor
    };
    const real = (...args) => {
      state.cnt++;
      const a = state.a;
      state.a = 0;
      try {
        return f2(a, state.b, ...args);
      } finally {
        if (--state.cnt === 0) {
          wasm.__wbindgen_export_6.get(state.dtor)(a, state.b);
          CLOSURE_DTORS.unregister(state);
        } else {
          state.a = a;
        }
      }
    };
    real.original = state;
    CLOSURE_DTORS.register(real, state, state);
    return real;
  }
  function makeClosure(arg0, arg1, dtor, f2) {
    const state = {
      a: arg0,
      b: arg1,
      cnt: 1,
      dtor
    };
    const real = (...args) => {
      state.cnt++;
      try {
        return f2(state.a, state.b, ...args);
      } finally {
        if (--state.cnt === 0) {
          wasm.__wbindgen_export_6.get(state.dtor)(state.a, state.b);
          state.a = 0;
          CLOSURE_DTORS.unregister(state);
        }
      }
    };
    real.original = state;
    CLOSURE_DTORS.register(real, state, state);
    return real;
  }
  function _assertClass(instance, klass) {
    if (!(instance instanceof klass)) {
      throw new Error(`expected instance of ${klass.name}`);
    }
  }
  function takeFromExternrefTable0(idx) {
    const value = wasm.__wbindgen_export_4.get(idx);
    wasm.__externref_table_dealloc(idx);
    return value;
  }
  function getArrayJsValueFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    const mem = getDataViewMemory0();
    const result = [];
    for (let i = ptr; i < ptr + 4 * len; i += 4) {
      result.push(wasm.__wbindgen_export_4.get(mem.getUint32(i, true)));
    }
    wasm.__externref_drop_slice(ptr, len);
    return result;
  }
  function staticResourceFromSummary(summary) {
    const ret = wasm.staticResourceFromSummary(summary);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return ResourceHandle.__wrap(ret[0]);
  }
  function summariesFromBusinessDataJson(json) {
    const ptr0 = passStringToWasm0(json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.summariesFromBusinessDataJson(ptr0, len0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function constructStatic(kind, value) {
    const ptr0 = passStringToWasm0(kind, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.constructStatic(ptr0, len0, value);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function summaryToMetadata(summary) {
    const ret = wasm.summaryToMetadata(summary);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function passArrayJsValueToWasm0(array, malloc) {
    const ptr = malloc(array.length * 4, 4) >>> 0;
    for (let i = 0; i < array.length; i++) {
      const add = addToExternrefTable0(array[i]);
      getDataViewMemory0().setUint32(ptr + 4 * i, add, true);
    }
    WASM_VECTOR_LEN = array.length;
    return ptr;
  }
  function passArray8ToWasm0(arg, malloc) {
    const ptr = malloc(arg.length * 1, 1) >>> 0;
    getUint8ArrayMemory0().set(arg, ptr / 1);
    WASM_VECTOR_LEN = arg.length;
    return ptr;
  }
  function getGraphJson(graph_id) {
    let deferred3_0;
    let deferred3_1;
    try {
      const ptr0 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.getGraphJson(ptr0, len0);
      var ptr2 = ret[0];
      var len2 = ret[1];
      if (ret[3]) {
        ptr2 = 0;
        len2 = 0;
        throw takeFromExternrefTable0(ret[2]);
      }
      deferred3_0 = ptr2;
      deferred3_1 = len2;
      return getStringFromWasm0(ptr2, len2);
    } finally {
      wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
    }
  }
  function exportAllGraphs() {
    const ret = wasm.exportAllGraphs();
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function getGraphSchema(graph_id) {
    const ptr0 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.getGraphSchema(ptr0, len0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function buildPrebuildExport(base_uri, graph_ids) {
    const ptr0 = passStringToWasm0(base_uri, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    var ptr1 = isLikeNone(graph_ids) ? 0 : passArrayJsValueToWasm0(graph_ids, wasm.__wbindgen_malloc);
    var len1 = WASM_VECTOR_LEN;
    const ret = wasm.buildPrebuildExport(ptr0, len0, ptr1, len1);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function registerGraph(graph_json) {
    let deferred3_0;
    let deferred3_1;
    try {
      const ptr0 = passStringToWasm0(graph_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.registerGraph(ptr0, len0);
      var ptr2 = ret[0];
      var len2 = ret[1];
      if (ret[3]) {
        ptr2 = 0;
        len2 = 0;
        throw takeFromExternrefTable0(ret[2]);
      }
      deferred3_0 = ptr2;
      deferred3_1 = len2;
      return getStringFromWasm0(ptr2, len2);
    } finally {
      wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
    }
  }
  function overrideDescriptorTemplate(graph_id, descriptor_type, string_template) {
    const ptr0 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(descriptor_type, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ptr2 = passStringToWasm0(string_template, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len2 = WASM_VECTOR_LEN;
    const ret = wasm.overrideDescriptorTemplate(ptr0, len0, ptr1, len1, ptr2, len2);
    if (ret[1]) {
      throw takeFromExternrefTable0(ret[0]);
    }
  }
  function exportGraphs(graph_ids) {
    const ptr0 = passArrayJsValueToWasm0(graph_ids, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.exportGraphs(ptr0, len0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function getRegisteredGraphIds() {
    const ret = wasm.getRegisteredGraphIds();
    var v1 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v1;
  }
  function batchMergeResources(batches_json, recompute_descriptors, strict) {
    const ptr0 = passStringToWasm0(batches_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.batchMergeResources(ptr0, len0, isLikeNone(recompute_descriptors) ? 16777215 : recompute_descriptors ? 1 : 0, isLikeNone(strict) ? 16777215 : strict ? 1 : 0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function batchTilesToTrees(resources_json, strict) {
    const ptr0 = passStringToWasm0(resources_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.batchTilesToTrees(ptr0, len0, isLikeNone(strict) ? 16777215 : strict ? 1 : 0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function transitionResourceLifecycle$1(resource_json, lifecycle_json, target, strict) {
    const ptr0 = passStringToWasm0(resource_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(lifecycle_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ptr2 = passStringToWasm0(target, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len2 = WASM_VECTOR_LEN;
    const ret = wasm.transitionResourceLifecycle(ptr0, len0, ptr1, len1, ptr2, len2, isLikeNone(strict) ? 16777215 : strict ? 1 : 0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function validateConceptValues(resources_json, graph_id) {
    const ptr0 = passStringToWasm0(resources_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.validateConceptValues(ptr0, len0, ptr1, len1);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function tilesToTree(resource_json) {
    const ptr0 = passStringToWasm0(resource_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.tilesToTree(ptr0, len0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function buildTreeFromTiles(tiles_json, resource_id, graph_id) {
    const ptr0 = passStringToWasm0(tiles_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(resource_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ptr2 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len2 = WASM_VECTOR_LEN;
    const ret = wasm.buildTreeFromTiles(ptr0, len0, ptr1, len1, ptr2, len2);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function resourceLifecycleState$1(resource_json, lifecycle_json) {
    const ptr0 = passStringToWasm0(resource_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(lifecycle_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.resourceLifecycleState(ptr0, len0, ptr1, len1);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function batchTreesToTiles(trees_json, graph_id, id_keys, from_camel, strict, random_ids, resolve_markers, scopes, skip_extensions, tile_namespace) {
    const ptr0 = passStringToWasm0(trees_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    var ptr2 = isLikeNone(id_keys) ? 0 : passArrayJsValueToWasm0(id_keys, wasm.__wbindgen_malloc);
    var len2 = WASM_VECTOR_LEN;
    var ptr3 = isLikeNone(scopes) ? 0 : passStringToWasm0(scopes, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len3 = WASM_VECTOR_LEN;
    var ptr4 = isLikeNone(tile_namespace) ? 0 : passStringToWasm0(tile_namespace, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len4 = WASM_VECTOR_LEN;
    const ret = wasm.batchTreesToTiles(ptr0, len0, ptr1, len1, ptr2, len2, isLikeNone(from_camel) ? 16777215 : from_camel ? 1 : 0, isLikeNone(strict) ? 16777215 : strict ? 1 : 0, isLikeNone(random_ids) ? 16777215 : random_ids ? 1 : 0, isLikeNone(resolve_markers) ? 16777215 : resolve_markers ? 1 : 0, ptr3, len3, isLikeNone(skip_extensions) ? 16777215 : skip_extensions ? 1 : 0, ptr4, len4);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function composeResourceLayers$1(resources_json, base_graph_json, overlay_graphs_json, strict) {
    const ptr0 = passStringToWasm0(resources_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(base_graph_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ptr2 = passStringToWasm0(overlay_graphs_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len2 = WASM_VECTOR_LEN;
    const ret = wasm.composeResourceLayers(ptr0, len0, ptr1, len1, ptr2, len2, isLikeNone(strict) ? 16777215 : strict ? 1 : 0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function treeToTiles(tree_json, graph_id, resource_id, id_key, from_camel, strict, random_ids, scopes, tile_namespace) {
    const ptr0 = passStringToWasm0(tree_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    var ptr2 = isLikeNone(resource_id) ? 0 : passStringToWasm0(resource_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len2 = WASM_VECTOR_LEN;
    var ptr3 = isLikeNone(id_key) ? 0 : passStringToWasm0(id_key, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len3 = WASM_VECTOR_LEN;
    var ptr4 = isLikeNone(scopes) ? 0 : passStringToWasm0(scopes, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len4 = WASM_VECTOR_LEN;
    var ptr5 = isLikeNone(tile_namespace) ? 0 : passStringToWasm0(tile_namespace, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len5 = WASM_VECTOR_LEN;
    const ret = wasm.treeToTiles(ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3, isLikeNone(from_camel) ? 16777215 : from_camel ? 1 : 0, isLikeNone(strict) ? 16777215 : strict ? 1 : 0, isLikeNone(random_ids) ? 16777215 : random_ids ? 1 : 0, ptr4, len4, ptr5, len5);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function cardsToTree(resource_json) {
    const ptr0 = passStringToWasm0(resource_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.cardsToTree(ptr0, len0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function mergeResources(resources_json) {
    const ptr0 = passStringToWasm0(resources_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.mergeResources(ptr0, len0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function hasRdmNamespace() {
    const ret = wasm.hasRdmNamespace();
    return ret !== 0;
  }
  function setRdmNamespace(namespace) {
    const ptr0 = passStringToWasm0(namespace, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.setRdmNamespace(ptr0, len0);
    if (ret[1]) {
      throw takeFromExternrefTable0(ret[0]);
    }
  }
  function parseRdmNamespace(namespace) {
    let deferred3_0;
    let deferred3_1;
    try {
      const ptr0 = passStringToWasm0(namespace, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.parseRdmNamespace(ptr0, len0);
      var ptr2 = ret[0];
      var len2 = ret[1];
      if (ret[3]) {
        ptr2 = 0;
        len2 = 0;
        throw takeFromExternrefTable0(ret[2]);
      }
      deferred3_0 = ptr2;
      deferred3_1 = len2;
      return getStringFromWasm0(ptr2, len2);
    } finally {
      wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
    }
  }
  function getRdmNamespace() {
    const ret = wasm.getRdmNamespace();
    return ret;
  }
  function getRdmNamespaceRaw() {
    const ret = wasm.getRdmNamespaceRaw();
    return ret;
  }
  function generateValueUuid(concept_id, value, language) {
    let deferred4_0;
    let deferred4_1;
    try {
      const ptr0 = passStringToWasm0(concept_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ptr2 = passStringToWasm0(language, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len2 = WASM_VECTOR_LEN;
      const ret = wasm.generateValueUuid(ptr0, len0, ptr1, len1, ptr2, len2);
      deferred4_0 = ret[0];
      deferred4_1 = ret[1];
      return getStringFromWasm0(ret[0], ret[1]);
    } finally {
      wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
    }
  }
  function labelsToDeterministicString(labels) {
    let deferred2_0;
    let deferred2_1;
    try {
      const ret = wasm.labelsToDeterministicString(labels);
      var ptr1 = ret[0];
      var len1 = ret[1];
      if (ret[3]) {
        ptr1 = 0;
        len1 = 0;
        throw takeFromExternrefTable0(ret[2]);
      }
      deferred2_0 = ptr1;
      deferred2_1 = len1;
      return getStringFromWasm0(ptr1, len1);
    } finally {
      wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
    }
  }
  function generateCollectionUuid(name) {
    let deferred3_0;
    let deferred3_1;
    try {
      const ptr0 = passStringToWasm0(name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.generateCollectionUuid(ptr0, len0);
      var ptr2 = ret[0];
      var len2 = ret[1];
      if (ret[3]) {
        ptr2 = 0;
        len2 = 0;
        throw takeFromExternrefTable0(ret[2]);
      }
      deferred3_0 = ptr2;
      deferred3_1 = len2;
      return getStringFromWasm0(ptr2, len2);
    } finally {
      wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
    }
  }
  function generateConceptUuid(collection_id, label) {
    let deferred4_0;
    let deferred4_1;
    try {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(label, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.generateConceptUuid(ptr0, len0, ptr1, len1);
      var ptr3 = ret[0];
      var len3 = ret[1];
      if (ret[3]) {
        ptr3 = 0;
        len3 = 0;
        throw takeFromExternrefTable0(ret[2]);
      }
      deferred4_0 = ptr3;
      deferred4_1 = len3;
      return getStringFromWasm0(ptr3, len3);
    } finally {
      wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
    }
  }
  function clearRdmNamespace() {
    wasm.clearRdmNamespace();
  }
  function setCurrentLanguage$1(language) {
    const ptr0 = passStringToWasm0(language, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    wasm.setCurrentLanguage(ptr0, len0);
  }
  function getCurrentLanguage$1() {
    let deferred1_0;
    let deferred1_1;
    try {
      const ret = wasm.getCurrentLanguage();
      deferred1_0 = ret[0];
      deferred1_1 = ret[1];
      return getStringFromWasm0(ret[0], ret[1]);
    } finally {
      wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
    }
  }
  function setDescriptorLanguages(languages) {
    const ptr0 = passArrayJsValueToWasm0(languages, wasm.__wbindgen_malloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.setDescriptorLanguages(ptr0, len0);
    if (ret[1]) {
      throw takeFromExternrefTable0(ret[0]);
    }
  }
  function getDescriptorLanguages() {
    const ret = wasm.getDescriptorLanguages();
    var v1 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v1;
  }
  function main() {
    wasm.main();
  }
  function parseSkosXml(xml_content, base_uri) {
    const ptr0 = passStringToWasm0(xml_content, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(base_uri, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.parseSkosXml(ptr0, len0, ptr1, len1);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function collectionsToSkosXml(collections_json, base_uri) {
    let deferred3_0;
    let deferred3_1;
    try {
      const ptr0 = passStringToWasm0(base_uri, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.collectionsToSkosXml(collections_json, ptr0, len0);
      var ptr2 = ret[0];
      var len2 = ret[1];
      if (ret[3]) {
        ptr2 = 0;
        len2 = 0;
        throw takeFromExternrefTable0(ret[2]);
      }
      deferred3_0 = ptr2;
      deferred3_1 = len2;
      return getStringFromWasm0(ptr2, len2);
    } finally {
      wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
    }
  }
  function collectionToSkosXml(collection_json, base_uri) {
    let deferred3_0;
    let deferred3_1;
    try {
      const ptr0 = passStringToWasm0(base_uri, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.collectionToSkosXml(collection_json, ptr0, len0);
      var ptr2 = ret[0];
      var len2 = ret[1];
      if (ret[3]) {
        ptr2 = 0;
        len2 = 0;
        throw takeFromExternrefTable0(ret[2]);
      }
      deferred3_0 = ptr2;
      deferred3_1 = len2;
      return getStringFromWasm0(ptr2, len2);
    } finally {
      wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
    }
  }
  function parseSkosXmlToCollection(xml_content, base_uri) {
    const ptr0 = passStringToWasm0(xml_content, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(base_uri, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.parseSkosXmlToCollection(ptr0, len0, ptr1, len1);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function nodeDefinition(graph, node) {
    _assertClass(graph, GraphHandle);
    const ptr0 = passStringToWasm0(node, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.nodeDefinition(graph.__wbg_ptr, ptr0, len0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function applyMutationsWithOntology(graph, mutations_json, ontology_validator) {
    _assertClass(graph, GraphHandle);
    const ptr0 = passStringToWasm0(mutations_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    _assertClass(ontology_validator, OntologyValidator);
    const ret = wasm.applyMutationsWithOntology(graph.__wbg_ptr, ptr0, len0, ontology_validator.__wbg_ptr);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return GraphHandle.__wrap(ret[0]);
  }
  function registerExtensionMutation(name, handler, conformance) {
    const ptr0 = passStringToWasm0(name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    var ptr1 = isLikeNone(conformance) ? 0 : passStringToWasm0(conformance, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len1 = WASM_VECTOR_LEN;
    const ret = wasm.registerExtensionMutation(ptr0, len0, handler, ptr1, len1);
    if (ret[1]) {
      throw takeFromExternrefTable0(ret[0]);
    }
  }
  function nodeDefinitionFingerprint(definition_json) {
    let deferred3_0;
    let deferred3_1;
    try {
      const ptr0 = passStringToWasm0(definition_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.nodeDefinitionFingerprint(ptr0, len0);
      var ptr2 = ret[0];
      var len2 = ret[1];
      if (ret[3]) {
        ptr2 = 0;
        len2 = 0;
        throw takeFromExternrefTable0(ret[2]);
      }
      deferred3_0 = ptr2;
      deferred3_1 = len2;
      return getStringFromWasm0(ptr2, len2);
    } finally {
      wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
    }
  }
  function buildGraphFromModelCsvs$1(graph_csv, nodes_csv, collections_csv, rdm_namespace, autocreate_card, autocreate_widget) {
    const ptr0 = passStringToWasm0(graph_csv, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(nodes_csv, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    var ptr2 = isLikeNone(collections_csv) ? 0 : passStringToWasm0(collections_csv, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len2 = WASM_VECTOR_LEN;
    const ptr3 = passStringToWasm0(rdm_namespace, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len3 = WASM_VECTOR_LEN;
    const ret = wasm.buildGraphFromModelCsvs(ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3, isLikeNone(autocreate_card) ? 16777215 : autocreate_card ? 1 : 0, isLikeNone(autocreate_widget) ? 16777215 : autocreate_widget ? 1 : 0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function addedNodeId(graph_id, alias) {
    let deferred3_0;
    let deferred3_1;
    try {
      const ptr0 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(alias, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.addedNodeId(ptr0, len0, ptr1, len1);
      deferred3_0 = ret[0];
      deferred3_1 = ret[1];
      return getStringFromWasm0(ret[0], ret[1]);
    } finally {
      wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
    }
  }
  function applyMutationsCreate(mutations_json, graph) {
    const ptr0 = passStringToWasm0(mutations_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    let ptr1 = 0;
    if (!isLikeNone(graph)) {
      _assertClass(graph, GraphHandle);
      ptr1 = graph.__destroy_into_raw();
    }
    const ret = wasm.applyMutationsCreate(ptr0, len0, ptr1);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return GraphHandle.__wrap(ret[0]);
  }
  function planRealignmentWithOntology(graph, request_json, ontology_validator, collections_json) {
    _assertClass(graph, GraphHandle);
    const ptr0 = passStringToWasm0(request_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    _assertClass(ontology_validator, OntologyValidator);
    var ptr1 = isLikeNone(collections_json) ? 0 : passStringToWasm0(collections_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len1 = WASM_VECTOR_LEN;
    const ret = wasm.planRealignmentWithOntology(graph.__wbg_ptr, ptr0, len0, ontology_validator.__wbg_ptr, ptr1, len1);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function getRegisteredExtensionMutations() {
    const ret = wasm.getRegisteredExtensionMutations();
    return ret;
  }
  function buildGraphFromInstructions(instructions_json) {
    const ptr0 = passStringToWasm0(instructions_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.buildGraphFromInstructions(ptr0, len0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return GraphHandle.__wrap(ret[0]);
  }
  function hasExtensionMutation(name) {
    const ptr0 = passStringToWasm0(name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.hasExtensionMutation(ptr0, len0);
    return ret !== 0;
  }
  function applyMutationsFromJson(graph, mutations_json) {
    _assertClass(graph, GraphHandle);
    const ptr0 = passStringToWasm0(mutations_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.applyMutationsFromJson(graph.__wbg_ptr, ptr0, len0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return GraphHandle.__wrap(ret[0]);
  }
  function graftedId(host_graph_id, item, branch_item_id, attach_node_id, alias_suffix) {
    let deferred7_0;
    let deferred7_1;
    try {
      const ptr0 = passStringToWasm0(host_graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(item, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ptr2 = passStringToWasm0(branch_item_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len2 = WASM_VECTOR_LEN;
      const ptr3 = passStringToWasm0(attach_node_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len3 = WASM_VECTOR_LEN;
      var ptr4 = isLikeNone(alias_suffix) ? 0 : passStringToWasm0(alias_suffix, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len4 = WASM_VECTOR_LEN;
      const ret = wasm.graftedId(ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3, ptr4, len4);
      var ptr6 = ret[0];
      var len6 = ret[1];
      if (ret[3]) {
        ptr6 = 0;
        len6 = 0;
        throw takeFromExternrefTable0(ret[2]);
      }
      deferred7_0 = ptr6;
      deferred7_1 = len6;
      return getStringFromWasm0(ptr6, len6);
    } finally {
      wasm.__wbindgen_free(deferred7_0, deferred7_1, 1);
    }
  }
  function generateUuidV5(group_type, group_id, key) {
    let deferred4_0;
    let deferred4_1;
    try {
      const ptr0 = passStringToWasm0(group_type, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      var ptr1 = isLikeNone(group_id) ? 0 : passStringToWasm0(group_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len1 = WASM_VECTOR_LEN;
      const ptr2 = passStringToWasm0(key, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len2 = WASM_VECTOR_LEN;
      const ret = wasm.generateUuidV5(ptr0, len0, ptr1, len1, ptr2, len2);
      deferred4_0 = ret[0];
      deferred4_1 = ret[1];
      return getStringFromWasm0(ret[0], ret[1]);
    } finally {
      wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
    }
  }
  function planRealignment(graph, request_json, collections_json) {
    _assertClass(graph, GraphHandle);
    const ptr0 = passStringToWasm0(request_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    var ptr1 = isLikeNone(collections_json) ? 0 : passStringToWasm0(collections_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len1 = WASM_VECTOR_LEN;
    const ret = wasm.planRealignment(graph.__wbg_ptr, ptr0, len0, ptr1, len1);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function undecidedValues(resource_json, transform_json) {
    const ptr0 = passStringToWasm0(resource_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(transform_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.undecidedValues(ptr0, len0, ptr1, len1);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function buildResourcesFromBusinessCsv$1(csv_data, graph_json, collections_json, default_language, strict_concepts, uuid_namespace) {
    const ptr0 = passStringToWasm0(csv_data, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(graph_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ptr2 = passStringToWasm0(collections_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len2 = WASM_VECTOR_LEN;
    var ptr3 = isLikeNone(default_language) ? 0 : passStringToWasm0(default_language, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len3 = WASM_VECTOR_LEN;
    var ptr4 = isLikeNone(uuid_namespace) ? 0 : passStringToWasm0(uuid_namespace, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len4 = WASM_VECTOR_LEN;
    const ret = wasm.buildResourcesFromBusinessCsv(ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3, isLikeNone(strict_concepts) ? 16777215 : strict_concepts ? 1 : 0, ptr4, len4);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function proposeConceptMap(values_json, to_json, language, from_json) {
    const ptr0 = passStringToWasm0(values_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(to_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ptr2 = passStringToWasm0(language, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len2 = WASM_VECTOR_LEN;
    var ptr3 = isLikeNone(from_json) ? 0 : passStringToWasm0(from_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len3 = WASM_VECTOR_LEN;
    const ret = wasm.proposeConceptMap(ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function buildGraphFromCsvWithOntology(csv_text, options, ontology_validator) {
    const ptr0 = passStringToWasm0(csv_text, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    _assertClass(ontology_validator, OntologyValidator);
    const ret = wasm.buildGraphFromCsvWithOntology(ptr0, len0, options, ontology_validator.__wbg_ptr);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return GraphHandle.__wrap(ret[0]);
  }
  function unregisterExtensionMutation(name) {
    const ptr0 = passStringToWasm0(name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    wasm.unregisterExtensionMutation(ptr0, len0);
  }
  function applyMutationsWithExtensions(graph, mutations_json) {
    _assertClass(graph, GraphHandle);
    const ptr0 = passStringToWasm0(mutations_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.applyMutationsWithExtensions(graph.__wbg_ptr, ptr0, len0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return GraphHandle.__wrap(ret[0]);
  }
  function buildGraphFromCsv(csv_text, options) {
    const ptr0 = passStringToWasm0(csv_text, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.buildGraphFromCsv(ptr0, len0, options);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return GraphHandle.__wrap(ret[0]);
  }
  function applyTileTransform(resource_json, transform_json, context_json) {
    const ptr0 = passStringToWasm0(resource_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(transform_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    var ptr2 = isLikeNone(context_json) ? 0 : passStringToWasm0(context_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len2 = WASM_VECTOR_LEN;
    const ret = wasm.applyTileTransform(ptr0, len0, ptr1, len1, ptr2, len2);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function orphanedTiles(resource_json) {
    const ptr0 = passStringToWasm0(resource_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.orphanedTiles(ptr0, len0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function getMutationSchema() {
    const ret = wasm.getMutationSchema();
    return ret;
  }
  function validateModelCsvs$1(graph_csv, nodes_csv, collections_csv) {
    const ptr0 = passStringToWasm0(graph_csv, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(nodes_csv, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    var ptr2 = isLikeNone(collections_csv) ? 0 : passStringToWasm0(collections_csv, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len2 = WASM_VECTOR_LEN;
    const ret = wasm.validateModelCsvs(ptr0, len0, ptr1, len1, ptr2, len2);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function describeField(model_name, node_name, list) {
    let deferred3_0;
    let deferred3_1;
    try {
      var ptr0 = isLikeNone(model_name) ? 0 : passStringToWasm0(model_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(node_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.describeField(ptr0, len0, ptr1, len1, isLikeNone(list) ? 16777215 : list ? 1 : 0);
      deferred3_0 = ret[0];
      deferred3_1 = ret[1];
      return getStringFromWasm0(ret[0], ret[1]);
    } finally {
      wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
    }
  }
  function quantizeEdtf(value) {
    const ptr0 = passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.quantizeEdtf(ptr0, len0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function describeFieldGroup(model_name, node_name, nodegroup_name, list) {
    let deferred4_0;
    let deferred4_1;
    try {
      var ptr0 = isLikeNone(model_name) ? 0 : passStringToWasm0(model_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(node_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      var ptr2 = isLikeNone(nodegroup_name) ? 0 : passStringToWasm0(nodegroup_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len2 = WASM_VECTOR_LEN;
      const ret = wasm.describeFieldGroup(ptr0, len0, ptr1, len1, ptr2, len2, isLikeNone(list) ? 16777215 : list ? 1 : 0);
      deferred4_0 = ret[0];
      deferred4_1 = ret[1];
      return getStringFromWasm0(ret[0], ret[1]);
    } finally {
      wasm.__wbindgen_free(deferred4_0, deferred4_1, 1);
    }
  }
  function renderMarkdownFragment(input_json) {
    const ptr0 = passStringToWasm0(input_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.renderMarkdownFragment(ptr0, len0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function registerDeriveProvider(provider_id, options) {
    const ptr0 = passStringToWasm0(provider_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.registerDeriveProvider(ptr0, len0, options);
    if (ret[1]) {
      throw takeFromExternrefTable0(ret[0]);
    }
  }
  function hasDeriveProvider(provider_id) {
    const ptr0 = passStringToWasm0(provider_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.hasDeriveProvider(ptr0, len0);
    return ret !== 0;
  }
  function getRscvTimings() {
    const ret = wasm.getRscvTimings();
    return ret;
  }
  function printRscvTimings() {
    wasm.printRscvTimings();
  }
  function clearRscvTimings() {
    wasm.clearRscvTimings();
  }
  function newWASMResourceInstanceWrapperForResource(resource, model_id) {
    _assertClass(resource, ResourceHandle);
    var ptr0 = isLikeNone(model_id) ? 0 : passStringToWasm0(model_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len0 = WASM_VECTOR_LEN;
    const ret = wasm.newWASMResourceInstanceWrapperForResource(resource.__wbg_ptr, ptr0, len0);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return WASMResourceInstanceWrapper.__wrap(ret[0]);
  }
  function newWASMResourceInstanceWrapperForModel(model_id, resource_id) {
    const ptr0 = passStringToWasm0(model_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    var ptr1 = isLikeNone(resource_id) ? 0 : passStringToWasm0(resource_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len1 = WASM_VECTOR_LEN;
    const ret = wasm.newWASMResourceInstanceWrapperForModel(ptr0, len0, ptr1, len1);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return WASMResourceInstanceWrapper.__wrap(ret[0]);
  }
  function extensionCacheEntry$1(store, key) {
    const ptr0 = passStringToWasm0(store, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(key, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.extensionCacheEntry(ptr0, len0, ptr1, len1);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function composeCollectionsInGlobalRdmCache(target_id, source_ids, target_name) {
    const ptr0 = passStringToWasm0(target_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passArrayJsValueToWasm0(source_ids, wasm.__wbindgen_malloc);
    const len1 = WASM_VECTOR_LEN;
    var ptr2 = isLikeNone(target_name) ? 0 : passStringToWasm0(target_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    var len2 = WASM_VECTOR_LEN;
    const ret = wasm.composeCollectionsInGlobalRdmCache(ptr0, len0, ptr1, len1, ptr2, len2);
    return ret >>> 0;
  }
  function updateCollectionInGlobalRdmCache(collection_id, labels) {
    const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.updateCollectionInGlobalRdmCache(ptr0, len0, labels);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return ret[0] >>> 0;
  }
  function removeFromGlobalRdmCache(collection_id) {
    const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.removeFromGlobalRdmCache(ptr0, len0);
    return ret !== 0;
  }
  function globalRdmGetParentId(collection_id, concept_id) {
    const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(concept_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.globalRdmGetParentId(ptr0, len0, ptr1, len1);
    return ret;
  }
  function globalRdmConceptPrefLabel(collection_id, concept_id, language) {
    const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(concept_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ptr2 = passStringToWasm0(language, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len2 = WASM_VECTOR_LEN;
    const ret = wasm.globalRdmConceptPrefLabel(ptr0, len0, ptr1, len1, ptr2, len2);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function clearLoadedValueCaches$1() {
    wasm.clearLoadedValueCaches();
  }
  function globalRdmHasCollection(collection_id) {
    const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.globalRdmHasCollection(ptr0, len0);
    return ret !== 0;
  }
  function hasGlobalRdmCache() {
    const ret = wasm.hasGlobalRdmCache();
    return ret !== 0;
  }
  function updateCollectionNestedInGlobalRdmCache(collection_id, structure) {
    const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.updateCollectionNestedInGlobalRdmCache(ptr0, len0, structure);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return ret[0] >>> 0;
  }
  function composeCollectionsFromCsvInGlobalRdmCache(csv_text) {
    const ptr0 = passStringToWasm0(csv_text, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.composeCollectionsFromCsvInGlobalRdmCache(ptr0, len0);
    if (ret[3]) {
      throw takeFromExternrefTable0(ret[2]);
    }
    var v2 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v2;
  }
  function addCollectionToGlobalRdmCache(collection) {
    const ret = wasm.addCollectionToGlobalRdmCache(collection);
    if (ret[1]) {
      throw takeFromExternrefTable0(ret[0]);
    }
  }
  function cachedConceptValue$1(collection_id, value_id) {
    const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(value_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.cachedConceptValue(ptr0, len0, ptr1, len1);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function addToGlobalRdmCacheFromSkosXml(xml_content, base_uri) {
    const ptr0 = passStringToWasm0(xml_content, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(base_uri, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.addToGlobalRdmCacheFromSkosXml(ptr0, len0, ptr1, len1);
    if (ret[3]) {
      throw takeFromExternrefTable0(ret[2]);
    }
    var v3 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v3;
  }
  function globalRdmLookupValue(collection_id, value_id) {
    const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(value_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.globalRdmLookupValue(ptr0, len0, ptr1, len1);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function globalRdmGetCollectionIds() {
    const ret = wasm.globalRdmGetCollectionIds();
    var v1 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v1;
  }
  function setGlobalRdmCache(cache) {
    _assertClass(cache, WasmRdmCache);
    wasm.setGlobalRdmCache(cache.__wbg_ptr);
  }
  function clearGlobalRdmCache() {
    wasm.clearGlobalRdmCache();
  }
  function getGlobalRdmCache() {
    const ret = wasm.getGlobalRdmCache();
    return ret;
  }
  function addToGlobalRdmCacheFromSkosJson(json_content) {
    const ptr0 = passStringToWasm0(json_content, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.addToGlobalRdmCacheFromSkosJson(ptr0, len0);
    if (ret[3]) {
      throw takeFromExternrefTable0(ret[2]);
    }
    var v2 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v2;
  }
  function globalRdmLookupLabel(collection_id, concept_id, language) {
    const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(concept_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ptr2 = passStringToWasm0(language, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len2 = WASM_VECTOR_LEN;
    const ret = wasm.globalRdmLookupLabel(ptr0, len0, ptr1, len1, ptr2, len2);
    return ret;
  }
  function isListDatatype(datatype) {
    const ptr0 = passStringToWasm0(datatype, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.isListDatatype(ptr0, len0);
    return ret !== 0;
  }
  function getWidgetForDatatype(datatype) {
    const ptr0 = passStringToWasm0(datatype, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.getWidgetForDatatype(ptr0, len0);
    return ret;
  }
  function extensionCoerce(datatype, value, config) {
    const ptr0 = passStringToWasm0(datatype, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.extensionCoerce(ptr0, len0, value, isLikeNone(config) ? 0 : addToExternrefTable0(config));
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function hasDisplayRenderer(datatype) {
    const ptr0 = passStringToWasm0(datatype, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.hasDisplayRenderer(ptr0, len0);
    return ret !== 0;
  }
  function widgetMappings() {
    const ret = wasm.widgetMappings();
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function registerExtensionHandler(datatype, options) {
    const ptr0 = passStringToWasm0(datatype, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.registerExtensionHandler(ptr0, len0, options);
    if (ret[1]) {
      throw takeFromExternrefTable0(ret[0]);
    }
  }
  function listDatatypes() {
    const ret = wasm.listDatatypes();
    var v1 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v1;
  }
  function getRegisteredExtensionHandlers() {
    const ret = wasm.getRegisteredExtensionHandlers();
    return ret;
  }
  function unregisterExtensionHandler(datatype) {
    const ptr0 = passStringToWasm0(datatype, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.unregisterExtensionHandler(ptr0, len0);
    return ret !== 0;
  }
  function registerWidgetForDatatype(datatype, widget_name) {
    const ptr0 = passStringToWasm0(datatype, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(widget_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    wasm.registerWidgetForDatatype(ptr0, len0, ptr1, len1);
  }
  function foldMayMatch(datatype, summary, predicate, config) {
    const ptr0 = passStringToWasm0(datatype, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.foldMayMatch(ptr0, len0, summary, predicate, isLikeNone(config) ? 0 : addToExternrefTable0(config));
    return ret !== 0;
  }
  function registeredWidgets() {
    const ret = wasm.registeredWidgets();
    var v1 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v1;
  }
  function registerListDatatype(datatype) {
    const ptr0 = passStringToWasm0(datatype, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    wasm.registerListDatatype(ptr0, len0);
  }
  function extensionResolveMarkers(datatype, tile_data, language, config) {
    const ptr0 = passStringToWasm0(datatype, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(language, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.extensionResolveMarkers(ptr0, len0, tile_data, ptr1, len1, isLikeNone(config) ? 0 : addToExternrefTable0(config));
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function registerWidget(widget_id, widget_name, datatype, default_config_json) {
    const ptr0 = passStringToWasm0(widget_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(widget_name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ptr2 = passStringToWasm0(datatype, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len2 = WASM_VECTOR_LEN;
    const ptr3 = passStringToWasm0(default_config_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len3 = WASM_VECTOR_LEN;
    wasm.registerWidget(ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3);
  }
  function extensionRenderDisplay(datatype, tile_data, language) {
    const ptr0 = passStringToWasm0(datatype, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(language, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.extensionRenderDisplay(ptr0, len0, tile_data, ptr1, len1);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function hasExtensionHandler(datatype) {
    const ptr0 = passStringToWasm0(datatype, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.hasExtensionHandler(ptr0, len0);
    return ret !== 0;
  }
  function findNeededCollections(tree_json, alias_to_collection) {
    const ptr0 = passStringToWasm0(tree_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.findNeededCollections(ptr0, len0, alias_to_collection);
    if (ret[3]) {
      throw takeFromExternrefTable0(ret[2]);
    }
    var v2 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v2;
  }
  function getDefaultResolvableDatatypes() {
    const ret = wasm.getDefaultResolvableDatatypes();
    var v1 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v1;
  }
  function getDefaultConfigKeys() {
    const ret = wasm.getDefaultConfigKeys();
    var v1 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v1;
  }
  function collectionsForTree(tree_json, graph_id) {
    const ptr0 = passStringToWasm0(tree_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.collectionsForTree(ptr0, len0, ptr1, len1);
    if (ret[3]) {
      throw takeFromExternrefTable0(ret[2]);
    }
    var v3 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
    wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
    return v3;
  }
  function buildAliasToCollectionMap(graph_json, resolvable_datatypes, config_keys) {
    const ptr0 = passStringToWasm0(graph_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    var ptr1 = isLikeNone(resolvable_datatypes) ? 0 : passArrayJsValueToWasm0(resolvable_datatypes, wasm.__wbindgen_malloc);
    var len1 = WASM_VECTOR_LEN;
    var ptr2 = isLikeNone(config_keys) ? 0 : passArrayJsValueToWasm0(config_keys, wasm.__wbindgen_malloc);
    var len2 = WASM_VECTOR_LEN;
    const ret = wasm.buildAliasToCollectionMap(ptr0, len0, ptr1, len1, ptr2, len2);
    if (ret[2]) {
      throw takeFromExternrefTable0(ret[1]);
    }
    return takeFromExternrefTable0(ret[0]);
  }
  function isValidUuid(s) {
    const ptr0 = passStringToWasm0(s, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.isValidUuid(ptr0, len0);
    return ret !== 0;
  }
  function __wbg_adapter_6(arg0, arg1, arg2, arg3) {
    const ptr0 = passStringToWasm0(arg3, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.closure18_externref_shim(arg0, arg1, arg2, ptr0, len0);
    return ret;
  }
  function __wbg_adapter_9(arg0, arg1, arg2) {
    const ptr0 = passStringToWasm0(arg2, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.closure17_externref_shim(arg0, arg1, ptr0, len0);
    return ret;
  }
  function __wbg_adapter_14(arg0, arg1, arg2, arg3) {
    const ptr0 = passStringToWasm0(arg2, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ptr1 = passStringToWasm0(arg3, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len1 = WASM_VECTOR_LEN;
    const ret = wasm.closure19_externref_shim(arg0, arg1, ptr0, len0, ptr1, len1);
    return ret;
  }
  function __wbg_adapter_803(arg0, arg1, arg2, arg3) {
    wasm.closure755_externref_shim(arg0, arg1, arg2, arg3);
  }
  const GraphHandleFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_graphhandle_free(ptr >>> 0, 1));
  class GraphHandle {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(GraphHandle.prototype);
      obj.__wbg_ptr = ptr;
      GraphHandleFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      GraphHandleFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_graphhandle_free(ptr, 0);
    }
    get author() {
      const ret = wasm.graphhandle_get_author(this.__wbg_ptr);
      return ret;
    }
    get config() {
      const ret = wasm.graphhandle_get_config(this.__wbg_ptr);
      return ret;
    }
    getSchema() {
      const ret = wasm.graphhandle_getSchema(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    get graphid() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.graphhandle_get_graphid(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    get version() {
      const ret = wasm.graphhandle_get_version(this.__wbg_ptr);
      return ret;
    }
    get graphId() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.graphhandle_graph_id_js(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    get subtitle() {
      const ret = wasm.graphhandle_get_subtitle(this.__wbg_ptr);
      return ret;
    }
    get iconclass() {
      const ret = wasm.graphhandle_get_iconclass(this.__wbg_ptr);
      return ret;
    }
    get isresource() {
      const ret = wasm.graphhandle_get_isresource(this.__wbg_ptr);
      return ret;
    }
    get nodegroups() {
      const ret = wasm.graphhandle_get_nodegroups(this.__wbg_ptr);
      return ret;
    }
    get description() {
      const ret = wasm.graphhandle_get_description(this.__wbg_ptr);
      return ret;
    }
    get is_editable() {
      const ret = wasm.graphhandle_get_is_editable(this.__wbg_ptr);
      return ret;
    }
    get ontology_id() {
      const ret = wasm.graphhandle_get_ontology_id(this.__wbg_ptr);
      return ret;
    }
    get template_id() {
      const ret = wasm.graphhandle_get_template_id(this.__wbg_ptr);
      return ret;
    }
    static fromJsonString(json_str) {
      const ptr0 = passStringToWasm0(json_str, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.graphhandle_fromJsonString(ptr0, len0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return GraphHandle.__wrap(ret[0]);
    }
    get jsonldcontext() {
      const ret = wasm.graphhandle_get_jsonldcontext(this.__wbg_ptr);
      return ret;
    }
    getNodeById(id) {
      const ptr0 = passStringToWasm0(id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.graphhandle_getNodeById(this.__wbg_ptr, ptr0, len0);
      return ret;
    }
    get deploymentdate() {
      const ret = wasm.graphhandle_get_deploymentdate(this.__wbg_ptr);
      return ret;
    }
    get deploymentfile() {
      const ret = wasm.graphhandle_get_deploymentfile(this.__wbg_ptr);
      return ret;
    }
    getNodeByAlias(alias) {
      const ptr0 = passStringToWasm0(alias, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.graphhandle_getNodeByAlias(this.__wbg_ptr, ptr0, len0);
      return ret;
    }
    get functions_x_graphs() {
      const ret = wasm.graphhandle_get_functions_x_graphs(this.__wbg_ptr);
      return ret;
    }
    get cards_x_nodes_x_widgets() {
      const ret = wasm.graphhandle_get_cards_x_nodes_x_widgets(this.__wbg_ptr);
      return ret;
    }
    overrideDescriptorTemplate(descriptor_type, string_template) {
      const ptr0 = passStringToWasm0(descriptor_type, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(string_template, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.graphhandle_overrideDescriptorTemplate(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    get relatable_resource_model_ids() {
      const ret = wasm.graphhandle_get_relatable_resource_model_ids(this.__wbg_ptr);
      return ret;
    }
    get resource_2_resource_constraints() {
      const ret = wasm.graphhandle_get_resource_2_resource_constraints(this.__wbg_ptr);
      return ret;
    }
    constructor(json_data) {
      const ret = wasm.graphhandle_new(json_data);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      GraphHandleFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    copy() {
      const ret = wasm.graphhandle_copy(this.__wbg_ptr);
      return GraphHandle.__wrap(ret);
    }
    toJSON() {
      const ret = wasm.graphhandle_toJSON(this.__wbg_ptr);
      return ret;
    }
    get name() {
      const ret = wasm.graphhandle_get_name(this.__wbg_ptr);
      return StaticTranslatableString.__wrap(ret);
    }
    get root() {
      const ret = wasm.graphhandle_get_root(this.__wbg_ptr);
      return StaticNode.__wrap(ret);
    }
    get slug() {
      const ret = wasm.graphhandle_get_slug(this.__wbg_ptr);
      return ret;
    }
    register() {
      const ret = wasm.graphhandle_register(this.__wbg_ptr);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    get cards() {
      const ret = wasm.graphhandle_get_cards(this.__wbg_ptr);
      return ret;
    }
    get color() {
      const ret = wasm.graphhandle_get_color(this.__wbg_ptr);
      return ret;
    }
    get edges() {
      const ret = wasm.graphhandle_get_edges(this.__wbg_ptr);
      return ret;
    }
    get nodes() {
      const ret = wasm.graphhandle_get_nodes(this.__wbg_ptr);
      return ret;
    }
  }
  if (Symbol.dispose) GraphHandle.prototype[Symbol.dispose] = GraphHandle.prototype.free;
  const OntologyValidatorFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_ontologyvalidator_free(ptr >>> 0, 1));
  class OntologyValidator {
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      OntologyValidatorFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_ontologyvalidator_free(ptr, 0);
    }
    get classCount() {
      const ret = wasm.ontologyvalidator_class_count(this.__wbg_ptr);
      return ret >>> 0;
    }
    validateEdge(domain_class, property, range_class) {
      const ptr0 = passStringToWasm0(domain_class, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(property, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ptr2 = passStringToWasm0(range_class, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len2 = WASM_VECTOR_LEN;
      const ret = wasm.ontologyvalidator_validateEdge(this.__wbg_ptr, ptr0, len0, ptr1, len1, ptr2, len2);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    isValidClass(class_uri) {
      const ptr0 = passStringToWasm0(class_uri, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.ontologyvalidator_isValidClass(this.__wbg_ptr, ptr0, len0);
      return ret !== 0;
    }
    constructor(rdfs_xml) {
      const ptr0 = passArrayJsValueToWasm0(rdfs_xml, wasm.__wbindgen_malloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.ontologyvalidator_new(ptr0, len0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      OntologyValidatorFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
  }
  if (Symbol.dispose) OntologyValidator.prototype[Symbol.dispose] = OntologyValidator.prototype.free;
  const PseudoListFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_pseudolist_free(ptr >>> 0, 1));
  let PseudoList$1 = class PseudoList2 {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(PseudoList2.prototype);
      obj.__wbg_ptr = ptr;
      PseudoListFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      PseudoListFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_pseudolist_free(ptr, 0);
    }
    get nodeAlias() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.pseudolist_nodeAlias(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    isIterable() {
      const ret = wasm.pseudolist_isIterable(this.__wbg_ptr);
      return ret !== 0;
    }
    get totalValues() {
      const ret = wasm.pseudolist_totalValues(this.__wbg_ptr);
      return ret >>> 0;
    }
    getAllValues() {
      const ret = wasm.pseudolist_getAllValues(this.__wbg_ptr);
      var v1 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
      wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
      return v1;
    }
    matchingEntries(parent_tile_id, nodegroup_id, parent_nodegroup_id) {
      var ptr0 = isLikeNone(parent_tile_id) ? 0 : passStringToWasm0(parent_tile_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      var ptr1 = isLikeNone(nodegroup_id) ? 0 : passStringToWasm0(nodegroup_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len1 = WASM_VECTOR_LEN;
      var ptr2 = isLikeNone(parent_nodegroup_id) ? 0 : passStringToWasm0(parent_nodegroup_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len2 = WASM_VECTOR_LEN;
      const ret = wasm.pseudolist_matchingEntries(this.__wbg_ptr, ptr0, len0, ptr1, len1, ptr2, len2);
      var v4 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
      wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
      return v4;
    }
    getValue(value_index) {
      const ret = wasm.pseudolist_getValue(this.__wbg_ptr, value_index);
      return ret;
    }
    get isLoaded() {
      const ret = wasm.pseudolist_isLoaded(this.__wbg_ptr);
      return ret !== 0;
    }
    get isSingle() {
      const ret = wasm.pseudolist_isSingle(this.__wbg_ptr);
      return ret !== 0;
    }
  };
  if (Symbol.dispose) PseudoList$1.prototype[Symbol.dispose] = PseudoList$1.prototype.free;
  const PseudoNodeFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_pseudonode_free(ptr >>> 0, 1));
  class PseudoNode {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(PseudoNode.prototype);
      obj.__wbg_ptr = ptr;
      PseudoNodeFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      PseudoNodeFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_pseudonode_free(ptr, 0);
    }
    get config() {
      const ret = wasm.pseudonode_get_config(this.__wbg_ptr);
      return ret;
    }
    get nodeid() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.pseudonode_get_nodeid(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    isIterable() {
      const ret = wasm.pseudonode_isIterable(this.__wbg_ptr);
      return ret !== 0;
    }
    get datatype() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.pseudonode_get_datatype(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    get graphId() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.pseudonode_get_graph_id(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    get isInner() {
      const ret = wasm.pseudonode_get_is_inner(this.__wbg_ptr);
      return ret !== 0;
    }
    get isOuter() {
      const ret = wasm.pseudonode_get_is_outer(this.__wbg_ptr);
      return ret !== 0;
    }
    get fieldname() {
      const ret = wasm.pseudonode_get_fieldname(this.__wbg_ptr);
      return ret;
    }
    get istopnode() {
      const ret = wasm.pseudonode_get_istopnode(this.__wbg_ptr);
      return ret !== 0;
    }
    get sortorder() {
      const ret = wasm.pseudonode_get_sortorder(this.__wbg_ptr);
      return ret;
    }
    get exportable() {
      const ret = wasm.pseudonode_get_exportable(this.__wbg_ptr);
      return ret !== 0;
    }
    get isrequired() {
      const ret = wasm.pseudonode_get_isrequired(this.__wbg_ptr);
      return ret !== 0;
    }
    get childNodes() {
      const ret = wasm.pseudonode_get_child_nodes(this.__wbg_ptr);
      return ret;
    }
    get description() {
      const ret = wasm.pseudonode_get_description(this.__wbg_ptr);
      return ret;
    }
    get isCollector() {
      const ret = wasm.pseudonode_get_is_collector(this.__wbg_ptr);
      return ret !== 0;
    }
    get issearchable() {
      const ret = wasm.pseudonode_get_issearchable(this.__wbg_ptr);
      return ret !== 0;
    }
    get nodegroup_id() {
      const ret = wasm.pseudonode_get_nodegroup_id(this.__wbg_ptr);
      return ret;
    }
    get ontologyclass() {
      const ret = wasm.pseudonode_get_ontologyclass(this.__wbg_ptr);
      return ret;
    }
    get hascustomalias() {
      const ret = wasm.pseudonode_get_hascustomalias(this.__wbg_ptr);
      return ret !== 0;
    }
    get parentproperty() {
      const ret = wasm.pseudonode_get_parentproperty(this.__wbg_ptr);
      return ret;
    }
    getNodePlaceholder() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.pseudonode_getNodePlaceholder(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    get childNodeAliases() {
      const ret = wasm.pseudonode_get_child_node_aliases(this.__wbg_ptr);
      return ret;
    }
    get sourcebranchpublicationId() {
      const ret = wasm.pseudonode_get_sourcebranchpublication_id(this.__wbg_ptr);
      return ret;
    }
    toJSON() {
      const ret = wasm.pseudonode_toJSON(this.__wbg_ptr);
      return ret;
    }
    get name() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.pseudonode_get_name(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    get node() {
      const ret = wasm.pseudonode_get_node(this.__wbg_ptr);
      return ret;
    }
    get size() {
      const ret = wasm.pseudonode_get_size(this.__wbg_ptr);
      return ret >>> 0;
    }
    get alias() {
      const ret = wasm.pseudonode_get_alias(this.__wbg_ptr);
      return ret;
    }
    get inner() {
      const ret = wasm.pseudonode_get_inner(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return PseudoNode.__wrap(ret[0]);
    }
  }
  if (Symbol.dispose) PseudoNode.prototype[Symbol.dispose] = PseudoNode.prototype.free;
  const PseudoValueFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_pseudovalue_free(ptr >>> 0, 1));
  let PseudoValue$1 = class PseudoValue2 {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(PseudoValue2.prototype);
      obj.__wbg_ptr = ptr;
      PseudoValueFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      PseudoValueFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_pseudovalue_free(ptr, 0);
    }
    get nodeAlias() {
      const ret = wasm.pseudovalue_nodeAlias(this.__wbg_ptr);
      return ret;
    }
    get independent() {
      const ret = wasm.pseudovalue_independent(this.__wbg_ptr);
      return ret !== 0;
    }
    isIterable() {
      const ret = wasm.pseudovalue_isIterable(this.__wbg_ptr);
      return ret !== 0;
    }
    toSnapshot() {
      const ret = wasm.pseudovalue_toSnapshot(this.__wbg_ptr);
      return ret;
    }
    get isCollector() {
      const ret = wasm.pseudovalue_isCollector(this.__wbg_ptr);
      return ret !== 0;
    }
    get nodegroupId() {
      const ret = wasm.pseudovalue_nodegroupId(this.__wbg_ptr);
      return ret;
    }
    get name() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.pseudovalue_name(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    get node() {
      const ret = wasm.pseudovalue_node(this.__wbg_ptr);
      return StaticNode.__wrap(ret);
    }
    get tile() {
      const ret = wasm.pseudovalue_tile(this.__wbg_ptr);
      return ret;
    }
    clear() {
      wasm.pseudovalue_clear(this.__wbg_ptr);
    }
    get nodeId() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.pseudovalue_nodeId(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    get tileId() {
      const ret = wasm.pseudovalue_tileId(this.__wbg_ptr);
      return ret;
    }
    get datatype() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.pseudovalue_datatype(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    get hasTile() {
      const ret = wasm.pseudovalue_hasTile(this.__wbg_ptr);
      return ret !== 0;
    }
    get isInner() {
      const ret = wasm.pseudovalue_isInner(this.__wbg_ptr);
      return ret !== 0;
    }
    get isOuter() {
      const ret = wasm.pseudovalue_isOuter(this.__wbg_ptr);
      return ret !== 0;
    }
    set tile(tile) {
      wasm.pseudovalue_set_tile(this.__wbg_ptr, tile);
    }
    get inner() {
      const ret = wasm.pseudovalue_inner(this.__wbg_ptr);
      return ret;
    }
    get tileData() {
      const ret = wasm.pseudovalue_tileData(this.__wbg_ptr);
      return ret;
    }
  };
  if (Symbol.dispose) PseudoValue$1.prototype[Symbol.dispose] = PseudoValue$1.prototype.free;
  const RegistryHandleFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_registryhandle_free(ptr >>> 0, 1));
  class RegistryHandle {
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      RegistryHandleFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_registryhandle_free(ptr, 0);
    }
    getSummary(resource_id) {
      const ptr0 = passStringToWasm0(resource_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_getSummary(this.__wbg_ptr, ptr0, len0);
      return ret;
    }
    getAllFull() {
      const ret = wasm.registryhandle_getAllFull(this.__wbg_ptr);
      var v1 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
      wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
      return v1;
    }
    getGraphId(resource_id) {
      const ptr0 = passStringToWasm0(resource_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_getGraphId(this.__wbg_ptr, ptr0, len0);
      return ret;
    }
    memoryStats() {
      const ret = wasm.registryhandle_memoryStats(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    relatedEntry(resource_id) {
      const ptr0 = passStringToWasm0(resource_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_relatedEntry(this.__wbg_ptr, ptr0, len0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    populateCaches(resources, graph, enrich_relationships, strict, recompute_descriptors) {
      const ptr0 = passArrayJsValueToWasm0(resources, wasm.__wbindgen_malloc);
      const len0 = WASM_VECTOR_LEN;
      _assertClass(graph, GraphHandle);
      const ret = wasm.registryhandle_populateCaches(this.__wbg_ptr, ptr0, len0, graph.__wbg_ptr, isLikeNone(enrich_relationships) ? 16777215 : enrich_relationships ? 1 : 0, isLikeNone(strict) ? 16777215 : strict ? 1 : 0, isLikeNone(recompute_descriptors) ? 16777215 : recompute_descriptors ? 1 : 0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    insertFromJson(summary_json) {
      const ptr0 = passStringToWasm0(summary_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_insertFromJson(this.__wbg_ptr, ptr0, len0);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    mergeFromResources(resources, store_full, include_caches) {
      const ret = wasm.registryhandle_mergeFromResources(this.__wbg_ptr, resources, isLikeNone(store_full) ? 16777215 : store_full ? 1 : 0, isLikeNone(include_caches) ? 16777215 : include_caches ? 1 : 0);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    getNodeValuesIndex(graph_id, node_identifier) {
      const ptr0 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(node_identifier, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_getNodeValuesIndex(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    memoryStatsDetailed() {
      const ret = wasm.registryhandle_memoryStatsDetailed(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    getAllFullForGraph(graph_id) {
      const ptr0 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_getAllFullForGraph(this.__wbg_ptr, ptr0, len0);
      var v2 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
      wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
      return v2;
    }
    getFullIdsForGraph(graph_id) {
      const ptr0 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_getFullIdsForGraph(this.__wbg_ptr, ptr0, len0);
      var v2 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
      wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
      return v2;
    }
    markAggregatePending(target_id, count) {
      const ptr0 = passStringToWasm0(target_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_markAggregatePending(this.__wbg_ptr, ptr0, len0, count);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    getFilteredTileValues(graph_id, filter_node, filter_values, extract_node, flatten_localized, required_scope) {
      const ptr0 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(filter_node, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ptr2 = passArrayJsValueToWasm0(filter_values, wasm.__wbindgen_malloc);
      const len2 = WASM_VECTOR_LEN;
      const ptr3 = passStringToWasm0(extract_node, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len3 = WASM_VECTOR_LEN;
      var ptr4 = isLikeNone(required_scope) ? 0 : passStringToWasm0(required_scope, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len4 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_getFilteredTileValues(this.__wbg_ptr, ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3, isLikeNone(flatten_localized) ? 16777215 : flatten_localized ? 1 : 0, ptr4, len4);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    applyAggregateAdditions(target_id, added_ids) {
      const ptr0 = passStringToWasm0(target_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passArrayJsValueToWasm0(added_ids, wasm.__wbindgen_malloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_applyAggregateAdditions(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    applyAggregateFunctions(target_id) {
      const ptr0 = passStringToWasm0(target_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_applyAggregateFunctions(this.__wbg_ptr, ptr0, len0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    mergeFromResourcesJson(resources_json, store_full, include_caches) {
      const ptr0 = passStringToWasm0(resources_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_mergeFromResourcesJson(this.__wbg_ptr, ptr0, len0, isLikeNone(store_full) ? 16777215 : store_full ? 1 : 0, isLikeNone(include_caches) ? 16777215 : include_caches ? 1 : 0);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    populateCachesFromJson(resources_json, graph_id, enrich_relationships, strict, recompute_descriptors) {
      const ptr0 = passStringToWasm0(resources_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_populateCachesFromJson(this.__wbg_ptr, ptr0, len0, ptr1, len1, isLikeNone(enrich_relationships) ? 16777215 : enrich_relationships ? 1 : 0, isLikeNone(strict) ? 16777215 : strict ? 1 : 0, isLikeNone(recompute_descriptors) ? 16777215 : recompute_descriptors ? 1 : 0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    getValueToResourcesIndex(graph_id, node_identifier, flatten_localized) {
      const ptr0 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(node_identifier, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_getValueToResourcesIndex(this.__wbg_ptr, ptr0, len0, ptr1, len1, isLikeNone(flatten_localized) ? 16777215 : flatten_localized ? 1 : 0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    loadFromBusinessDataBytes(bytes, store_full, include_caches) {
      const ptr0 = passArray8ToWasm0(bytes, wasm.__wbindgen_malloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_loadFromBusinessDataBytes(this.__wbg_ptr, ptr0, len0, isLikeNone(store_full) ? 16777215 : store_full ? 1 : 0, isLikeNone(include_caches) ? 16777215 : include_caches ? 1 : 0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    constructor() {
      const ret = wasm.registryhandle_new();
      this.__wbg_ptr = ret >>> 0;
      RegistryHandleFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    insert(summary) {
      const ret = wasm.registryhandle_insert(this.__wbg_ptr, summary);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    get length() {
      const ret = wasm.registryhandle_length(this.__wbg_ptr);
      return ret >>> 0;
    }
    contains(resource_id) {
      const ptr0 = passStringToWasm0(resource_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_contains(this.__wbg_ptr, ptr0, len0);
      return ret !== 0;
    }
    getFull(resource_id) {
      const ptr0 = passStringToWasm0(resource_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_getFull(this.__wbg_ptr, ptr0, len0);
      return ret;
    }
    hasFull(resource_id) {
      const ptr0 = passStringToWasm0(resource_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.registryhandle_hasFull(this.__wbg_ptr, ptr0, len0);
      return ret !== 0;
    }
    get isEmpty() {
      const ret = wasm.registryhandle_is_empty(this.__wbg_ptr);
      return ret !== 0;
    }
  }
  if (Symbol.dispose) RegistryHandle.prototype[Symbol.dispose] = RegistryHandle.prototype.free;
  const ResourceHandleFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_resourcehandle_free(ptr >>> 0, 1));
  class ResourceHandle {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(ResourceHandle.prototype);
      obj.__wbg_ptr = ptr;
      ResourceHandleFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    static __unwrap(jsValue) {
      if (!(jsValue instanceof ResourceHandle)) {
        return 0;
      }
      return jsValue.__destroy_into_raw();
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      ResourceHandleFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_resourcehandle_free(ptr, 0);
    }
    get __scopes() {
      const ret = wasm.resourcehandle_get_scopes(this.__wbg_ptr);
      return ret;
    }
    set __scopes(value) {
      wasm.resourcehandle_set_scopes(this.__wbg_ptr, value);
    }
    set metadata(value) {
      wasm.resourcehandle_set_metadata(this.__wbg_ptr, value);
    }
    get tilesLoaded() {
      const ret = wasm.resourcehandle_tiles_loaded(this.__wbg_ptr);
      return ret !== 0;
    }
    static fromJsonString(json_str) {
      const ptr0 = passStringToWasm0(json_str, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.resourcehandle_fromJsonString(ptr0, len0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return ResourceHandle.__wrap(ret[0]);
    }
    get resourceinstance() {
      const ret = wasm.resourcehandle_resourceinstance(this.__wbg_ptr);
      return StaticResourceMetadata.__wrap(ret);
    }
    set resourceinstance(value) {
      const ret = wasm.resourcehandle_set_resourceinstance(this.__wbg_ptr, value);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    static fromBusinessDataJsonString(json_str) {
      const ptr0 = passStringToWasm0(json_str, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.resourcehandle_fromBusinessDataJsonString(ptr0, len0);
      if (ret[3]) {
        throw takeFromExternrefTable0(ret[2]);
      }
      var v2 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
      wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
      return v2;
    }
    constructor(data) {
      const ret = wasm.resourcehandle_new(data);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      ResourceHandleFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    copy() {
      const ret = wasm.resourcehandle_copy(this.__wbg_ptr);
      return ResourceHandle.__wrap(ret);
    }
    get tiles() {
      const ret = wasm.resourcehandle_tiles(this.__wbg_ptr);
      return ret;
    }
    toJSON() {
      const ret = wasm.resourcehandle_toJSON(this.__wbg_ptr);
      return ret;
    }
    get metadata() {
      const ret = wasm.resourcehandle_metadata(this.__wbg_ptr);
      return ret;
    }
    get __cache() {
      const ret = wasm.resourcehandle_get_cache(this.__wbg_ptr);
      return ret;
    }
    set __cache(value) {
      wasm.resourcehandle_set_cache(this.__wbg_ptr, value);
    }
    set tiles(value) {
      wasm.resourcehandle_set_tiles(this.__wbg_ptr, value);
    }
  }
  if (Symbol.dispose) ResourceHandle.prototype[Symbol.dispose] = ResourceHandle.prototype.free;
  const StaticCardFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_staticcard_free(ptr >>> 0, 1));
  class StaticCard {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(StaticCard.prototype);
      obj.__wbg_ptr = ptr;
      StaticCardFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      StaticCardFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_staticcard_free(ptr, 0);
    }
    get active() {
      const ret = wasm.staticcard_get_active(this.__wbg_ptr);
      return ret;
    }
    get cardid() {
      const ret = wasm.staticcard_get_cardid(this.__wbg_ptr);
      return ret;
    }
    get config() {
      const ret = wasm.staticcard_get_config(this.__wbg_ptr);
      return ret;
    }
    set active(value) {
      wasm.staticcard_set_active(this.__wbg_ptr, value);
    }
    set cardid(value) {
      wasm.staticcard_set_cardid(this.__wbg_ptr, value);
    }
    set config(value) {
      wasm.staticcard_set_config(this.__wbg_ptr, value);
    }
    get visible() {
      const ret = wasm.staticcard_get_visible(this.__wbg_ptr);
      return ret;
    }
    set visible(value) {
      wasm.staticcard_set_visible(this.__wbg_ptr, value);
    }
    get cssclass() {
      const ret = wasm.staticcard_get_cssclass(this.__wbg_ptr);
      return ret;
    }
    get graph_id() {
      const ret = wasm.staticcard_get_graph_id(this.__wbg_ptr);
      return ret;
    }
    get helptext() {
      const ret = wasm.staticcard_get_helptext(this.__wbg_ptr);
      return StaticTranslatableString.__wrap(ret);
    }
    set cssclass(value) {
      wasm.staticcard_set_cssclass(this.__wbg_ptr, value);
    }
    set graph_id(value) {
      wasm.staticcard_set_graph_id(this.__wbg_ptr, value);
    }
    set helptext(value) {
      _assertClass(value, StaticTranslatableString);
      var ptr0 = value.__destroy_into_raw();
      wasm.staticcard_set_helptext(this.__wbg_ptr, ptr0);
    }
    get helptitle() {
      const ret = wasm.staticcard_get_helptitle(this.__wbg_ptr);
      return StaticTranslatableString.__wrap(ret);
    }
    get sortorder() {
      const ret = wasm.staticcard_get_sortorder(this.__wbg_ptr);
      return ret;
    }
    set helptitle(value) {
      _assertClass(value, StaticTranslatableString);
      var ptr0 = value.__destroy_into_raw();
      wasm.staticcard_set_helptitle(this.__wbg_ptr, ptr0);
    }
    set sortorder(value) {
      wasm.staticcard_set_sortorder(this.__wbg_ptr, value);
    }
    get constraints() {
      const ret = wasm.staticcard_get_constraints(this.__wbg_ptr);
      return ret;
    }
    get description() {
      const ret = wasm.staticcard_get_description(this.__wbg_ptr);
      return ret;
    }
    get helpenabled() {
      const ret = wasm.staticcard_get_helpenabled(this.__wbg_ptr);
      return ret;
    }
    get is_editable() {
      const ret = wasm.staticcard_get_is_editable(this.__wbg_ptr);
      return ret;
    }
    set constraints(value) {
      wasm.staticcard_set_constraints(this.__wbg_ptr, value);
    }
    set description(value) {
      let ptr0 = 0;
      if (!isLikeNone(value)) {
        _assertClass(value, StaticTranslatableString);
        ptr0 = value.__destroy_into_raw();
      }
      wasm.staticcard_set_description(this.__wbg_ptr, ptr0);
    }
    set helpenabled(value) {
      wasm.staticcard_set_helpenabled(this.__wbg_ptr, value);
    }
    set is_editable(value) {
      wasm.staticcard_set_is_editable(this.__wbg_ptr, value);
    }
    get component_id() {
      const ret = wasm.staticcard_get_component_id(this.__wbg_ptr);
      return ret;
    }
    get instructions() {
      const ret = wasm.staticcard_get_instructions(this.__wbg_ptr);
      return StaticTranslatableString.__wrap(ret);
    }
    get nodegroup_id() {
      const ret = wasm.staticcard_get_nodegroup_id(this.__wbg_ptr);
      return ret;
    }
    set component_id(value) {
      wasm.staticcard_set_component_id(this.__wbg_ptr, value);
    }
    set instructions(value) {
      _assertClass(value, StaticTranslatableString);
      var ptr0 = value.__destroy_into_raw();
      wasm.staticcard_set_instructions(this.__wbg_ptr, ptr0);
    }
    set nodegroup_id(value) {
      wasm.staticcard_set_nodegroup_id(this.__wbg_ptr, value);
    }
    constructor(json_data) {
      const ret = wasm.staticcard_new(json_data);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      StaticCardFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    toJSON() {
      const ret = wasm.staticcard_toJSON(this.__wbg_ptr);
      return ret;
    }
    get name() {
      const ret = wasm.staticcard_get_name(this.__wbg_ptr);
      return StaticTranslatableString.__wrap(ret);
    }
    set name(value) {
      _assertClass(value, StaticTranslatableString);
      var ptr0 = value.__destroy_into_raw();
      wasm.staticcard_set_name(this.__wbg_ptr, ptr0);
    }
  }
  if (Symbol.dispose) StaticCard.prototype[Symbol.dispose] = StaticCard.prototype.free;
  const StaticCardsXNodesXWidgetsFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_staticcardsxnodesxwidgets_free(ptr >>> 0, 1));
  class StaticCardsXNodesXWidgets {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(StaticCardsXNodesXWidgets.prototype);
      obj.__wbg_ptr = ptr;
      StaticCardsXNodesXWidgetsFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      StaticCardsXNodesXWidgetsFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_staticcardsxnodesxwidgets_free(ptr, 0);
    }
    get config() {
      const ret = wasm.staticcardsxnodesxwidgets_get_config(this.__wbg_ptr);
      return ret;
    }
    set config(value) {
      wasm.staticcardsxnodesxwidgets_set_config(this.__wbg_ptr, value);
    }
    get card_id() {
      const ret = wasm.staticcardsxnodesxwidgets_get_card_id(this.__wbg_ptr);
      return ret;
    }
    get node_id() {
      const ret = wasm.staticcardsxnodesxwidgets_get_node_id(this.__wbg_ptr);
      return ret;
    }
    get visible() {
      const ret = wasm.staticcardsxnodesxwidgets_get_visible(this.__wbg_ptr);
      return ret;
    }
    set card_id(value) {
      wasm.staticcardsxnodesxwidgets_set_card_id(this.__wbg_ptr, value);
    }
    set node_id(value) {
      wasm.staticcardsxnodesxwidgets_set_node_id(this.__wbg_ptr, value);
    }
    set visible(value) {
      wasm.staticcardsxnodesxwidgets_set_visible(this.__wbg_ptr, value);
    }
    get sortorder() {
      const ret = wasm.staticcardsxnodesxwidgets_get_sortorder(this.__wbg_ptr);
      return ret;
    }
    get widget_id() {
      const ret = wasm.staticcardsxnodesxwidgets_get_widget_id(this.__wbg_ptr);
      return ret;
    }
    set sortorder(value) {
      wasm.staticcardsxnodesxwidgets_set_sortorder(this.__wbg_ptr, value);
    }
    set widget_id(value) {
      wasm.staticcardsxnodesxwidgets_set_widget_id(this.__wbg_ptr, value);
    }
    constructor(json_data) {
      const ret = wasm.staticcardsxnodesxwidgets_new(json_data);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      StaticCardsXNodesXWidgetsFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    get id() {
      const ret = wasm.staticcardsxnodesxwidgets_get_id(this.__wbg_ptr);
      return ret;
    }
    set id(value) {
      wasm.staticcardsxnodesxwidgets_set_id(this.__wbg_ptr, value);
    }
    toJSON() {
      const ret = wasm.staticcardsxnodesxwidgets_toJSON(this.__wbg_ptr);
      return ret;
    }
    get label() {
      const ret = wasm.staticcardsxnodesxwidgets_get_label(this.__wbg_ptr);
      return StaticTranslatableString.__wrap(ret);
    }
    set label(value) {
      _assertClass(value, StaticTranslatableString);
      var ptr0 = value.__destroy_into_raw();
      wasm.staticcardsxnodesxwidgets_set_label(this.__wbg_ptr, ptr0);
    }
  }
  if (Symbol.dispose) StaticCardsXNodesXWidgets.prototype[Symbol.dispose] = StaticCardsXNodesXWidgets.prototype.free;
  const StaticConstraintFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_staticconstraint_free(ptr >>> 0, 1));
  class StaticConstraint {
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      StaticConstraintFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_staticconstraint_free(ptr, 0);
    }
    get card_id() {
      const ret = wasm.staticconstraint_get_card_id(this.__wbg_ptr);
      return ret;
    }
    set card_id(value) {
      wasm.staticconstraint_set_card_id(this.__wbg_ptr, value);
    }
    get constraintid() {
      const ret = wasm.staticconstraint_get_constraintid(this.__wbg_ptr);
      return ret;
    }
    set constraintid(value) {
      wasm.staticconstraint_set_constraintid(this.__wbg_ptr, value);
    }
    get uniquetoallinstances() {
      const ret = wasm.staticconstraint_get_uniquetoallinstances(this.__wbg_ptr);
      return ret;
    }
    set uniquetoallinstances(value) {
      wasm.staticconstraint_set_uniquetoallinstances(this.__wbg_ptr, value);
    }
    constructor(json_data) {
      const ret = wasm.staticconstraint_new(json_data);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      StaticConstraintFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    toJSON() {
      const ret = wasm.staticconstraint_toJSON(this.__wbg_ptr);
      return ret;
    }
    get nodes() {
      const ret = wasm.staticconstraint_get_nodes(this.__wbg_ptr);
      return ret;
    }
    set nodes(value) {
      wasm.staticconstraint_set_nodes(this.__wbg_ptr, value);
    }
  }
  if (Symbol.dispose) StaticConstraint.prototype[Symbol.dispose] = StaticConstraint.prototype.free;
  const StaticEdgeFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_staticedge_free(ptr >>> 0, 1));
  class StaticEdge {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(StaticEdge.prototype);
      obj.__wbg_ptr = ptr;
      StaticEdgeFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      StaticEdgeFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_staticedge_free(ptr, 0);
    }
    get edgeid() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.staticedge_get_edgeid(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    get graph_id() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.staticedge_get_graph_id(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    get description() {
      const ret = wasm.staticedge_get_description(this.__wbg_ptr);
      return ret;
    }
    get rangenode_id() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.staticedge_get_rangenode_id(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    get domainnode_id() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.staticedge_get_domainnode_id(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    get ontologyproperty() {
      const ret = wasm.staticedge_get_ontologyproperty(this.__wbg_ptr);
      return ret;
    }
    constructor(json_data) {
      const ret = wasm.staticedge_new(json_data);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      StaticEdgeFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    copy() {
      const ret = wasm.staticedge_copy(this.__wbg_ptr);
      return StaticEdge.__wrap(ret);
    }
    toJSON() {
      const ret = wasm.staticedge_toJSON(this.__wbg_ptr);
      return ret;
    }
    get name() {
      const ret = wasm.staticedge_get_name(this.__wbg_ptr);
      return ret;
    }
  }
  if (Symbol.dispose) StaticEdge.prototype[Symbol.dispose] = StaticEdge.prototype.free;
  const StaticFunctionsXGraphsFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_staticfunctionsxgraphs_free(ptr >>> 0, 1));
  class StaticFunctionsXGraphs {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(StaticFunctionsXGraphs.prototype);
      obj.__wbg_ptr = ptr;
      StaticFunctionsXGraphsFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      StaticFunctionsXGraphsFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_staticfunctionsxgraphs_free(ptr, 0);
    }
    get config() {
      const ret = wasm.staticfunctionsxgraphs_get_config(this.__wbg_ptr);
      return ret;
    }
    set config(value) {
      wasm.staticfunctionsxgraphs_set_config(this.__wbg_ptr, value);
    }
    get graph_id() {
      const ret = wasm.staticfunctionsxgraphs_get_graph_id(this.__wbg_ptr);
      return ret;
    }
    set graph_id(value) {
      wasm.staticfunctionsxgraphs_set_graph_id(this.__wbg_ptr, value);
    }
    get function_id() {
      const ret = wasm.staticfunctionsxgraphs_get_function_id(this.__wbg_ptr);
      return ret;
    }
    set function_id(value) {
      wasm.staticfunctionsxgraphs_set_function_id(this.__wbg_ptr, value);
    }
    constructor(json_data) {
      const ret = wasm.staticfunctionsxgraphs_new(json_data);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      StaticFunctionsXGraphsFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    copy() {
      const ret = wasm.staticfunctionsxgraphs_copy(this.__wbg_ptr);
      return StaticFunctionsXGraphs.__wrap(ret);
    }
    get id() {
      const ret = wasm.staticfunctionsxgraphs_get_id(this.__wbg_ptr);
      return ret;
    }
    set id(value) {
      wasm.staticfunctionsxgraphs_set_id(this.__wbg_ptr, value);
    }
    toJSON() {
      const ret = wasm.staticfunctionsxgraphs_toJSON(this.__wbg_ptr);
      return ret;
    }
  }
  if (Symbol.dispose) StaticFunctionsXGraphs.prototype[Symbol.dispose] = StaticFunctionsXGraphs.prototype.free;
  const StaticGraphMetaFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_staticgraphmeta_free(ptr >>> 0, 1));
  class StaticGraphMeta {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(StaticGraphMeta.prototype);
      obj.__wbg_ptr = ptr;
      StaticGraphMetaFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      StaticGraphMetaFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_staticgraphmeta_free(ptr, 0);
    }
    getAuthor() {
      const ret = wasm.staticgraphmeta_getAuthor(this.__wbg_ptr);
      return ret;
    }
    setAuthor(value) {
      var ptr0 = isLikeNone(value) ? 0 : passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      wasm.staticgraphmeta_setAuthor(this.__wbg_ptr, ptr0, len0);
    }
    get graphid() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.staticgraphmeta_get_graphid(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    getVersion() {
      const ret = wasm.staticgraphmeta_getVersion(this.__wbg_ptr);
      return ret;
    }
    set graphid(value) {
      const ptr0 = passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      wasm.staticgraphmeta_set_graphid(this.__wbg_ptr, ptr0, len0);
    }
    setVersion(value) {
      var ptr0 = isLikeNone(value) ? 0 : passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      wasm.staticgraphmeta_setVersion(this.__wbg_ptr, ptr0, len0);
    }
    get subtitle() {
      const ret = wasm.staticgraphmeta_get_subtitle(this.__wbg_ptr);
      return ret;
    }
    set subtitle(value) {
      let ptr0 = 0;
      if (!isLikeNone(value)) {
        _assertClass(value, StaticTranslatableString);
        ptr0 = value.__destroy_into_raw();
      }
      wasm.staticgraphmeta_set_subtitle(this.__wbg_ptr, ptr0);
    }
    getIconClass() {
      const ret = wasm.staticgraphmeta_getIconClass(this.__wbg_ptr);
      return ret;
    }
    setIconClass(value) {
      var ptr0 = isLikeNone(value) ? 0 : passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      wasm.staticgraphmeta_setIconClass(this.__wbg_ptr, ptr0, len0);
    }
    getIsResource() {
      const ret = wasm.staticgraphmeta_getIsResource(this.__wbg_ptr);
      return ret;
    }
    getNodeGroups() {
      const ret = wasm.staticgraphmeta_getNodeGroups(this.__wbg_ptr);
      return ret;
    }
    setIsResource(value) {
      wasm.staticgraphmeta_setIsResource(this.__wbg_ptr, isLikeNone(value) ? 16777215 : value ? 1 : 0);
    }
    setNodeGroups(value) {
      wasm.staticgraphmeta_setNodeGroups(this.__wbg_ptr, isLikeNone(value) ? 4294967297 : value >>> 0);
    }
    get description() {
      const ret = wasm.staticgraphmeta_get_description(this.__wbg_ptr);
      return ret;
    }
    getIsEditable() {
      const ret = wasm.staticgraphmeta_getIsEditable(this.__wbg_ptr);
      return ret;
    }
    getOntologyId() {
      const ret = wasm.staticgraphmeta_getOntologyId(this.__wbg_ptr);
      return ret;
    }
    getPublication() {
      const ret = wasm.staticgraphmeta_getPublication(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    set description(value) {
      let ptr0 = 0;
      if (!isLikeNone(value)) {
        _assertClass(value, StaticTranslatableString);
        ptr0 = value.__destroy_into_raw();
      }
      wasm.staticgraphmeta_set_description(this.__wbg_ptr, ptr0);
    }
    setIsEditable(value) {
      wasm.staticgraphmeta_setIsEditable(this.__wbg_ptr, isLikeNone(value) ? 16777215 : value ? 1 : 0);
    }
    setOntologyId(value) {
      wasm.staticgraphmeta_setOntologyId(this.__wbg_ptr, value);
    }
    setPublication(value) {
      const ret = wasm.staticgraphmeta_setPublication(this.__wbg_ptr, value);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    getJsonLdContext() {
      const ret = wasm.staticgraphmeta_getJsonLdContext(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    setJsonLdContext(value) {
      const ret = wasm.staticgraphmeta_setJsonLdContext(this.__wbg_ptr, value);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    get author() {
      const ret = wasm.staticgraphmeta_get_author_property(this.__wbg_ptr);
      return ret;
    }
    get isresource() {
      const ret = wasm.staticgraphmeta_get_isresource_property(this.__wbg_ptr);
      return ret;
    }
    getCardsXNodesXWidgets() {
      const ret = wasm.staticgraphmeta_getCardsXNodesXWidgets(this.__wbg_ptr);
      return ret;
    }
    setCardsXNodesXWidgets(value) {
      wasm.staticgraphmeta_setCardsXNodesXWidgets(this.__wbg_ptr, isLikeNone(value) ? 4294967297 : value >>> 0);
    }
    getRelatableResourceModelIds() {
      const ret = wasm.staticgraphmeta_getRelatableResourceModelIds(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    setRelatableResourceModelIds(value) {
      const ret = wasm.staticgraphmeta_setRelatableResourceModelIds(this.__wbg_ptr, value);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    getResource2ResourceConstraints() {
      const ret = wasm.staticgraphmeta_getResource2ResourceConstraints(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    setResource2ResourceConstraints(value) {
      const ret = wasm.staticgraphmeta_setResource2ResourceConstraints(this.__wbg_ptr, value);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    constructor(json_data) {
      const ret = wasm.staticgraphmeta_new(json_data);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      StaticGraphMetaFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    toJSON() {
      const ret = wasm.staticgraphmeta_toJSON(this.__wbg_ptr);
      return ret;
    }
    get name() {
      const ret = wasm.staticgraphmeta_get_name(this.__wbg_ptr);
      return ret;
    }
    getRoot() {
      const ret = wasm.staticgraphmeta_getRoot(this.__wbg_ptr);
      return ret;
    }
    get slug() {
      const ret = wasm.staticgraphmeta_get_slug(this.__wbg_ptr);
      return ret;
    }
    set name(value) {
      let ptr0 = 0;
      if (!isLikeNone(value)) {
        _assertClass(value, StaticTranslatableString);
        ptr0 = value.__destroy_into_raw();
      }
      wasm.staticgraphmeta_set_name(this.__wbg_ptr, ptr0);
    }
    setRoot(value) {
      let ptr0 = 0;
      if (!isLikeNone(value)) {
        _assertClass(value, StaticNode);
        ptr0 = value.__destroy_into_raw();
      }
      wasm.staticgraphmeta_setRoot(this.__wbg_ptr, ptr0);
    }
    set slug(value) {
      var ptr0 = isLikeNone(value) ? 0 : passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      wasm.staticgraphmeta_set_slug(this.__wbg_ptr, ptr0, len0);
    }
    getCards() {
      const ret = wasm.staticgraphmeta_getCards(this.__wbg_ptr);
      return ret;
    }
    getColor() {
      const ret = wasm.staticgraphmeta_getColor(this.__wbg_ptr);
      return ret;
    }
    getEdges() {
      const ret = wasm.staticgraphmeta_getEdges(this.__wbg_ptr);
      return ret;
    }
    getNodes() {
      const ret = wasm.staticgraphmeta_getNodes(this.__wbg_ptr);
      return ret;
    }
    setCards(value) {
      wasm.staticgraphmeta_setCards(this.__wbg_ptr, isLikeNone(value) ? 4294967297 : value >>> 0);
    }
    setColor(value) {
      var ptr0 = isLikeNone(value) ? 0 : passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      wasm.staticgraphmeta_setColor(this.__wbg_ptr, ptr0, len0);
    }
    setEdges(value) {
      wasm.staticgraphmeta_setEdges(this.__wbg_ptr, isLikeNone(value) ? 4294967297 : value >>> 0);
    }
    setNodes(value) {
      wasm.staticgraphmeta_setNodes(this.__wbg_ptr, isLikeNone(value) ? 4294967297 : value >>> 0);
    }
  }
  if (Symbol.dispose) StaticGraphMeta.prototype[Symbol.dispose] = StaticGraphMeta.prototype.free;
  const StaticNodeFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_staticnode_free(ptr >>> 0, 1));
  class StaticNode {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(StaticNode.prototype);
      obj.__wbg_ptr = ptr;
      StaticNodeFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      StaticNodeFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_staticnode_free(ptr, 0);
    }
    getConfig() {
      const ret = wasm.staticnode_getConfig(this.__wbg_ptr);
      return ret;
    }
    get nodeid() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.staticnode_get_nodeid(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    setConfig(value) {
      wasm.staticnode_setConfig(this.__wbg_ptr, value);
    }
    set nodeid(value) {
      const ptr0 = passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      wasm.staticnode_set_nodeid(this.__wbg_ptr, ptr0, len0);
    }
    get datatype() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.staticnode_get_datatype(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    get graph_id() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.staticnode_get_graph_id(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    set datatype(value) {
      const ptr0 = passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      wasm.staticnode_set_datatype(this.__wbg_ptr, ptr0, len0);
    }
    set graph_id(value) {
      const ptr0 = passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      wasm.staticnode_set_graph_id(this.__wbg_ptr, ptr0, len0);
    }
    get fieldname() {
      const ret = wasm.staticnode_get_fieldname(this.__wbg_ptr);
      return ret;
    }
    get istopnode() {
      const ret = wasm.staticnode_get_istopnode(this.__wbg_ptr);
      return ret !== 0;
    }
    get sortorder() {
      const ret = wasm.staticnode_get_sortorder(this.__wbg_ptr);
      return ret;
    }
    set fieldname(value) {
      var ptr0 = isLikeNone(value) ? 0 : passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      wasm.staticnode_set_fieldname(this.__wbg_ptr, ptr0, len0);
    }
    set istopnode(value) {
      wasm.staticnode_set_istopnode(this.__wbg_ptr, value);
    }
    set sortorder(value) {
      wasm.staticnode_set_sortorder(this.__wbg_ptr, isLikeNone(value) ? 4294967297 : value >> 0);
    }
    static compare(node_a, node_b) {
      let deferred2_0;
      let deferred2_1;
      try {
        const ret = wasm.staticnode_compare(node_a, node_b);
        var ptr1 = ret[0];
        var len1 = ret[1];
        if (ret[3]) {
          ptr1 = 0;
          len1 = 0;
          throw takeFromExternrefTable0(ret[2]);
        }
        deferred2_0 = ptr1;
        deferred2_1 = len1;
        return getStringFromWasm0(ptr1, len1);
      } finally {
        wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
      }
    }
    get exportable() {
      const ret = wasm.staticnode_get_exportable(this.__wbg_ptr);
      return ret !== 0;
    }
    get isrequired() {
      const ret = wasm.staticnode_get_isrequired(this.__wbg_ptr);
      return ret !== 0;
    }
    set exportable(value) {
      wasm.staticnode_set_exportable(this.__wbg_ptr, value);
    }
    set isrequired(value) {
      wasm.staticnode_set_isrequired(this.__wbg_ptr, value);
    }
    get description() {
      const ret = wasm.staticnode_get_description(this.__wbg_ptr);
      return ret;
    }
    set description(value) {
      let ptr0 = 0;
      if (!isLikeNone(value)) {
        _assertClass(value, StaticTranslatableString);
        ptr0 = value.__destroy_into_raw();
      }
      wasm.staticnode_set_description(this.__wbg_ptr, ptr0);
    }
    get is_collector() {
      const ret = wasm.staticnode_get_is_collector(this.__wbg_ptr);
      return ret !== 0;
    }
    get issearchable() {
      const ret = wasm.staticnode_get_issearchable(this.__wbg_ptr);
      return ret !== 0;
    }
    get nodegroup_id() {
      const ret = wasm.staticnode_get_nodegroup_id(this.__wbg_ptr);
      return ret;
    }
    set is_collector(value) {
      wasm.staticnode_set_is_collector(this.__wbg_ptr, value);
    }
    set issearchable(value) {
      wasm.staticnode_set_issearchable(this.__wbg_ptr, value);
    }
    set nodegroup_id(value) {
      var ptr0 = isLikeNone(value) ? 0 : passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      wasm.staticnode_set_nodegroup_id(this.__wbg_ptr, ptr0, len0);
    }
    get ontologyclass() {
      const ret = wasm.staticnode_get_ontologyclass(this.__wbg_ptr);
      return ret;
    }
    set ontologyclass(value) {
      wasm.staticnode_set_ontologyclass(this.__wbg_ptr, value);
    }
    get hascustomalias() {
      const ret = wasm.staticnode_get_hascustomalias(this.__wbg_ptr);
      return ret !== 0;
    }
    get parentproperty() {
      const ret = wasm.staticnode_get_parentproperty(this.__wbg_ptr);
      return ret;
    }
    set hascustomalias(value) {
      wasm.staticnode_set_hascustomalias(this.__wbg_ptr, value);
    }
    set parentproperty(value) {
      var ptr0 = isLikeNone(value) ? 0 : passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      wasm.staticnode_set_parentproperty(this.__wbg_ptr, ptr0, len0);
    }
    get config() {
      const ret = wasm.staticnode_get_config_property(this.__wbg_ptr);
      return ret;
    }
    set config(value) {
      wasm.staticnode_set_config_property(this.__wbg_ptr, value);
    }
    get sourcebranchpublication_id() {
      const ret = wasm.staticnode_get_sourcebranchpublication_id(this.__wbg_ptr);
      return ret;
    }
    set sourcebranchpublication_id(value) {
      var ptr0 = isLikeNone(value) ? 0 : passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      wasm.staticnode_set_sourcebranchpublication_id(this.__wbg_ptr, ptr0, len0);
    }
    constructor(json_data) {
      const ret = wasm.staticnode_new(json_data);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      StaticNodeFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    copy() {
      const ret = wasm.staticnode_copy(this.__wbg_ptr);
      return StaticNode.__wrap(ret);
    }
    toJSON() {
      const ret = wasm.staticnode_toJSON(this.__wbg_ptr);
      return ret;
    }
    get name() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.staticnode_get_name(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    set name(value) {
      const ptr0 = passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      wasm.staticnode_set_name(this.__wbg_ptr, ptr0, len0);
    }
    get alias() {
      const ret = wasm.staticnode_get_alias(this.__wbg_ptr);
      return ret;
    }
    set alias(value) {
      var ptr0 = isLikeNone(value) ? 0 : passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      wasm.staticnode_set_alias(this.__wbg_ptr, ptr0, len0);
    }
  }
  if (Symbol.dispose) StaticNode.prototype[Symbol.dispose] = StaticNode.prototype.free;
  const StaticNodegroupFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_staticnodegroup_free(ptr >>> 0, 1));
  class StaticNodegroup {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(StaticNodegroup.prototype);
      obj.__wbg_ptr = ptr;
      StaticNodegroupFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      StaticNodegroupFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_staticnodegroup_free(ptr, 0);
    }
    get cardinality() {
      const ret = wasm.staticnodegroup_get_cardinality(this.__wbg_ptr);
      return ret;
    }
    get nodegroupid() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.staticnodegroup_get_nodegroupid(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    set cardinality(value) {
      var ptr0 = isLikeNone(value) ? 0 : passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      wasm.staticnodegroup_set_cardinality(this.__wbg_ptr, ptr0, len0);
    }
    set nodegroupid(value) {
      const ptr0 = passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      wasm.staticnodegroup_set_nodegroupid(this.__wbg_ptr, ptr0, len0);
    }
    get legacygroupid() {
      const ret = wasm.staticnodegroup_get_legacygroupid(this.__wbg_ptr);
      return ret;
    }
    get parentnodegroup_id() {
      const ret = wasm.staticnodegroup_get_parentnodegroup_id(this.__wbg_ptr);
      return ret;
    }
    set parentnodegroup_id(value) {
      var ptr0 = isLikeNone(value) ? 0 : passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      wasm.staticnodegroup_set_parentnodegroup_id(this.__wbg_ptr, ptr0, len0);
    }
    constructor(json_data) {
      const ret = wasm.staticnodegroup_new(json_data);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      StaticNodegroupFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    copy() {
      const ret = wasm.staticnodegroup_copy(this.__wbg_ptr);
      return StaticNodegroup.__wrap(ret);
    }
    toJSON() {
      const ret = wasm.staticnodegroup_toJSON(this.__wbg_ptr);
      return ret;
    }
  }
  if (Symbol.dispose) StaticNodegroup.prototype[Symbol.dispose] = StaticNodegroup.prototype.free;
  const StaticPublicationFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_staticpublication_free(ptr >>> 0, 1));
  class StaticPublication {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(StaticPublication.prototype);
      obj.__wbg_ptr = ptr;
      StaticPublicationFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      StaticPublicationFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_staticpublication_free(ptr, 0);
    }
    get graph_id() {
      const ret = wasm.staticpublication_get_graph_id(this.__wbg_ptr);
      return ret;
    }
    set graph_id(value) {
      wasm.staticpublication_set_graph_id(this.__wbg_ptr, value);
    }
    get publicationid() {
      const ret = wasm.staticpublication_get_publicationid(this.__wbg_ptr);
      return ret;
    }
    set publicationid(value) {
      wasm.staticpublication_set_publicationid(this.__wbg_ptr, value);
    }
    get published_time() {
      const ret = wasm.staticpublication_get_published_time(this.__wbg_ptr);
      return ret;
    }
    set published_time(value) {
      wasm.staticpublication_set_published_time(this.__wbg_ptr, value);
    }
    constructor(json_data) {
      const ret = wasm.staticpublication_new(json_data);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      StaticPublicationFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    copy() {
      const ret = wasm.staticpublication_copy(this.__wbg_ptr);
      return StaticPublication.__wrap(ret);
    }
    toJSON() {
      const ret = wasm.staticpublication_toJSON(this.__wbg_ptr);
      return ret;
    }
    get notes() {
      const ret = wasm.staticpublication_get_notes(this.__wbg_ptr);
      return ret;
    }
    set notes(value) {
      var ptr0 = isLikeNone(value) ? 0 : passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      wasm.staticpublication_set_notes(this.__wbg_ptr, ptr0, len0);
    }
  }
  if (Symbol.dispose) StaticPublication.prototype[Symbol.dispose] = StaticPublication.prototype.free;
  const StaticResourceMetadataFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_staticresourcemetadata_free(ptr >>> 0, 1));
  class StaticResourceMetadata {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(StaticResourceMetadata.prototype);
      obj.__wbg_ptr = ptr;
      StaticResourceMetadataFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      StaticResourceMetadataFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_staticresourcemetadata_free(ptr, 0);
    }
    get descriptors() {
      const ret = wasm.staticresourcemetadata_descriptors(this.__wbg_ptr);
      return ret;
    }
    get graph_id() {
      const ret = wasm.staticresourcemetadata_get_graph_id(this.__wbg_ptr);
      return ret;
    }
    get legacyid() {
      const ret = wasm.staticresourcemetadata_get_legacyid(this.__wbg_ptr);
      return ret;
    }
    get createdtime() {
      const ret = wasm.staticresourcemetadata_get_createdtime(this.__wbg_ptr);
      return ret;
    }
    get lastmodified() {
      const ret = wasm.staticresourcemetadata_get_lastmodified(this.__wbg_ptr);
      return ret;
    }
    get publication_id() {
      const ret = wasm.staticresourcemetadata_get_publication_id(this.__wbg_ptr);
      return ret;
    }
    get principaluser_id() {
      const ret = wasm.staticresourcemetadata_get_principaluser_id(this.__wbg_ptr);
      return ret;
    }
    get resourceinstanceid() {
      const ret = wasm.staticresourcemetadata_get_resourceinstanceid(this.__wbg_ptr);
      return ret;
    }
    get graph_publication_id() {
      const ret = wasm.staticresourcemetadata_get_graph_publication_id(this.__wbg_ptr);
      return ret;
    }
    constructor(json_data) {
      const ret = wasm.staticresourcemetadata_new(json_data);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      StaticResourceMetadataFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    copy() {
      const ret = wasm.staticresourcemetadata_copy(this.__wbg_ptr);
      return StaticResourceMetadata.__wrap(ret);
    }
    toJSON() {
      const ret = wasm.staticresourcemetadata_toJSON(this.__wbg_ptr);
      return ret;
    }
    get name() {
      const ret = wasm.staticresourcemetadata_get_name(this.__wbg_ptr);
      return ret;
    }
  }
  if (Symbol.dispose) StaticResourceMetadata.prototype[Symbol.dispose] = StaticResourceMetadata.prototype.free;
  const StaticResourceReferenceFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_staticresourcereference_free(ptr >>> 0, 1));
  class StaticResourceReference {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(StaticResourceReference.prototype);
      obj.__wbg_ptr = ptr;
      StaticResourceReferenceFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      StaticResourceReferenceFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_staticresourcereference_free(ptr, 0);
    }
    get graph_id() {
      const ret = wasm.staticresourcereference_get_graph_id(this.__wbg_ptr);
      return ret;
    }
    get type() {
      const ret = wasm.staticresourcereference_resource_type(this.__wbg_ptr);
      return ret;
    }
    constructor(data) {
      const ret = wasm.staticresourcereference_new(data);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      StaticResourceReferenceFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    copy() {
      const ret = wasm.staticresourcereference_copy(this.__wbg_ptr);
      return StaticResourceReference.__wrap(ret);
    }
    get meta() {
      const ret = wasm.staticresourcereference_meta(this.__wbg_ptr);
      return ret;
    }
    get root() {
      const ret = wasm.staticresourcereference_root(this.__wbg_ptr);
      return ret;
    }
    get title() {
      const ret = wasm.staticresourcereference_title(this.__wbg_ptr);
      return ret;
    }
    get id() {
      const ret = wasm.staticresourcereference_get_id(this.__wbg_ptr);
      return ret;
    }
    toJSON() {
      const ret = wasm.staticresourcereference_toJSON(this.__wbg_ptr);
      return ret;
    }
  }
  if (Symbol.dispose) StaticResourceReference.prototype[Symbol.dispose] = StaticResourceReference.prototype.free;
  const StaticResourceSummaryFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_staticresourcesummary_free(ptr >>> 0, 1));
  class StaticResourceSummary {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(StaticResourceSummary.prototype);
      obj.__wbg_ptr = ptr;
      StaticResourceSummaryFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      StaticResourceSummaryFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_staticresourcesummary_free(ptr, 0);
    }
    get descriptors() {
      const ret = wasm.staticresourcesummary_descriptors(this.__wbg_ptr);
      return ret;
    }
    toMetadata() {
      const ret = wasm.staticresourcesummary_toMetadata(this.__wbg_ptr);
      return StaticResourceMetadata.__wrap(ret);
    }
    get graph_id() {
      const ret = wasm.staticresourcesummary_get_graph_id(this.__wbg_ptr);
      return ret;
    }
    static fromResource(resource) {
      _assertClass(resource, ResourceHandle);
      const ret = wasm.staticresourcesummary_fromResource(resource.__wbg_ptr);
      return StaticResourceSummary.__wrap(ret);
    }
    static fromJsonString(json_str) {
      const ptr0 = passStringToWasm0(json_str, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.staticresourcesummary_fromJsonString(ptr0, len0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return StaticResourceSummary.__wrap(ret[0]);
    }
    get resourceinstanceid() {
      const ret = wasm.staticresourcesummary_get_resourceinstanceid(this.__wbg_ptr);
      return ret;
    }
    constructor(data) {
      const ret = wasm.staticresourcesummary_new(data);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      StaticResourceSummaryFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    static summariesFromBusinessDataJsonString(json_str) {
      const ptr0 = passStringToWasm0(json_str, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.staticresourcesummary_summariesFromBusinessDataJsonString(ptr0, len0);
      if (ret[3]) {
        throw takeFromExternrefTable0(ret[2]);
      }
      var v2 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
      wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
      return v2;
    }
    copy() {
      const ret = wasm.staticresourcesummary_copy(this.__wbg_ptr);
      return StaticResourceSummary.__wrap(ret);
    }
    toJSON() {
      const ret = wasm.staticresourcesummary_toJSON(this.__wbg_ptr);
      return ret;
    }
    get name() {
      const ret = wasm.staticresourcesummary_get_name(this.__wbg_ptr);
      return ret;
    }
    get metadata() {
      const ret = wasm.staticresourcesummary_metadata(this.__wbg_ptr);
      return ret;
    }
  }
  if (Symbol.dispose) StaticResourceSummary.prototype[Symbol.dispose] = StaticResourceSummary.prototype.free;
  const StaticTranslatableStringFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_statictranslatablestring_free(ptr >>> 0, 1));
  class StaticTranslatableString {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(StaticTranslatableString.prototype);
      obj.__wbg_ptr = ptr;
      StaticTranslatableStringFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      StaticTranslatableStringFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_statictranslatablestring_free(ptr, 0);
    }
    toString() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.statictranslatablestring_toString(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    get translations() {
      const ret = wasm.statictranslatablestring_get_translations(this.__wbg_ptr);
      return ret;
    }
    constructor(value, lang) {
      var ptr0 = isLikeNone(lang) ? 0 : passStringToWasm0(lang, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      const ret = wasm.statictranslatablestring_new(value, ptr0, len0);
      this.__wbg_ptr = ret >>> 0;
      StaticTranslatableStringFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    copy() {
      const ret = wasm.statictranslatablestring_copy(this.__wbg_ptr);
      return StaticTranslatableString.__wrap(ret);
    }
    toJSON() {
      const ret = wasm.statictranslatablestring_toJSON(this.__wbg_ptr);
      return ret;
    }
    get lang() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.statictranslatablestring_get_lang(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
  }
  if (Symbol.dispose) StaticTranslatableString.prototype[Symbol.dispose] = StaticTranslatableString.prototype.free;
  const TileHandleFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_tilehandle_free(ptr >>> 0, 1));
  class TileHandle {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(TileHandle.prototype);
      obj.__wbg_ptr = ptr;
      TileHandleFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    static __unwrap(jsValue) {
      if (!(jsValue instanceof TileHandle)) {
        return 0;
      }
      return jsValue.__destroy_into_raw();
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      TileHandleFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_tilehandle_free(ptr, 0);
    }
    get tileid() {
      const ret = wasm.tilehandle_get_tileid(this.__wbg_ptr);
      return ret;
    }
    set tileid(value) {
      wasm.tilehandle_set_tileid(this.__wbg_ptr, value);
    }
    get sortorder() {
      const ret = wasm.tilehandle_get_sortorder(this.__wbg_ptr);
      return ret;
    }
    set sortorder(value) {
      wasm.tilehandle_set_sortorder(this.__wbg_ptr, value);
    }
    setDataEntry(key, value) {
      const ptr0 = passStringToWasm0(key, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.tilehandle_setDataEntry(this.__wbg_ptr, ptr0, len0, value);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    get nodegroup_id() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.tilehandle_get_nodegroup_id(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    set nodegroup_id(value) {
      const ptr0 = passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      wasm.tilehandle_set_nodegroup_id(this.__wbg_ptr, ptr0, len0);
    }
    deleteDataEntry(key) {
      const ptr0 = passStringToWasm0(key, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.tilehandle_deleteDataEntry(this.__wbg_ptr, ptr0, len0);
      return ret !== 0;
    }
    get parenttile_id() {
      const ret = wasm.tilehandle_get_parenttile_id(this.__wbg_ptr);
      return ret;
    }
    set parenttile_id(value) {
      wasm.tilehandle_set_parenttile_id(this.__wbg_ptr, value);
    }
    get provisionaledits() {
      const ret = wasm.tilehandle_get_provisionaledits(this.__wbg_ptr);
      return ret;
    }
    set provisionaledits(value) {
      wasm.tilehandle_set_provisionaledits(this.__wbg_ptr, value);
    }
    get resourceinstance_id() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.tilehandle_get_resourceinstance_id(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    set resourceinstance_id(value) {
      const ptr0 = passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      wasm.tilehandle_set_resourceinstance_id(this.__wbg_ptr, ptr0, len0);
    }
    constructor(json_data) {
      const ret = wasm.tilehandle_new(json_data);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      TileHandleFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    toJSON() {
      const ret = wasm.tilehandle_toJSON(this.__wbg_ptr);
      return ret;
    }
    get data() {
      const ret = wasm.tilehandle_get_data(this.__wbg_ptr);
      return ret;
    }
    set data(value) {
      wasm.tilehandle_set_data(this.__wbg_ptr, value);
    }
    ensureId() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.tilehandle_ensureId(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
  }
  if (Symbol.dispose) TileHandle.prototype[Symbol.dispose] = TileHandle.prototype.free;
  const WASMResourceInstanceWrapperFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_wasmresourceinstancewrapper_free(ptr >>> 0, 1));
  class WASMResourceInstanceWrapper {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(WASMResourceInstanceWrapper.prototype);
      obj.__wbg_ptr = ptr;
      WASMResourceInstanceWrapperFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      WASMResourceInstanceWrapperFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_wasmresourceinstancewrapper_free(ptr, 0);
    }
    applyEdits(ops) {
      const ret = wasm.wasmresourceinstancewrapper_applyEdits(this.__wbg_ptr, ops);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    valueCache(resource_registry, existing) {
      _assertClass(resource_registry, RegistryHandle);
      const ret = wasm.wasmresourceinstancewrapper_valueCache(this.__wbg_ptr, resource_registry.__wbg_ptr, existing);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    resolvePath(path) {
      const ptr0 = passStringToWasm0(path, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_resolvePath(this.__wbg_ptr, ptr0, len0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    tilesLoaded() {
      const ret = wasm.wasmresourceinstancewrapper_tilesLoaded(this.__wbg_ptr);
      return ret !== 0;
    }
    loadTiles(tiles, assume_tiles_comprehensive_for_nodegroup) {
      const ret = wasm.wasmresourceinstancewrapper_loadTiles(this.__wbg_ptr, tiles, isLikeNone(assume_tiles_comprehensive_for_nodegroup) ? 16777215 : assume_tiles_comprehensive_for_nodegroup ? 1 : 0);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    checkEditable(alias) {
      const ptr0 = passStringToWasm0(alias, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_checkEditable(this.__wbg_ptr, ptr0, len0);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    serializeCard(card_id, parent_tile_id, parent_nodegroup_id, max_depth) {
      const ptr0 = passStringToWasm0(card_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      var ptr1 = isLikeNone(parent_tile_id) ? 0 : passStringToWasm0(parent_tile_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len1 = WASM_VECTOR_LEN;
      var ptr2 = isLikeNone(parent_nodegroup_id) ? 0 : passStringToWasm0(parent_nodegroup_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len2 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_serializeCard(this.__wbg_ptr, ptr0, len0, ptr1, len1, ptr2, len2, isLikeNone(max_depth) ? 4294967297 : max_depth >>> 0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    appendTiles(tiles, assume_tiles_comprehensive_for_nodegroup) {
      const ret = wasm.wasmresourceinstancewrapper_appendTiles(this.__wbg_ptr, tiles, isLikeNone(assume_tiles_comprehensive_for_nodegroup) ? 16777215 : assume_tiles_comprehensive_for_nodegroup ? 1 : 0);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    getDescriptors(recompute) {
      const ret = wasm.wasmresourceinstancewrapper_getDescriptors(this.__wbg_ptr, isLikeNone(recompute) ? 16777215 : recompute ? 1 : 0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    getResourceId() {
      const ret = wasm.wasmresourceinstancewrapper_getResourceId(this.__wbg_ptr);
      return ret;
    }
    getRootPseudo() {
      const ret = wasm.wasmresourceinstancewrapper_getRootPseudo(this.__wbg_ptr);
      return ret;
    }
    getTileLoader() {
      const ret = wasm.wasmresourceinstancewrapper_getTileLoader(this.__wbg_ptr);
      return ret;
    }
    loadTilesWasm(tiles, assume_tiles_comprehensive_for_nodegroup) {
      const ptr0 = passArrayJsValueToWasm0(tiles, wasm.__wbindgen_malloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_loadTilesWasm(this.__wbg_ptr, ptr0, len0, isLikeNone(assume_tiles_comprehensive_for_nodegroup) ? 16777215 : assume_tiles_comprehensive_for_nodegroup ? 1 : 0);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    setTileLoader(loader) {
      wasm.wasmresourceinstancewrapper_setTileLoader(this.__wbg_ptr, loader);
    }
    toDisplayJson(rdm_cache, node_config_manager, language, resource_registry) {
      _assertClass(rdm_cache, WasmRdmCache);
      _assertClass(node_config_manager, WasmNodeConfigManager);
      var ptr0 = isLikeNone(language) ? 0 : passStringToWasm0(language, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      _assertClass(resource_registry, RegistryHandle);
      const ret = wasm.wasmresourceinstancewrapper_toDisplayJson(this.__wbg_ptr, rdm_cache.__wbg_ptr, node_config_manager.__wbg_ptr, ptr0, len0, resource_registry.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    exportTilesJson() {
      let deferred2_0;
      let deferred2_1;
      try {
        const ret = wasm.wasmresourceinstancewrapper_exportTilesJson(this.__wbg_ptr);
        var ptr1 = ret[0];
        var len1 = ret[1];
        if (ret[3]) {
          ptr1 = 0;
          len1 = 0;
          throw takeFromExternrefTable0(ret[2]);
        }
        deferred2_0 = ptr1;
        deferred2_1 = len1;
        return getStringFromWasm0(ptr1, len1);
      } finally {
        wasm.__wbindgen_free(deferred2_0, deferred2_1, 1);
      }
    }
    getCachedPseudo(alias) {
      const ptr0 = passStringToWasm0(alias, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_getCachedPseudo(this.__wbg_ptr, ptr0, len0);
      return ret;
    }
    makePseudoValue(alias, tile_id, is_permitted, is_single) {
      const ptr0 = passStringToWasm0(alias, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      var ptr1 = isLikeNone(tile_id) ? 0 : passStringToWasm0(tile_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len1 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_makePseudoValue(this.__wbg_ptr, ptr0, len0, ptr1, len1, is_permitted, is_single);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    getValuesAtPath(path, filter_tile_id) {
      const ptr0 = passStringToWasm0(path, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      var ptr1 = isLikeNone(filter_tile_id) ? 0 : passStringToWasm0(filter_tile_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len1 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_getValuesAtPath(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return PseudoList$1.__wrap(ret[0]);
    }
    isNodegroupLoaded(nodegroup_id) {
      const ptr0 = passStringToWasm0(nodegroup_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_isNodegroupLoaded(this.__wbg_ptr, ptr0, len0);
      return ret !== 0;
    }
    nodegroupsToFetch(nodegroup_id) {
      const ptr0 = passStringToWasm0(nodegroup_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_nodegroupsToFetch(this.__wbg_ptr, ptr0, len0);
      if (ret[3]) {
        throw takeFromExternrefTable0(ret[2]);
      }
      var v2 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
      wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
      return v2;
    }
    pruneResourceTiles() {
      const ret = wasm.wasmresourceinstancewrapper_pruneResourceTiles(this.__wbg_ptr);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    serializeRootCards(max_depth) {
      const ret = wasm.wasmresourceinstancewrapper_serializeRootCards(this.__wbg_ptr, isLikeNone(max_depth) ? 4294967297 : max_depth >>> 0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    fetchFromTileSource(nodegroup_ids) {
      const ptr0 = passArrayJsValueToWasm0(nodegroup_ids, wasm.__wbindgen_malloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_fetchFromTileSource(this.__wbg_ptr, ptr0, len0);
      if (ret[3]) {
        throw takeFromExternrefTable0(ret[2]);
      }
      var v2 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
      wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
      return v2;
    }
    nodegroupIdsForCard(card_id, max_depth) {
      const ptr0 = passStringToWasm0(card_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_nodegroupIdsForCard(this.__wbg_ptr, ptr0, len0, isLikeNone(max_depth) ? 4294967297 : max_depth >>> 0);
      if (ret[3]) {
        throw takeFromExternrefTable0(ret[2]);
      }
      var v2 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
      wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
      return v2;
    }
    serializeCardDisplay(card_id, rdm_cache, node_config_manager, parent_tile_id, parent_nodegroup_id, max_depth, language, resource_registry) {
      const ptr0 = passStringToWasm0(card_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      _assertClass(rdm_cache, WasmRdmCache);
      _assertClass(node_config_manager, WasmNodeConfigManager);
      var ptr1 = isLikeNone(parent_tile_id) ? 0 : passStringToWasm0(parent_tile_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len1 = WASM_VECTOR_LEN;
      var ptr2 = isLikeNone(parent_nodegroup_id) ? 0 : passStringToWasm0(parent_nodegroup_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len2 = WASM_VECTOR_LEN;
      var ptr3 = isLikeNone(language) ? 0 : passStringToWasm0(language, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len3 = WASM_VECTOR_LEN;
      _assertClass(resource_registry, RegistryHandle);
      const ret = wasm.wasmresourceinstancewrapper_serializeCardDisplay(this.__wbg_ptr, ptr0, len0, rdm_cache.__wbg_ptr, node_config_manager.__wbg_ptr, ptr1, len1, ptr2, len2, isLikeNone(max_depth) ? 4294967297 : max_depth >>> 0, ptr3, len3, resource_registry.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    appendFetchedTiles(tiles, nodegroup_id) {
      var ptr0 = isLikeNone(nodegroup_id) ? 0 : passStringToWasm0(nodegroup_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_appendFetchedTiles(this.__wbg_ptr, tiles, ptr0, len0);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    loadTilesFromResource(resource, assume_tiles_comprehensive_for_nodegroup) {
      _assertClass(resource, ResourceHandle);
      const ret = wasm.wasmresourceinstancewrapper_loadTilesFromResource(this.__wbg_ptr, resource.__wbg_ptr, isLikeNone(assume_tiles_comprehensive_for_nodegroup) ? 16777215 : assume_tiles_comprehensive_for_nodegroup ? 1 : 0);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    serializeRootCardsDisplay(rdm_cache, node_config_manager, max_depth, language, resource_registry) {
      _assertClass(rdm_cache, WasmRdmCache);
      _assertClass(node_config_manager, WasmNodeConfigManager);
      var ptr0 = isLikeNone(language) ? 0 : passStringToWasm0(language, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      _assertClass(resource_registry, RegistryHandle);
      const ret = wasm.wasmresourceinstancewrapper_serializeRootCardsDisplay(this.__wbg_ptr, rdm_cache.__wbg_ptr, node_config_manager.__wbg_ptr, isLikeNone(max_depth) ? 4294967297 : max_depth >>> 0, ptr0, len0, resource_registry.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    getAllSemanticChildValues(parent_tile_id, parent_node_id, parent_nodegroup_id) {
      var ptr0 = isLikeNone(parent_tile_id) ? 0 : passStringToWasm0(parent_tile_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(parent_node_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      var ptr2 = isLikeNone(parent_nodegroup_id) ? 0 : passStringToWasm0(parent_nodegroup_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len2 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_getAllSemanticChildValues(this.__wbg_ptr, ptr0, len0, ptr1, len1, ptr2, len2);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    getSemanticChildValue(parent_tile_id, parent_node_id, parent_nodegroup_id, child_alias) {
      var ptr0 = isLikeNone(parent_tile_id) ? 0 : passStringToWasm0(parent_tile_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(parent_node_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      var ptr2 = isLikeNone(parent_nodegroup_id) ? 0 : passStringToWasm0(parent_nodegroup_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len2 = WASM_VECTOR_LEN;
      const ptr3 = passStringToWasm0(child_alias, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len3 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_getSemanticChildValue(this.__wbg_ptr, ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    getMissingNodegroupsForChildren(parent_node_id) {
      const ptr0 = passStringToWasm0(parent_node_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_getMissingNodegroupsForChildren(this.__wbg_ptr, ptr0, len0);
      if (ret[3]) {
        throw takeFromExternrefTable0(ret[2]);
      }
      var v2 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
      wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
      return v2;
    }
    isLazy() {
      const ret = wasm.wasmresourceinstancewrapper_isLazy(this.__wbg_ptr);
      return ret !== 0;
    }
    release() {
      wasm.wasmresourceinstancewrapper_release(this.__wbg_ptr);
    }
    toJson() {
      const ret = wasm.wasmresourceinstancewrapper_toJson(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    getName() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.wasmresourceinstancewrapper_getName(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    getTile(tile_id) {
      const ptr0 = passStringToWasm0(tile_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_getTile(this.__wbg_ptr, ptr0, len0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return TileHandle.__wrap(ret[0]);
    }
    populate(lazy, nodegroup_ids, root_node_alias) {
      const ptr0 = passArrayJsValueToWasm0(nodegroup_ids, wasm.__wbindgen_malloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(root_node_alias, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourceinstancewrapper_populate(this.__wbg_ptr, lazy, ptr0, len0, ptr1, len1);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return WasmPopulateResult.__wrap(ret[0]);
    }
    setLazy(lazy) {
      wasm.wasmresourceinstancewrapper_setLazy(this.__wbg_ptr, lazy);
    }
  }
  if (Symbol.dispose) WASMResourceInstanceWrapper.prototype[Symbol.dispose] = WASMResourceInstanceWrapper.prototype.free;
  const WASMResourceModelWrapperFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_wasmresourcemodelwrapper_free(ptr >>> 0, 1));
  class WASMResourceModelWrapper {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(WASMResourceModelWrapper.prototype);
      obj.__wbg_ptr = ptr;
      WASMResourceModelWrapperFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      WASMResourceModelWrapperFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_wasmresourcemodelwrapper_free(ptr, 0);
    }
    pruneGraph(keep_functions) {
      var ptr0 = isLikeNone(keep_functions) ? 0 : passArrayJsValueToWasm0(keep_functions, wasm.__wbindgen_malloc);
      var len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourcemodelwrapper_pruneGraph(this.__wbg_ptr, ptr0, len0);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    getRootNode() {
      const ret = wasm.wasmresourcemodelwrapper_getRootNode(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return StaticNode.__wrap(ret[0]);
    }
    get edges() {
      const ret = wasm.wasmresourcemodelwrapper_get_edges_prop(this.__wbg_ptr);
      return ret;
    }
    get nodes() {
      const ret = wasm.wasmresourcemodelwrapper_get_nodes_prop(this.__wbg_ptr);
      return ret;
    }
    getChildNodes(node_id) {
      const ptr0 = passStringToWasm0(node_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourcemodelwrapper_getChildNodes(this.__wbg_ptr, ptr0, len0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    getNodeObjects() {
      const ret = wasm.wasmresourcemodelwrapper_getNodeObjects(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    getNodegroupIds() {
      const ret = wasm.wasmresourcemodelwrapper_getNodegroupIds(this.__wbg_ptr);
      if (ret[3]) {
        throw takeFromExternrefTable0(ret[2]);
      }
      var v1 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
      wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
      return v1;
    }
    createPseudoNode(alias) {
      var ptr0 = isLikeNone(alias) ? 0 : passStringToWasm0(alias, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourcemodelwrapper_createPseudoNode(this.__wbg_ptr, ptr0, len0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return PseudoNode.__wrap(ret[0]);
    }
    getNodegroupName(nodegroup_id) {
      let deferred3_0;
      let deferred3_1;
      try {
        const ptr0 = passStringToWasm0(nodegroup_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.wasmresourcemodelwrapper_getNodegroupName(this.__wbg_ptr, ptr0, len0);
        var ptr2 = ret[0];
        var len2 = ret[1];
        if (ret[3]) {
          ptr2 = 0;
          len2 = 0;
          throw takeFromExternrefTable0(ret[2]);
        }
        deferred3_0 = ptr2;
        deferred3_1 = len2;
        return getStringFromWasm0(ptr2, len2);
      } finally {
        wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
      }
    }
    get nodegroups() {
      const ret = wasm.wasmresourcemodelwrapper_get_nodegroups_prop(this.__wbg_ptr);
      return ret;
    }
    static isModelRegistered(graph_id) {
      const ptr0 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourcemodelwrapper_isModelRegistered(ptr0, len0);
      return ret !== 0;
    }
    static getModelByGraphId(graph_id) {
      const ptr0 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourcemodelwrapper_getModelByGraphId(ptr0, len0);
      return ret;
    }
    getNodegroupObjects() {
      const ret = wasm.wasmresourcemodelwrapper_getNodegroupObjects(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    getChildNodeAliases(node_id) {
      const ptr0 = passStringToWasm0(node_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourcemodelwrapper_getChildNodeAliases(this.__wbg_ptr, ptr0, len0);
      if (ret[3]) {
        throw takeFromExternrefTable0(ret[2]);
      }
      var v2 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
      wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
      return v2;
    }
    getNodeIdFromAlias(alias) {
      let deferred3_0;
      let deferred3_1;
      try {
        const ptr0 = passStringToWasm0(alias, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.wasmresourcemodelwrapper_getNodeIdFromAlias(this.__wbg_ptr, ptr0, len0);
        var ptr2 = ret[0];
        var len2 = ret[1];
        if (ret[3]) {
          ptr2 = 0;
          len2 = 0;
          throw takeFromExternrefTable0(ret[2]);
        }
        deferred3_0 = ptr2;
        deferred3_1 = len2;
        return getStringFromWasm0(ptr2, len2);
      } finally {
        wasm.__wbindgen_free(deferred3_0, deferred3_1, 1);
      }
    }
    isNodegroupPermitted(nodegroup_id) {
      const ptr0 = passStringToWasm0(nodegroup_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourcemodelwrapper_isNodegroupPermitted(this.__wbg_ptr, ptr0, len0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return ret[0] !== 0;
    }
    getNodeObjectFromId(id) {
      const ptr0 = passStringToWasm0(id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourcemodelwrapper_getNodeObjectFromId(this.__wbg_ptr, ptr0, len0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return StaticNode.__wrap(ret[0]);
    }
    get nodesByAlias() {
      const ret = wasm.wasmresourcemodelwrapper_get_nodes_by_alias_prop(this.__wbg_ptr);
      return ret;
    }
    createPseudoNodeChild(child, parent) {
      const ptr0 = passStringToWasm0(child, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      _assertClass(parent, PseudoNode);
      const ret = wasm.wasmresourcemodelwrapper_createPseudoNodeChild(this.__wbg_ptr, ptr0, len0, parent.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return PseudoNode.__wrap(ret[0]);
    }
    getPermittedNodegroups() {
      const ret = wasm.wasmresourcemodelwrapper_getPermittedNodegroups(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    setPermittedNodegroups(permissions) {
      const ret = wasm.wasmresourcemodelwrapper_setPermittedNodegroups(this.__wbg_ptr, permissions);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    getNodeObjectsByAlias() {
      const ret = wasm.wasmresourcemodelwrapper_getNodeObjectsByAlias(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    getNodeObjectFromAlias(alias) {
      const ptr0 = passStringToWasm0(alias, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmresourcemodelwrapper_getNodeObjectFromAlias(this.__wbg_ptr, ptr0, len0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return StaticNode.__wrap(ret[0]);
    }
    setDefaultAllowAllNodegroups(default_allow) {
      wasm.wasmresourcemodelwrapper_setDefaultAllowAllNodegroups(this.__wbg_ptr, default_allow);
    }
    constructor(wkrm, graph, default_allow) {
      _assertClass(wkrm, WKRM);
      _assertClass(graph, GraphHandle);
      const ret = wasm.wasmresourcemodelwrapper_new(wkrm.__wbg_ptr, graph.__wbg_ptr, default_allow);
      this.__wbg_ptr = ret >>> 0;
      WASMResourceModelWrapperFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    asTree() {
      const ret = wasm.wasmresourcemodelwrapper_asTree(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    get modelId() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.wasmresourcemodelwrapper_modelId(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    getEdges() {
      const ret = wasm.wasmresourcemodelwrapper_getEdges(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    get graph() {
      const ret = wasm.wasmresourcemodelwrapper_get_graph(this.__wbg_ptr);
      return GraphHandle.__wrap(ret);
    }
    set graph(graph) {
      _assertClass(graph, GraphHandle);
      wasm.wasmresourcemodelwrapper_set_graph(this.__wbg_ptr, graph.__wbg_ptr);
    }
  }
  if (Symbol.dispose) WASMResourceModelWrapper.prototype[Symbol.dispose] = WASMResourceModelWrapper.prototype.free;
  const WKRMFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_wkrm_free(ptr >>> 0, 1));
  class WKRM {
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      WKRMFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_wkrm_free(ptr, 0);
    }
    get graphId() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.wkrm_get_graph_id(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    set graphId(value) {
      const ptr0 = passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      wasm.wkrm_set_graph_id(this.__wbg_ptr, ptr0, len0);
    }
    get modelName() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.wkrm_get_model_name(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    set modelName(value) {
      const ptr0 = passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      wasm.wkrm_set_model_name(this.__wbg_ptr, ptr0, len0);
    }
    get modelClassName() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.wkrm_get_model_class_name(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    set modelClassName(value) {
      const ptr0 = passStringToWasm0(value, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      wasm.wkrm_set_model_class_name(this.__wbg_ptr, ptr0, len0);
    }
    constructor(meta_js) {
      const ret = wasm.wkrm_new(meta_js);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      this.__wbg_ptr = ret[0] >>> 0;
      WKRMFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    get meta() {
      const ret = wasm.wkrm_get_meta(this.__wbg_ptr);
      return StaticGraphMeta.__wrap(ret);
    }
    set meta(value) {
      wasm.wkrm_set_meta(this.__wbg_ptr, value);
    }
  }
  if (Symbol.dispose) WKRM.prototype[Symbol.dispose] = WKRM.prototype.free;
  const WasmNodeConfigBooleanFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_wasmnodeconfigboolean_free(ptr >>> 0, 1));
  class WasmNodeConfigBoolean {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(WasmNodeConfigBoolean.prototype);
      obj.__wbg_ptr = ptr;
      WasmNodeConfigBooleanFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      WasmNodeConfigBooleanFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_wasmnodeconfigboolean_free(ptr, 0);
    }
    get trueLabel() {
      const ret = wasm.wasmnodeconfigboolean_trueLabel(this.__wbg_ptr);
      return ret;
    }
    get falseLabel() {
      const ret = wasm.wasmnodeconfigboolean_falseLabel(this.__wbg_ptr);
      return ret;
    }
    getLabel(value, language) {
      const ptr0 = passStringToWasm0(language, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmnodeconfigboolean_getLabel(this.__wbg_ptr, value, ptr0, len0);
      return ret;
    }
  }
  if (Symbol.dispose) WasmNodeConfigBoolean.prototype[Symbol.dispose] = WasmNodeConfigBoolean.prototype.free;
  const WasmNodeConfigConceptFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_wasmnodeconfigconcept_free(ptr >>> 0, 1));
  class WasmNodeConfigConcept {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(WasmNodeConfigConcept.prototype);
      obj.__wbg_ptr = ptr;
      WasmNodeConfigConceptFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      WasmNodeConfigConceptFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_wasmnodeconfigconcept_free(ptr, 0);
    }
    get rdmCollection() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.wasmnodeconfigconcept_rdmCollection(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
  }
  if (Symbol.dispose) WasmNodeConfigConcept.prototype[Symbol.dispose] = WasmNodeConfigConcept.prototype.free;
  const WasmNodeConfigDomainFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_wasmnodeconfigdomain_free(ptr >>> 0, 1));
  class WasmNodeConfigDomain {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(WasmNodeConfigDomain.prototype);
      obj.__wbg_ptr = ptr;
      WasmNodeConfigDomainFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      WasmNodeConfigDomainFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_wasmnodeconfigdomain_free(ptr, 0);
    }
    getSelected() {
      const ret = wasm.wasmnodeconfigdomain_getSelected(this.__wbg_ptr);
      return ret;
    }
    valueFromId(id) {
      const ptr0 = passStringToWasm0(id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmnodeconfigdomain_valueFromId(this.__wbg_ptr, ptr0, len0);
      return ret;
    }
    getOptionIds() {
      const ret = wasm.wasmnodeconfigdomain_getOptionIds(this.__wbg_ptr);
      return ret;
    }
    get options() {
      const ret = wasm.wasmnodeconfigdomain_options(this.__wbg_ptr);
      return ret;
    }
  }
  if (Symbol.dispose) WasmNodeConfigDomain.prototype[Symbol.dispose] = WasmNodeConfigDomain.prototype.free;
  const WasmNodeConfigManagerFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_wasmnodeconfigmanager_free(ptr >>> 0, 1));
  class WasmNodeConfigManager {
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      WasmNodeConfigManagerFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_wasmnodeconfigmanager_free(ptr, 0);
    }
    fromGraph(graph) {
      _assertClass(graph, GraphHandle);
      wasm.wasmnodeconfigmanager_fromGraph(this.__wbg_ptr, graph.__wbg_ptr);
    }
    getDomain(nodeid) {
      const ptr0 = passStringToWasm0(nodeid, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmnodeconfigmanager_getDomain(this.__wbg_ptr, ptr0, len0);
      return ret;
    }
    hasConfig(nodeid) {
      const ptr0 = passStringToWasm0(nodeid, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmnodeconfigmanager_hasConfig(this.__wbg_ptr, ptr0, len0);
      return ret !== 0;
    }
    getBoolean(nodeid) {
      const ptr0 = passStringToWasm0(nodeid, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmnodeconfigmanager_getBoolean(this.__wbg_ptr, ptr0, len0);
      return ret;
    }
    getConcept(nodeid) {
      const ptr0 = passStringToWasm0(nodeid, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmnodeconfigmanager_getConcept(this.__wbg_ptr, ptr0, len0);
      return ret;
    }
    fromGraphJson(graph_json) {
      const ptr0 = passStringToWasm0(graph_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmnodeconfigmanager_fromGraphJson(this.__wbg_ptr, ptr0, len0);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    getConfigType(nodeid) {
      const ptr0 = passStringToWasm0(nodeid, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmnodeconfigmanager_getConfigType(this.__wbg_ptr, ptr0, len0);
      return ret;
    }
    lookupDomainValue(nodeid, value_id) {
      const ptr0 = passStringToWasm0(nodeid, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(value_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.wasmnodeconfigmanager_lookupDomainValue(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      return ret;
    }
    getExtensionConfig(nodeid) {
      const ptr0 = passStringToWasm0(nodeid, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmnodeconfigmanager_getExtensionConfig(this.__wbg_ptr, ptr0, len0);
      return ret;
    }
    constructor() {
      const ret = wasm.wasmnodeconfigmanager_new();
      this.__wbg_ptr = ret >>> 0;
      WasmNodeConfigManagerFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    clear() {
      wasm.wasmnodeconfigmanager_clear(this.__wbg_ptr);
    }
    get length() {
      const ret = wasm.wasmnodeconfigmanager_length(this.__wbg_ptr);
      return ret >>> 0;
    }
  }
  if (Symbol.dispose) WasmNodeConfigManager.prototype[Symbol.dispose] = WasmNodeConfigManager.prototype.free;
  const WasmPopulateResultFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_wasmpopulateresult_free(ptr >>> 0, 1));
  class WasmPopulateResult {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(WasmPopulateResult.prototype);
      obj.__wbg_ptr = ptr;
      WasmPopulateResultFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      WasmPopulateResultFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_wasmpopulateresult_free(ptr, 0);
    }
    get allValuesMap() {
      const ret = wasm.wasmpopulateresult_all_values_map(this.__wbg_ptr);
      return ret;
    }
    getAllValues() {
      const ret = wasm.wasmpopulateresult_getAllValues(this.__wbg_ptr);
      return ret;
    }
    getValueAliases() {
      const ret = wasm.wasmpopulateresult_getValueAliases(this.__wbg_ptr);
      var v1 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
      wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
      return v1;
    }
    get allNodegroupsMap() {
      const ret = wasm.wasmpopulateresult_all_nodegroups_map(this.__wbg_ptr);
      return ret;
    }
    getValue(alias) {
      const ptr0 = passStringToWasm0(alias, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmpopulateresult_getValue(this.__wbg_ptr, ptr0, len0);
      return ret;
    }
  }
  if (Symbol.dispose) WasmPopulateResult.prototype[Symbol.dispose] = WasmPopulateResult.prototype.free;
  const WasmRdmCacheFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_wasmrdmcache_free(ptr >>> 0, 1));
  class WasmRdmCache {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(WasmRdmCache.prototype);
      obj.__wbg_ptr = ptr;
      WasmRdmCacheFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      WasmRdmCacheFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_wasmrdmcache_free(ptr, 0);
    }
    searchAll(query, language) {
      const ptr0 = passStringToWasm0(query, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      var ptr1 = isLikeNone(language) ? 0 : passStringToWasm0(language, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len1 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_searchAll(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    lookupLabel(collection_id, concept_id, language) {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(concept_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ptr2 = passStringToWasm0(language, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len2 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_lookupLabel(this.__wbg_ptr, ptr0, len0, ptr1, len1, ptr2, len2);
      return ret;
    }
    lookupValue(collection_id, value_id) {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(value_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_lookupValue(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    getParentId(collection_id, concept_id) {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(concept_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_getParentId(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      return ret;
    }
    treeToTiles(tree_json, graph_id, resource_id, id_key, from_camel, strict, random_ids, scopes, tile_namespace) {
      const ptr0 = passStringToWasm0(tree_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      var ptr2 = isLikeNone(resource_id) ? 0 : passStringToWasm0(resource_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len2 = WASM_VECTOR_LEN;
      var ptr3 = isLikeNone(id_key) ? 0 : passStringToWasm0(id_key, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len3 = WASM_VECTOR_LEN;
      var ptr4 = isLikeNone(scopes) ? 0 : passStringToWasm0(scopes, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len4 = WASM_VECTOR_LEN;
      var ptr5 = isLikeNone(tile_namespace) ? 0 : passStringToWasm0(tile_namespace, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len5 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_treeToTiles(this.__wbg_ptr, ptr0, len0, ptr1, len1, ptr2, len2, ptr3, len3, isLikeNone(from_camel) ? 16777215 : from_camel ? 1 : 0, isLikeNone(strict) ? 16777215 : strict ? 1 : 0, isLikeNone(random_ids) ? 16777215 : random_ids ? 1 : 0, ptr4, len4, ptr5, len5);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    addCollection(collection) {
      const ret = wasm.wasmrdmcache_addCollection(this.__wbg_ptr, collection);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    getCollection(collection_id) {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_getCollection(this.__wbg_ptr, ptr0, len0);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    hasCollection(collection_id) {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_hasCollection(this.__wbg_ptr, ptr0, len0);
      return ret !== 0;
    }
    lookupConcept(collection_id, concept_id) {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(concept_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_lookupConcept(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    validateValue(collection_id, value_id) {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(value_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_validateValue(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      return ret !== 0;
    }
    lookupByLabel(collection_id, label) {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(label, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_lookupByLabel(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    clearCollection(collection_id) {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      wasm.wasmrdmcache_clearCollection(this.__wbg_ptr, ptr0, len0);
    }
    validateConcept(collection_id, concept_id) {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(concept_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_validateConcept(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      return ret !== 0;
    }
    removeCollection(collection_id) {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_removeCollection(this.__wbg_ptr, ptr0, len0);
      return ret !== 0;
    }
    updateCollection(collection_id, labels) {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_updateCollection(this.__wbg_ptr, ptr0, len0, labels);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return ret[0] >>> 0;
    }
    getCollectionIds() {
      const ret = wasm.wasmrdmcache_getCollectionIds(this.__wbg_ptr);
      var v1 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
      wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
      return v1;
    }
    loadFromSkosJson(json_str) {
      const ptr0 = passStringToWasm0(json_str, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_loadFromSkosJson(this.__wbg_ptr, ptr0, len0);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    lookupAllByLabel(collection_id, label) {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(label, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_lookupAllByLabel(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    batchTreesToTiles(trees_json, graph_id, id_keys, from_camel, strict, random_ids, resolve_markers, scopes, skip_extensions, tile_namespace) {
      const ptr0 = passStringToWasm0(trees_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      var ptr2 = isLikeNone(id_keys) ? 0 : passArrayJsValueToWasm0(id_keys, wasm.__wbindgen_malloc);
      var len2 = WASM_VECTOR_LEN;
      var ptr3 = isLikeNone(scopes) ? 0 : passStringToWasm0(scopes, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len3 = WASM_VECTOR_LEN;
      var ptr4 = isLikeNone(tile_namespace) ? 0 : passStringToWasm0(tile_namespace, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len4 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_batchTreesToTiles(this.__wbg_ptr, ptr0, len0, ptr1, len1, ptr2, len2, isLikeNone(from_camel) ? 16777215 : from_camel ? 1 : 0, isLikeNone(strict) ? 16777215 : strict ? 1 : 0, isLikeNone(random_ids) ? 16777215 : random_ids ? 1 : 0, isLikeNone(resolve_markers) ? 16777215 : resolve_markers ? 1 : 0, ptr3, len3, isLikeNone(skip_extensions) ? 16777215 : skip_extensions ? 1 : 0, ptr4, len4);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    loadCollectionJson(json_str) {
      const ptr0 = passStringToWasm0(json_str, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_loadCollectionJson(this.__wbg_ptr, ptr0, len0);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    validateConceptValues(resources_json, graph_id) {
      const ptr0 = passStringToWasm0(resources_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(graph_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_validateConceptValues(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    addCollectionFromJson(collection_id, concepts_json) {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(concepts_json, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_addCollectionFromJson(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
      }
    }
    getConceptIdForValue(collection_id, value_id) {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(value_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_getConceptIdForValue(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      return ret;
    }
    updateCollectionNested(collection_id, structure) {
      const ptr0 = passStringToWasm0(collection_id, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_updateCollectionNested(this.__wbg_ptr, ptr0, len0, structure);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return ret[0] >>> 0;
    }
    addCollectionsFromSkosXml(xml_content, base_uri) {
      const ptr0 = passStringToWasm0(xml_content, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ptr1 = passStringToWasm0(base_uri, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      const ret = wasm.wasmrdmcache_addCollectionsFromSkosXml(this.__wbg_ptr, ptr0, len0, ptr1, len1);
      if (ret[3]) {
        throw takeFromExternrefTable0(ret[2]);
      }
      var v3 = getArrayJsValueFromWasm0(ret[0], ret[1]).slice();
      wasm.__wbindgen_free(ret[0], ret[1] * 4, 4);
      return v3;
    }
    constructor() {
      const ret = wasm.wasmrdmcache_new();
      this.__wbg_ptr = ret >>> 0;
      WasmRdmCacheFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
    clear() {
      wasm.wasmrdmcache_clear(this.__wbg_ptr);
    }
    get length() {
      const ret = wasm.wasmrdmcache_length(this.__wbg_ptr);
      return ret >>> 0;
    }
  }
  if (Symbol.dispose) WasmRdmCache.prototype[Symbol.dispose] = WasmRdmCache.prototype.free;
  const WasmSpanFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_wasmspan_free(ptr >>> 0, 1));
  class WasmSpan {
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      WasmSpanFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_wasmspan_free(ptr, 0);
    }
    setAttribute(key, value) {
      const ptr0 = passStringToWasm0(key, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      wasm.wasmspan_setAttribute(this.__wbg_ptr, ptr0, len0, value);
    }
    end() {
      wasm.wasmspan_end(this.__wbg_ptr);
    }
    constructor(name) {
      const ptr0 = passStringToWasm0(name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmspan_new(ptr0, len0);
      this.__wbg_ptr = ret >>> 0;
      WasmSpanFinalization.register(this, this.__wbg_ptr, this);
      return this;
    }
  }
  if (Symbol.dispose) WasmSpan.prototype[Symbol.dispose] = WasmSpan.prototype.free;
  const WasmStaticDomainValueFinalization = typeof FinalizationRegistry === "undefined" ? {
    register: () => {
    },
    unregister: () => {
    }
  } : new FinalizationRegistry((ptr) => wasm.__wbg_wasmstaticdomainvalue_free(ptr >>> 0, 1));
  class WasmStaticDomainValue {
    static __wrap(ptr) {
      ptr = ptr >>> 0;
      const obj = Object.create(WasmStaticDomainValue.prototype);
      obj.__wbg_ptr = ptr;
      WasmStaticDomainValueFinalization.register(obj, obj.__wbg_ptr, obj);
      return obj;
    }
    __destroy_into_raw() {
      const ptr = this.__wbg_ptr;
      this.__wbg_ptr = 0;
      WasmStaticDomainValueFinalization.unregister(this);
      return ptr;
    }
    free() {
      const ptr = this.__destroy_into_raw();
      wasm.__wbg_wasmstaticdomainvalue_free(ptr, 0);
    }
    get id() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.wasmstaticdomainvalue_id(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    lang(language) {
      const ptr0 = passStringToWasm0(language, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len0 = WASM_VECTOR_LEN;
      const ret = wasm.wasmstaticdomainvalue_lang(this.__wbg_ptr, ptr0, len0);
      return ret;
    }
    get text() {
      const ret = wasm.wasmstaticdomainvalue_text(this.__wbg_ptr);
      return ret;
    }
    display() {
      let deferred1_0;
      let deferred1_1;
      try {
        const ret = wasm.wasmstaticdomainvalue_display(this.__wbg_ptr);
        deferred1_0 = ret[0];
        deferred1_1 = ret[1];
        return getStringFromWasm0(ret[0], ret[1]);
      } finally {
        wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
      }
    }
    toJSON() {
      const ret = wasm.wasmstaticdomainvalue_toJSON(this.__wbg_ptr);
      if (ret[2]) {
        throw takeFromExternrefTable0(ret[1]);
      }
      return takeFromExternrefTable0(ret[0]);
    }
    get selected() {
      const ret = wasm.wasmstaticdomainvalue_selected(this.__wbg_ptr);
      return ret !== 0;
    }
  }
  if (Symbol.dispose) WasmStaticDomainValue.prototype[Symbol.dispose] = WasmStaticDomainValue.prototype.free;
  const EXPECTED_RESPONSE_TYPES = /* @__PURE__ */ new Set([
    "basic",
    "cors",
    "default"
  ]);
  async function __wbg_load(module2, imports) {
    if (typeof Response === "function" && module2 instanceof Response) {
      if (typeof WebAssembly.instantiateStreaming === "function") {
        try {
          return await WebAssembly.instantiateStreaming(module2, imports);
        } catch (e) {
          const validResponse = module2.ok && EXPECTED_RESPONSE_TYPES.has(module2.type);
          if (validResponse && module2.headers.get("Content-Type") !== "application/wasm") {
            console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);
          } else {
            throw e;
          }
        }
      }
      const bytes = await module2.arrayBuffer();
      return await WebAssembly.instantiate(bytes, imports);
    } else {
      const instance = await WebAssembly.instantiate(module2, imports);
      if (instance instanceof WebAssembly.Instance) {
        return {
          instance,
          module: module2
        };
      } else {
        return instance;
      }
    }
  }
  function __wbg_get_imports() {
    const imports = {};
    imports.wbg = {};
    imports.wbg.__wbg_Error_e17e777aac105295 = function(arg0, arg1) {
      const ret = Error(getStringFromWasm0(arg0, arg1));
      return ret;
    };
    imports.wbg.__wbg_String_8f0eb39a4a4c2f66 = function(arg0, arg1) {
      const ret = String(arg1);
      const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
      getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    };
    imports.wbg.__wbg_apply_dc50eb58583d2a57 = function() {
      return handleError(function(arg0, arg1, arg2) {
        const ret = arg0.apply(arg1, arg2);
        return ret;
      }, arguments);
    };
    imports.wbg.__wbg_call_13410aac570ffff7 = function() {
      return handleError(function(arg0, arg1) {
        const ret = arg0.call(arg1);
        return ret;
      }, arguments);
    };
    imports.wbg.__wbg_call_641db1bb5db5a579 = function() {
      return handleError(function(arg0, arg1, arg2, arg3) {
        const ret = arg0.call(arg1, arg2, arg3);
        return ret;
      }, arguments);
    };
    imports.wbg.__wbg_call_a5400b25a865cfd8 = function() {
      return handleError(function(arg0, arg1, arg2) {
        const ret = arg0.call(arg1, arg2);
        return ret;
      }, arguments);
    };
    imports.wbg.__wbg_call_f1fd202ba222e0ec = function() {
      return handleError(function(arg0, arg1, arg2, arg3, arg4) {
        const ret = arg0.call(arg1, arg2, arg3, arg4);
        return ret;
      }, arguments);
    };
    imports.wbg.__wbg_clearMarks_5baaba64ded7f6a2 = function(arg0, arg1) {
      performance.clearMarks(getStringFromWasm0(arg0, arg1));
    };
    imports.wbg.__wbg_crypto_574e78ad8b13b65f = function(arg0) {
      const ret = arg0.crypto;
      return ret;
    };
    imports.wbg.__wbg_error_7534b8e9a36f1ab4 = function(arg0, arg1) {
      let deferred0_0;
      let deferred0_1;
      try {
        deferred0_0 = arg0;
        deferred0_1 = arg1;
        console.error(getStringFromWasm0(arg0, arg1));
      } finally {
        wasm.__wbindgen_free(deferred0_0, deferred0_1, 1);
      }
    };
    imports.wbg.__wbg_error_99981e16d476aa5c = function(arg0) {
      console.error(arg0);
    };
    imports.wbg.__wbg_forEach_859dfd887a0f866c = function(arg0, arg1, arg2) {
      try {
        var state0 = {
          a: arg1,
          b: arg2
        };
        var cb0 = (arg02, arg12) => {
          const a = state0.a;
          state0.a = 0;
          try {
            return __wbg_adapter_803(a, state0.b, arg02, arg12);
          } finally {
            state0.a = a;
          }
        };
        arg0.forEach(cb0);
      } finally {
        state0.a = state0.b = 0;
      }
    };
    imports.wbg.__wbg_getRandomValues_b8f5dbd5f3995a9e = function() {
      return handleError(function(arg0, arg1) {
        arg0.getRandomValues(arg1);
      }, arguments);
    };
    imports.wbg.__wbg_get_0da715ceaecea5c8 = function(arg0, arg1) {
      const ret = arg0[arg1 >>> 0];
      return ret;
    };
    imports.wbg.__wbg_get_458e874b43b18b25 = function() {
      return handleError(function(arg0, arg1) {
        const ret = Reflect.get(arg0, arg1);
        return ret;
      }, arguments);
    };
    imports.wbg.__wbg_has_b89e451f638123e3 = function() {
      return handleError(function(arg0, arg1) {
        const ret = Reflect.has(arg0, arg1);
        return ret;
      }, arguments);
    };
    imports.wbg.__wbg_instanceof_Error_76149ae9b431750e = function(arg0) {
      let result;
      try {
        result = arg0 instanceof Error;
      } catch (_) {
        result = false;
      }
      const ret = result;
      return ret;
    };
    imports.wbg.__wbg_isArray_030cce220591fb41 = function(arg0) {
      const ret = Array.isArray(arg0);
      return ret;
    };
    imports.wbg.__wbg_jsontext_2726ccc278ca49c1 = function() {
      return handleError(function(arg0) {
        const ret = json_text(arg0);
        return ret;
      }, arguments);
    };
    imports.wbg.__wbg_length_186546c51cd61acd = function(arg0) {
      const ret = arg0.length;
      return ret;
    };
    imports.wbg.__wbg_length_6bb7e81f9d7713e4 = function(arg0) {
      const ret = arg0.length;
      return ret;
    };
    imports.wbg.__wbg_log_6c7b5f4f00b8ce3f = function(arg0) {
      console.log(arg0);
    };
    imports.wbg.__wbg_mark_0061305e7b59866c = function(arg0, arg1) {
      performance.mark(getStringFromWasm0(arg0, arg1));
    };
    imports.wbg.__wbg_measure_e2a0a040f0cb2b86 = function(arg0, arg1, arg2) {
      performance.measure(getStringFromWasm0(arg0, arg1), arg2);
    };
    imports.wbg.__wbg_message_125a1b2998b3552a = function(arg0) {
      const ret = arg0.message;
      return ret;
    };
    imports.wbg.__wbg_msCrypto_a61aeb35a24c1329 = function(arg0) {
      const ret = arg0.msCrypto;
      return ret;
    };
    imports.wbg.__wbg_new_19c25a3f2fa63a02 = function() {
      const ret = new Object();
      return ret;
    };
    imports.wbg.__wbg_new_1f3a344cf3123716 = function() {
      const ret = new Array();
      return ret;
    };
    imports.wbg.__wbg_new_2ff1f68f3676ea53 = function() {
      const ret = /* @__PURE__ */ new Map();
      return ret;
    };
    imports.wbg.__wbg_new_8a6f238a6ece86ea = function() {
      const ret = new Error();
      return ret;
    };
    imports.wbg.__wbg_newnoargs_254190557c45b4ec = function(arg0, arg1) {
      const ret = new Function(getStringFromWasm0(arg0, arg1));
      return ret;
    };
    imports.wbg.__wbg_newwithlength_a167dcc7aaa3ba77 = function(arg0) {
      const ret = new Uint8Array(arg0 >>> 0);
      return ret;
    };
    imports.wbg.__wbg_node_905d3e251edff8a2 = function(arg0) {
      const ret = arg0.node;
      return ret;
    };
    imports.wbg.__wbg_now_2af2a1c4c139362c = function() {
      const ret = performance.now();
      return ret;
    };
    imports.wbg.__wbg_of_e2ad25a0f5713368 = function(arg0, arg1, arg2, arg3) {
      const ret = Array.of(arg0, arg1, arg2, arg3);
      return ret;
    };
    imports.wbg.__wbg_parse_442f5ba02e5eaf8b = function() {
      return handleError(function(arg0, arg1) {
        const ret = JSON.parse(getStringFromWasm0(arg0, arg1));
        return ret;
      }, arguments);
    };
    imports.wbg.__wbg_process_dc0fbacc7c1c06f7 = function(arg0) {
      const ret = arg0.process;
      return ret;
    };
    imports.wbg.__wbg_prototypesetcall_3d4a26c1ed734349 = function(arg0, arg1, arg2) {
      Uint8Array.prototype.set.call(getArrayU8FromWasm0(arg0, arg1), arg2);
    };
    imports.wbg.__wbg_pseudolist_new = function(arg0) {
      const ret = PseudoList$1.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_pseudovalue_new = function(arg0) {
      const ret = PseudoValue$1.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_push_330b2eb93e4e1212 = function(arg0, arg1) {
      const ret = arg0.push(arg1);
      return ret;
    };
    imports.wbg.__wbg_randomFillSync_ac0988aba3254290 = function() {
      return handleError(function(arg0, arg1) {
        arg0.randomFillSync(arg1);
      }, arguments);
    };
    imports.wbg.__wbg_require_60cc747a6bc5215a = function() {
      return handleError(function() {
        const ret = module.require;
        return ret;
      }, arguments);
    };
    imports.wbg.__wbg_resourcehandle_new = function(arg0) {
      const ret = ResourceHandle.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_resourcehandle_unwrap = function(arg0) {
      const ret = ResourceHandle.__unwrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_set_3f1d0b984ed272ed = function(arg0, arg1, arg2) {
      arg0[arg1] = arg2;
    };
    imports.wbg.__wbg_set_453345bcda80b89a = function() {
      return handleError(function(arg0, arg1, arg2) {
        const ret = Reflect.set(arg0, arg1, arg2);
        return ret;
      }, arguments);
    };
    imports.wbg.__wbg_set_90f6c0f7bd8c0415 = function(arg0, arg1, arg2) {
      arg0[arg1 >>> 0] = arg2;
    };
    imports.wbg.__wbg_set_b7f1cf4fae26fe2a = function(arg0, arg1, arg2) {
      const ret = arg0.set(arg1, arg2);
      return ret;
    };
    imports.wbg.__wbg_stack_0ed75d68575b0f3c = function(arg0, arg1) {
      const ret = arg1.stack;
      const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
      getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    };
    imports.wbg.__wbg_static_accessor_GLOBAL_8921f820c2ce3f12 = function() {
      const ret = typeof global === "undefined" ? null : global;
      return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    };
    imports.wbg.__wbg_static_accessor_GLOBAL_THIS_f0a4409105898184 = function() {
      const ret = typeof globalThis === "undefined" ? null : globalThis;
      return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    };
    imports.wbg.__wbg_static_accessor_SELF_995b214ae681ff99 = function() {
      const ret = typeof self === "undefined" ? null : self;
      return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    };
    imports.wbg.__wbg_static_accessor_WINDOW_cde3890479c675ea = function() {
      const ret = typeof window === "undefined" ? null : window;
      return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
    };
    imports.wbg.__wbg_staticcard_new = function(arg0) {
      const ret = StaticCard.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_staticcardsxnodesxwidgets_new = function(arg0) {
      const ret = StaticCardsXNodesXWidgets.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_staticedge_new = function(arg0) {
      const ret = StaticEdge.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_staticfunctionsxgraphs_new = function(arg0) {
      const ret = StaticFunctionsXGraphs.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_staticnode_new = function(arg0) {
      const ret = StaticNode.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_staticnodegroup_new = function(arg0) {
      const ret = StaticNodegroup.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_staticresourcesummary_new = function(arg0) {
      const ret = StaticResourceSummary.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_statictranslatablestring_new = function(arg0) {
      const ret = StaticTranslatableString.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_stringify_b98c93d0a190446a = function() {
      return handleError(function(arg0) {
        const ret = JSON.stringify(arg0);
        return ret;
      }, arguments);
    };
    imports.wbg.__wbg_subarray_70fd07feefe14294 = function(arg0, arg1, arg2) {
      const ret = arg0.subarray(arg1 >>> 0, arg2 >>> 0);
      return ret;
    };
    imports.wbg.__wbg_tilehandle_new = function(arg0) {
      const ret = TileHandle.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_tilehandle_unwrap = function(arg0) {
      const ret = TileHandle.__unwrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_versions_c01dfd4722a88165 = function(arg0) {
      const ret = arg0.versions;
      return ret;
    };
    imports.wbg.__wbg_warn_e2ada06313f92f09 = function(arg0) {
      console.warn(arg0);
    };
    imports.wbg.__wbg_wasmnodeconfigboolean_new = function(arg0) {
      const ret = WasmNodeConfigBoolean.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_wasmnodeconfigconcept_new = function(arg0) {
      const ret = WasmNodeConfigConcept.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_wasmnodeconfigdomain_new = function(arg0) {
      const ret = WasmNodeConfigDomain.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_wasmrdmcache_new = function(arg0) {
      const ret = WasmRdmCache.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_wasmresourcemodelwrapper_new = function(arg0) {
      const ret = WASMResourceModelWrapper.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_wasmstaticdomainvalue_new = function(arg0) {
      const ret = WasmStaticDomainValue.__wrap(arg0);
      return ret;
    };
    imports.wbg.__wbg_wbindgenbooleanget_3fe6f642c7d97746 = function(arg0) {
      const v = arg0;
      const ret = typeof v === "boolean" ? v : void 0;
      return isLikeNone(ret) ? 16777215 : ret ? 1 : 0;
    };
    imports.wbg.__wbg_wbindgencbdrop_eb10308566512b88 = function(arg0) {
      const obj = arg0.original;
      if (obj.cnt-- == 1) {
        obj.a = 0;
        return true;
      }
      const ret = false;
      return ret;
    };
    imports.wbg.__wbg_wbindgendebugstring_99ef257a3ddda34d = function(arg0, arg1) {
      const ret = debugString(arg1);
      const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      const len1 = WASM_VECTOR_LEN;
      getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
      getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    };
    imports.wbg.__wbg_wbindgenisfalsy_03f4059e2ea4ee87 = function(arg0) {
      const ret = !arg0;
      return ret;
    };
    imports.wbg.__wbg_wbindgenisfunction_8cee7dce3725ae74 = function(arg0) {
      const ret = typeof arg0 === "function";
      return ret;
    };
    imports.wbg.__wbg_wbindgenisnull_f3037694abe4d97a = function(arg0) {
      const ret = arg0 === null;
      return ret;
    };
    imports.wbg.__wbg_wbindgenisobject_307a53c6bd97fbf8 = function(arg0) {
      const val = arg0;
      const ret = typeof val === "object" && val !== null;
      return ret;
    };
    imports.wbg.__wbg_wbindgenisstring_d4fa939789f003b0 = function(arg0) {
      const ret = typeof arg0 === "string";
      return ret;
    };
    imports.wbg.__wbg_wbindgenisundefined_c4b71d073b92f3c5 = function(arg0) {
      const ret = arg0 === void 0;
      return ret;
    };
    imports.wbg.__wbg_wbindgennumberget_f74b4c7525ac05cb = function(arg0, arg1) {
      const obj = arg1;
      const ret = typeof obj === "number" ? obj : void 0;
      getDataViewMemory0().setFloat64(arg0 + 8 * 1, isLikeNone(ret) ? 0 : ret, true);
      getDataViewMemory0().setInt32(arg0 + 4 * 0, !isLikeNone(ret), true);
    };
    imports.wbg.__wbg_wbindgenstringget_0f16a6ddddef376f = function(arg0, arg1) {
      const obj = arg1;
      const ret = typeof obj === "string" ? obj : void 0;
      var ptr1 = isLikeNone(ret) ? 0 : passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
      var len1 = WASM_VECTOR_LEN;
      getDataViewMemory0().setInt32(arg0 + 4 * 1, len1, true);
      getDataViewMemory0().setInt32(arg0 + 4 * 0, ptr1, true);
    };
    imports.wbg.__wbg_wbindgenthrow_451ec1a8469d7eb6 = function(arg0, arg1) {
      throw new Error(getStringFromWasm0(arg0, arg1));
    };
    imports.wbg.__wbindgen_cast_2241b6af4c4b2941 = function(arg0, arg1) {
      const ret = getStringFromWasm0(arg0, arg1);
      return ret;
    };
    imports.wbg.__wbindgen_cast_31771a0e650b4fa9 = function(arg0, arg1) {
      const ret = makeMutClosure(arg0, arg1, 16, __wbg_adapter_14);
      return ret;
    };
    imports.wbg.__wbindgen_cast_4625c577ab2ec9ee = function(arg0) {
      const ret = BigInt.asUintN(64, arg0);
      return ret;
    };
    imports.wbg.__wbindgen_cast_777f1e2015d98321 = function(arg0, arg1) {
      const ret = makeMutClosure(arg0, arg1, 16, __wbg_adapter_9);
      return ret;
    };
    imports.wbg.__wbindgen_cast_9ae0607507abb057 = function(arg0) {
      const ret = arg0;
      return ret;
    };
    imports.wbg.__wbindgen_cast_a8bbcf4f01d69eb6 = function(arg0, arg1) {
      const ret = makeClosure(arg0, arg1, 16, __wbg_adapter_6);
      return ret;
    };
    imports.wbg.__wbindgen_cast_cb9088102bce6b30 = function(arg0, arg1) {
      const ret = getArrayU8FromWasm0(arg0, arg1);
      return ret;
    };
    imports.wbg.__wbindgen_cast_d6cd19b81560fd6e = function(arg0) {
      const ret = arg0;
      return ret;
    };
    imports.wbg.__wbindgen_init_externref_table = function() {
      const table = wasm.__wbindgen_export_4;
      const offset = table.grow(4);
      table.set(0, void 0);
      table.set(offset + 0, void 0);
      table.set(offset + 1, null);
      table.set(offset + 2, true);
      table.set(offset + 3, false);
    };
    return imports;
  }
  function __wbg_finalize_init(instance, module2) {
    wasm = instance.exports;
    __wbg_init.__wbindgen_wasm_module = module2;
    cachedDataViewMemory0 = null;
    cachedUint8ArrayMemory0 = null;
    wasm.__wbindgen_start();
    return wasm;
  }
  function initSync(module2) {
    if (wasm !== void 0) return wasm;
    if (typeof module2 !== "undefined") {
      if (Object.getPrototypeOf(module2) === Object.prototype) {
        ({ module: module2 } = module2);
      } else {
        console.warn("using deprecated parameters for `initSync()`; pass a single object instead");
      }
    }
    const imports = __wbg_get_imports();
    if (!(module2 instanceof WebAssembly.Module)) {
      module2 = new WebAssembly.Module(module2);
    }
    const instance = new WebAssembly.Instance(module2, imports);
    return __wbg_finalize_init(instance, module2);
  }
  async function __wbg_init(module_or_path) {
    if (wasm !== void 0) return wasm;
    if (typeof module_or_path !== "undefined") {
      if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
        ({ module_or_path } = module_or_path);
      } else {
        console.warn("using deprecated parameters for the initialization function; pass a single object instead");
      }
    }
    if (typeof module_or_path === "undefined") {
      module_or_path = new URL("alizarin_bg.wasm", import.meta.url);
    }
    const imports = __wbg_get_imports();
    if (typeof module_or_path === "string" || typeof Request === "function" && module_or_path instanceof Request || typeof URL === "function" && module_or_path instanceof URL) {
      module_or_path = fetch(module_or_path);
    }
    const { instance, module: module2 } = await __wbg_load(await module_or_path, imports);
    return __wbg_finalize_init(instance, module2);
  }
  const wasmPkg = Object.freeze(Object.defineProperty({
    __proto__: null,
    GraphHandle,
    OntologyValidator,
    PseudoList: PseudoList$1,
    PseudoNode,
    PseudoValue: PseudoValue$1,
    RegistryHandle,
    ResourceHandle,
    StaticCard,
    StaticCardsXNodesXWidgets,
    StaticConstraint,
    StaticEdge,
    StaticFunctionsXGraphs,
    StaticGraphMeta,
    StaticNode,
    StaticNodegroup,
    StaticPublication,
    StaticResourceMetadata,
    StaticResourceReference,
    StaticResourceSummary,
    StaticTranslatableString,
    TileHandle,
    WASMResourceInstanceWrapper,
    WASMResourceModelWrapper,
    WKRM,
    WasmNodeConfigBoolean,
    WasmNodeConfigConcept,
    WasmNodeConfigDomain,
    WasmNodeConfigManager,
    WasmPopulateResult,
    WasmRdmCache,
    WasmSpan,
    WasmStaticDomainValue,
    addCollectionToGlobalRdmCache,
    addToGlobalRdmCacheFromSkosJson,
    addToGlobalRdmCacheFromSkosXml,
    addedNodeId,
    applyMutationsCreate,
    applyMutationsFromJson,
    applyMutationsWithExtensions,
    applyMutationsWithOntology,
    applyTileTransform,
    batchMergeResources,
    batchTilesToTrees,
    batchTreesToTiles,
    buildAliasToCollectionMap,
    buildGraphFromCsv,
    buildGraphFromCsvWithOntology,
    buildGraphFromInstructions,
    buildGraphFromModelCsvs: buildGraphFromModelCsvs$1,
    buildPrebuildExport,
    buildResourcesFromBusinessCsv: buildResourcesFromBusinessCsv$1,
    buildTreeFromTiles,
    cachedConceptValue: cachedConceptValue$1,
    cardsToTree,
    clearGlobalRdmCache,
    clearLoadedValueCaches: clearLoadedValueCaches$1,
    clearRdmNamespace,
    clearRscvTimings,
    collectionToSkosXml,
    collectionsForTree,
    collectionsToSkosXml,
    composeCollectionsFromCsvInGlobalRdmCache,
    composeCollectionsInGlobalRdmCache,
    composeResourceLayers: composeResourceLayers$1,
    constructStatic,
    default: __wbg_init,
    describeField,
    describeFieldGroup,
    exportAllGraphs,
    exportGraphs,
    extensionCacheEntry: extensionCacheEntry$1,
    extensionCoerce,
    extensionRenderDisplay,
    extensionResolveMarkers,
    findNeededCollections,
    foldMayMatch,
    generateCollectionUuid,
    generateConceptUuid,
    generateUuidV5,
    generateValueUuid,
    getCurrentLanguage: getCurrentLanguage$1,
    getDefaultConfigKeys,
    getDefaultResolvableDatatypes,
    getDescriptorLanguages,
    getGlobalRdmCache,
    getGraphJson,
    getGraphSchema,
    getMutationSchema,
    getRdmNamespace,
    getRdmNamespaceRaw,
    getRegisteredExtensionHandlers,
    getRegisteredExtensionMutations,
    getRegisteredGraphIds,
    getRscvTimings,
    getWidgetForDatatype,
    globalRdmConceptPrefLabel,
    globalRdmGetCollectionIds,
    globalRdmGetParentId,
    globalRdmHasCollection,
    globalRdmLookupLabel,
    globalRdmLookupValue,
    graftedId,
    hasDeriveProvider,
    hasDisplayRenderer,
    hasExtensionHandler,
    hasExtensionMutation,
    hasGlobalRdmCache,
    hasRdmNamespace,
    initSync,
    isListDatatype,
    isValidUuid,
    labelsToDeterministicString,
    listDatatypes,
    main,
    mergeResources,
    newWASMResourceInstanceWrapperForModel,
    newWASMResourceInstanceWrapperForResource,
    nodeDefinition,
    nodeDefinitionFingerprint,
    orphanedTiles,
    overrideDescriptorTemplate,
    parseRdmNamespace,
    parseSkosXml,
    parseSkosXmlToCollection,
    planRealignment,
    planRealignmentWithOntology,
    printRscvTimings,
    proposeConceptMap,
    quantizeEdtf,
    registerDeriveProvider,
    registerExtensionHandler,
    registerExtensionMutation,
    registerGraph,
    registerListDatatype,
    registerWidget,
    registerWidgetForDatatype,
    registeredWidgets,
    removeFromGlobalRdmCache,
    renderMarkdownFragment,
    resourceLifecycleState: resourceLifecycleState$1,
    setCurrentLanguage: setCurrentLanguage$1,
    setDescriptorLanguages,
    setGlobalRdmCache,
    setRdmNamespace,
    staticResourceFromSummary,
    summariesFromBusinessDataJson,
    summaryToMetadata,
    tilesToTree,
    transitionResourceLifecycle: transitionResourceLifecycle$1,
    treeToTiles,
    undecidedValues,
    unregisterExtensionHandler,
    unregisterExtensionMutation,
    updateCollectionInGlobalRdmCache,
    updateCollectionNestedInGlobalRdmCache,
    validateConceptValues,
    validateModelCsvs: validateModelCsvs$1,
    widgetMappings
  }, Symbol.toStringTag, {
    value: "Module"
  }));
  function generateId(length) {
    const chars = "0123456789abcdef";
    let result = "";
    for (let i = 0; i < length; i++) {
      result += chars[Math.floor(Math.random() * chars.length)];
    }
    return result;
  }
  function generateTraceId() {
    return generateId(32);
  }
  function generateSpanId() {
    return generateId(16);
  }
  function now() {
    if (typeof performance !== "undefined" && performance.now) {
      return performance.now();
    }
    return Date.now();
  }
  class SpanStack {
    constructor() {
      __publicField(this, "stack", []);
    }
    push(span) {
      this.stack.push(span);
    }
    pop() {
      return this.stack.pop();
    }
    current() {
      return this.stack[this.stack.length - 1];
    }
  }
  const spanStack = new SpanStack();
  class Span {
    constructor(name, tracer, parentContext, attributes) {
      __publicField(this, "data");
      __publicField(this, "ended", false);
      __publicField(this, "tracer");
      this.tracer = tracer;
      this.data = {
        name,
        context: {
          traceId: (parentContext == null ? void 0 : parentContext.traceId) ?? generateTraceId(),
          spanId: generateSpanId(),
          parentSpanId: parentContext == null ? void 0 : parentContext.spanId
        },
        startTime: now(),
        attributes: attributes ?? {},
        status: "unset",
        events: []
      };
    }
    get context() {
      return this.data.context;
    }
    get name() {
      return this.data.name;
    }
    setAttribute(key, value) {
      if (!this.ended) {
        this.data.attributes[key] = value;
      }
      return this;
    }
    setAttributes(attributes) {
      if (!this.ended) {
        Object.assign(this.data.attributes, attributes);
      }
      return this;
    }
    addEvent(name, attributes) {
      if (!this.ended) {
        this.data.events.push({
          name,
          timestamp: now(),
          attributes
        });
      }
      return this;
    }
    setStatus(status, message) {
      if (!this.ended) {
        this.data.status = status;
        if (message) {
          this.data.attributes["status.message"] = message;
        }
      }
      return this;
    }
    recordException(error) {
      if (!this.ended) {
        this.addEvent("exception", {
          "exception.type": error.name,
          "exception.message": error.message,
          "exception.stacktrace": error.stack
        });
        this.setStatus("error", error.message);
      }
      return this;
    }
    end() {
      if (this.ended) return;
      this.ended = true;
      this.data.endTime = now();
      this.data.duration = this.data.endTime - this.data.startTime;
      if (spanStack.current() === this) {
        spanStack.pop();
      }
      this.tracer.onSpanEnd(this.data);
    }
    getData() {
      return {
        ...this.data
      };
    }
  }
  class Tracer {
    constructor(name, version2) {
      __publicField(this, "name");
      __publicField(this, "version");
      __publicField(this, "exporters", []);
      __publicField(this, "pendingSpans", []);
      __publicField(this, "batchSize", 100);
      __publicField(this, "flushIntervalMs", 5e3);
      __publicField(this, "flushTimer");
      this.name = name;
      this.version = version2;
    }
    addExporter(exporter) {
      this.exporters.push(exporter);
      return this;
    }
    startSpan(name, attributes) {
      const parentSpan = spanStack.current();
      const span = new Span(name, this, parentSpan == null ? void 0 : parentSpan.context, attributes);
      return span;
    }
    startActiveSpan(name, fnOrAttributes, maybeFn) {
      let fn;
      let attributes;
      if (typeof fnOrAttributes === "function") {
        fn = fnOrAttributes;
      } else {
        attributes = fnOrAttributes;
        fn = maybeFn;
      }
      const span = this.startSpan(name, attributes);
      spanStack.push(span);
      try {
        const result = fn(span);
        if (result instanceof Promise) {
          return result.then((value) => {
            span.setStatus("ok");
            span.end();
            return value;
          }).catch((error) => {
            span.recordException(error);
            span.end();
            throw error;
          });
        }
        span.setStatus("ok");
        span.end();
        return result;
      } catch (error) {
        span.recordException(error);
        span.end();
        throw error;
      }
    }
    onSpanEnd(spanData) {
      spanData.attributes["tracer.name"] = this.name;
      if (this.version) {
        spanData.attributes["tracer.version"] = this.version;
      }
      this.pendingSpans.push(spanData);
      if (this.pendingSpans.length >= this.batchSize) {
        this.flush();
      } else if (!this.flushTimer) {
        this.flushTimer = setTimeout(() => this.flush(), this.flushIntervalMs);
      }
    }
    flush() {
      if (this.flushTimer) {
        clearTimeout(this.flushTimer);
        this.flushTimer = void 0;
      }
      if (this.pendingSpans.length === 0) return;
      const spans = this.pendingSpans;
      this.pendingSpans = [];
      for (const exporter of this.exporters) {
        try {
          exporter(spans);
        } catch (e) {
          console.error("Exporter error:", e);
        }
      }
    }
    getCurrentSpan() {
      return spanStack.current();
    }
  }
  class TracerProvider {
    constructor() {
      __publicField(this, "tracers", /* @__PURE__ */ new Map());
      __publicField(this, "globalExporters", []);
    }
    getTracer(name, version2) {
      const key = `${name}@${version2 ?? "unknown"}`;
      if (!this.tracers.has(key)) {
        const tracer = new Tracer(name, version2);
        for (const exporter of this.globalExporters) {
          tracer.addExporter(exporter);
        }
        this.tracers.set(key, tracer);
      }
      return this.tracers.get(key);
    }
    addGlobalExporter(exporter) {
      this.globalExporters.push(exporter);
      for (const tracer of this.tracers.values()) {
        tracer.addExporter(exporter);
      }
      return this;
    }
    flushAll() {
      for (const tracer of this.tracers.values()) {
        tracer.flush();
      }
    }
  }
  const globalProvider = new TracerProvider();
  function getTracer(name, version2) {
    return globalProvider.getTracer(name, version2);
  }
  function addGlobalExporter(exporter) {
    globalProvider.addGlobalExporter(exporter);
  }
  function flushAll() {
    globalProvider.flushAll();
  }
  function consoleExporter(spans) {
    var _a2;
    console.log("=== Trace Spans ===");
    for (const span of spans) {
      const indent = span.context.parentSpanId ? "  " : "";
      console.log(`${indent}[${span.name}] ${(_a2 = span.duration) == null ? void 0 : _a2.toFixed(2)}ms`, span.status !== "unset" ? `(${span.status})` : "", Object.keys(span.attributes).length > 2 ? span.attributes : "");
    }
  }
  class SummaryExporter {
    constructor() {
      __publicField(this, "stats", /* @__PURE__ */ new Map());
      __publicField(this, "export", (spans) => {
        for (const span of spans) {
          const duration = span.duration ?? 0;
          const existing = this.stats.get(span.name);
          if (existing) {
            existing.count++;
            existing.totalMs += duration;
            existing.minMs = Math.min(existing.minMs, duration);
            existing.maxMs = Math.max(existing.maxMs, duration);
          } else {
            this.stats.set(span.name, {
              count: 1,
              totalMs: duration,
              minMs: duration,
              maxMs: duration
            });
          }
        }
      });
    }
    getSummary() {
      const result = /* @__PURE__ */ new Map();
      for (const [name, stats] of this.stats) {
        result.set(name, {
          ...stats,
          avgMs: stats.count > 0 ? stats.totalMs / stats.count : 0
        });
      }
      return result;
    }
    printSummary(label = "") {
      console.log(`=== Timing Summary ${label} ===`);
      const entries = [
        ...this.stats.entries()
      ].sort((a, b) => b[1].totalMs - a[1].totalMs);
      for (const [name, stats] of entries) {
        const avg = stats.count > 0 ? stats.totalMs / stats.count : 0;
        console.log(`${name}: count=${stats.count}, total=${stats.totalMs.toFixed(2)}ms, avg=${avg.toFixed(2)}ms, min=${stats.minMs.toFixed(2)}ms, max=${stats.maxMs.toFixed(2)}ms`);
      }
    }
    reset() {
      this.stats.clear();
    }
    mergeStats(stats, prefix = "") {
      const entries = stats instanceof Map ? stats.entries() : Object.entries(stats);
      for (const [name, stat] of entries) {
        const fullName = prefix + name;
        const existing = this.stats.get(fullName);
        if (existing) {
          existing.count += stat.count;
          existing.totalMs += stat.totalMs;
          existing.minMs = Math.min(existing.minMs, stat.minMs);
          existing.maxMs = Math.max(existing.maxMs, stat.maxMs);
        } else {
          this.stats.set(fullName, {
            count: stat.count,
            totalMs: stat.totalMs,
            minMs: stat.minMs,
            maxMs: stat.maxMs
          });
        }
      }
    }
  }
  function collectWasmPerformanceEntries(tracer) {
    if (typeof performance === "undefined" || !performance.getEntriesByType) {
      return;
    }
    const measures = performance.getEntriesByType("measure");
    for (const measure of measures) {
      if (!measure.name.startsWith("alizarin:")) {
        continue;
      }
      const spanName = measure.name.replace("alizarin:", "");
      const span = tracer.startSpan(spanName);
      if (measure.detail && typeof measure.detail === "object") {
        span.setAttributes(measure.detail);
      }
      const spanData = span.getData();
      spanData.startTime = measure.startTime;
      spanData.endTime = measure.startTime + measure.duration;
      spanData.duration = measure.duration;
      spanData.attributes["source"] = "wasm";
      span.end();
    }
    for (const measure of measures) {
      if (measure.name.startsWith("alizarin:")) {
        performance.clearMeasures(measure.name);
      }
    }
  }
  function traced(name, fn, tracer) {
    const t = tracer ?? getTracer("alizarin");
    return ((...args) => {
      return t.startActiveSpan(name, (span) => {
        span.setAttribute("args.count", args.length);
        return fn(...args);
      });
    });
  }
  async function timed(name, fn, tracer) {
    const t = tracer ?? getTracer("alizarin");
    return t.startActiveSpan(name, async (_span) => {
      const result = await fn();
      return result;
    });
  }
  let _getRscvTimings = null;
  let _getAlizarinTimingStats = null;
  let _getWasmTimings = null;
  function registerRustTimingGetter(getter) {
    _getRscvTimings = getter;
  }
  function registerAlizarinTimingGetter(getter) {
    _getAlizarinTimingStats = getter;
  }
  function registerWasmTimingGetter(getter) {
    _getWasmTimings = getter;
  }
  function collectAllTimings(exporter) {
    if (_getRscvTimings) {
      try {
        const rustTimings = _getRscvTimings();
        if (rustTimings && rustTimings.size > 0) {
          const rustStats = {};
          rustTimings.forEach((value, key) => {
            rustStats[key] = {
              count: value.count || 0,
              totalMs: value.totalMs || 0,
              minMs: value.minMs || 0,
              maxMs: value.maxMs || 0
            };
          });
          exporter.mergeStats(rustStats, "rust: ");
        }
      } catch (e) {
        console.warn("Failed to collect Rust timings:", e);
      }
    }
    if (_getAlizarinTimingStats) {
      try {
        const jsTimings = _getAlizarinTimingStats();
        if (jsTimings) {
          const jsStats = {};
          if (jsTimings.wasmCalls > 0) {
            jsStats["wasm calls"] = {
              count: jsTimings.wasmCalls,
              totalMs: jsTimings.wasmTotalMs,
              minMs: jsTimings.wasmTotalMs / jsTimings.wasmCalls,
              maxMs: jsTimings.wasmTotalMs / jsTimings.wasmCalls
            };
          }
          if (jsTimings.wrapCalls > 0) {
            jsStats["wrap calls"] = {
              count: jsTimings.wrapCalls,
              totalMs: jsTimings.wrapTotalMs,
              minMs: jsTimings.wrapTotalMs / jsTimings.wrapCalls,
              maxMs: jsTimings.wrapTotalMs / jsTimings.wrapCalls
            };
          }
          if (Object.keys(jsStats).length > 0) {
            exporter.mergeStats(jsStats, "alizarin: ");
          }
        }
      } catch (e) {
        console.warn("Failed to collect alizarin JS timings:", e);
      }
    }
    if (_getWasmTimings) {
      try {
        const wasmTimings = _getWasmTimings();
        if (wasmTimings && wasmTimings.size > 0) {
          const wasmStats = {};
          wasmTimings.forEach((value, key) => {
            wasmStats[key] = {
              count: value.count || 0,
              totalMs: value.totalMs || 0,
              minMs: value.minMs || 0,
              maxMs: value.maxMs || 0
            };
          });
          exporter.mergeStats(wasmStats, "js: ");
        }
      } catch (e) {
        console.warn("Failed to collect detailed WASM timings:", e);
      }
    }
  }
  index = Object.freeze(Object.defineProperty({
    __proto__: null,
    Span,
    SummaryExporter,
    Tracer,
    addGlobalExporter,
    collectAllTimings,
    collectWasmPerformanceEntries,
    consoleExporter,
    flushAll,
    getTracer,
    registerAlizarinTimingGetter,
    registerRustTimingGetter,
    registerWasmTimingGetter,
    timed,
    traced
  }, Symbol.toStringTag, {
    value: "Module"
  }));
  let wasmURL = (() => {
    try {
      return new URL("alizarin_bg.wasm", import.meta.url).href;
    } catch {
      return "alizarin_bg.wasm";
    }
  })();
  setWasmURL = function(url) {
    if (wasmInitialized) {
      throw new Error("Cannot set WASM URL after initialization");
    }
    wasmURL = url;
  };
  let wasmInitialized = false;
  let _globalWasmRdmCache = null;
  function getGlobalWasmRdmCache() {
    if (!wasmInitialized) {
      throw new Error("WASM not initialized. Call initWasm() first.");
    }
    if (!_globalWasmRdmCache) {
      _globalWasmRdmCache = new WasmRdmCache();
    }
    return _globalWasmRdmCache;
  }
  ensureWasmRdmCache = async function() {
    if (!wasmInitialized) {
      await initWasm();
    }
    return getGlobalWasmRdmCache();
  };
  function patchStringLikePrototype(proto) {
    const stringProto = String.prototype;
    const protoRecord = proto;
    for (const method of Object.getOwnPropertyNames(stringProto)) {
      if (typeof stringProto[method] === "function" && !(method in protoRecord) && method !== "constructor") {
        protoRecord[method] = function(...args) {
          const str = this.toString();
          return str[method] instanceof Function ? str[method](...args) : str[method];
        };
      }
    }
    Object.defineProperty(proto, "length", {
      get() {
        return this.toString().length;
      },
      configurable: true
    });
    if (!("valueOf" in protoRecord)) {
      protoRecord["valueOf"] = function() {
        return this.toString();
      };
    }
  }
  function applyPrototypePatches() {
    patchStringLikePrototype(StaticTranslatableString.prototype);
  }
  async function initWasm() {
    var _a2, _b2, _c2;
    if (!wasmInitialized) {
      if (getBackend() === "napi" || typeof process !== "undefined" && ((_b2 = (_a2 = process.env) == null ? void 0 : _a2.ALIZARIN_BACKEND) == null ? void 0 : _b2.toLowerCase()) === "napi") {
        console.debug("[alizarin] Skipping WASM init (NAPI backend active)");
        return;
      }
      try {
        new StaticTranslatableString("test");
        console.debug("[alizarin] WASM already available from another module instance");
        wasmInitialized = true;
        setWasmModule(wasmPkg);
        return;
      } catch {
      }
      if (typeof process !== "undefined" && ((_c2 = process.versions) == null ? void 0 : _c2.node) && typeof window === "undefined") {
        try {
          console.debug("[alizarin] Initializing WASM in Node.js environment");
          if (wasmURL.startsWith("data:")) {
            const base64Data = wasmURL.slice(wasmURL.indexOf(",") + 1);
            const wasmBuffer2 = Buffer.from(base64Data, "base64");
            initSync({
              module: wasmBuffer2
            });
            wasmInitialized = true;
            setWasmModule(wasmPkg);
            console.debug("[alizarin] WASM initialized from inline data URI in Node.js");
            applyPrototypePatches();
            registerRustTimingGetter(getRscvTimings);
            return;
          }
          const fs = await import("fs").then(async (m) => {
            await m.__tla;
            return m;
          });
          const path = await import("path").then(async (m) => {
            await m.__tla;
            return m;
          });
          const { fileURLToPath } = await import("url").then(async (m) => {
            await m.__tla;
            return m;
          });
          const moduleDir = path.dirname(fileURLToPath(import.meta.url));
          const possiblePaths = [
            path.join(moduleDir, "../pkg", "alizarin_bg.wasm"),
            path.join(process.cwd(), "pkg", "alizarin_bg.wasm"),
            path.join(moduleDir, "alizarin/pkg", "alizarin_bg.wasm"),
            path.join(moduleDir, "../../pkg", "alizarin_bg.wasm"),
            path.join(moduleDir, "../../../pkg", "alizarin_bg.wasm"),
            path.join(moduleDir, "alizarin_bg.wasm"),
            path.join(moduleDir, "../dist", "alizarin_bg.wasm")
          ];
          let wasmPath;
          for (const candidate of possiblePaths) {
            if (fs.existsSync(candidate)) {
              wasmPath = candidate;
              break;
            }
          }
          if (!wasmPath) {
            const error = new Error(`Could not find alizarin_bg.wasm in any of these locations:
${possiblePaths.map((p) => `  - ${p}`).join("\n")}`);
            console.error("[alizarin]", error.message);
            throw error;
          }
          const wasmBuffer = fs.readFileSync(wasmPath);
          try {
            initSync({
              module: wasmBuffer
            });
            wasmInitialized = true;
            setWasmModule(wasmPkg);
            console.debug("[alizarin] WASM initialized successfully in Node.js");
          } catch (initError) {
            const initMsg = initError instanceof Error ? initError.message : String(initError);
            if (initMsg.includes("memory already initialized") || initMsg.includes("unreachable")) {
              console.debug("[alizarin] WASM already initialized (detected during initSync), continuing");
              wasmInitialized = true;
              setWasmModule(wasmPkg);
              return;
            }
            throw initError;
          }
        } catch (error) {
          const errorMsg = error instanceof Error ? error.message : String(error);
          if (errorMsg.includes("memory already initialized") || errorMsg.includes("unreachable")) {
            console.debug("[alizarin] WASM already initialized (from another import), continuing");
            wasmInitialized = true;
            setWasmModule(wasmPkg);
            return;
          }
          console.error("Failed to initialize WASM in Node.js:", error);
          throw error;
        }
      } else {
        if (wasmURL === "data:," || wasmURL === "") {
          throw new Error("[alizarin] WASM URL not configured");
        }
        console.debug("[alizarin] Initializing WASM in browser environment", {
          wasmURL
        });
        try {
          await __wbg_init({
            module_or_path: wasmURL
          });
          console.debug("[alizarin] WASM initialized successfully in browser");
        } catch (error) {
          console.debug("[alizarin] Failed to initialize WASM in browser:", error);
          throw error;
        }
      }
      applyPrototypePatches();
      registerRustTimingGetter(getRscvTimings);
      wasmInitialized = true;
      setWasmModule(wasmPkg);
    }
  }
  _parseSkosXml = function(xmlContent, baseUri) {
    if (getBackend() === "napi") {
      const napi = getNapiModule();
      if (napi == null ? void 0 : napi.parseSkosXml) return napi.parseSkosXml(xmlContent, baseUri || "http://localhost/");
      throw new Error("parseSkosXml not available in NAPI binary");
    }
    return parseSkosXml(xmlContent, baseUri || "http://localhost/");
  };
  _parseSkosXmlToCollection = function(xmlContent, baseUri) {
    if (getBackend() === "napi") {
      const napi = getNapiModule();
      if (napi == null ? void 0 : napi.parseSkosXmlToCollection) return napi.parseSkosXmlToCollection(xmlContent, baseUri || "http://localhost/");
      throw new Error("parseSkosXmlToCollection not available in NAPI binary");
    }
    return parseSkosXmlToCollection(xmlContent, baseUri || "http://localhost/");
  };
  _collectionToSkosXml = function(collection, baseUri) {
    const uri = baseUri || "http://localhost/";
    if (getBackend() === "napi") {
      const napi = getNapiModule();
      if (napi == null ? void 0 : napi.collectionToSkosXml) return napi.collectionToSkosXml(collection, uri);
      throw new Error("collectionToSkosXml not available in NAPI binary");
    }
    return collectionToSkosXml(collection, uri);
  };
  _collectionsToSkosXml = function(collections, baseUri) {
    const uri = baseUri || "http://localhost/";
    if (getBackend() === "napi") {
      const napi = getNapiModule();
      if (napi == null ? void 0 : napi.collectionsToSkosXml) return napi.collectionsToSkosXml(collections, uri);
      throw new Error("collectionsToSkosXml not available in NAPI binary");
    }
    return collectionsToSkosXml(collections, uri);
  };
  class StaticNodeConfigBoolean {
    constructor(wasmConfig) {
      __publicField(this, "_wasm");
      this._wasm = wasmConfig;
    }
    get i18n_properties() {
      return [];
    }
    get falseLabel() {
      return this._wasm.falseLabel;
    }
    get trueLabel() {
      return this._wasm.trueLabel;
    }
  }
  class StaticNodeConfigConcept {
    constructor(wasmConfig) {
      __publicField(this, "_wasm");
      this._wasm = wasmConfig;
    }
    get rdmCollection() {
      return this._wasm.rdmCollection;
    }
  }
  const extensionAdapters = /* @__PURE__ */ new Map();
  registerNodeConfigAdapter = function(datatype, adapter) {
    extensionAdapters.set(datatype, adapter);
  };
  class StaticNodeConfigDomain {
    constructor(wasmConfig) {
      __publicField(this, "_wasm");
      __publicField(this, "_optionsCache", null);
      this._wasm = wasmConfig;
    }
    get i18n_config() {
      return {};
    }
    get options() {
      if (!this._optionsCache) {
        this._optionsCache = this._wasm.options.map((opt) => new StaticDomainValue({
          id: opt.id,
          selected: opt.selected,
          text: opt.text
        }));
      }
      return this._optionsCache;
    }
    getSelected() {
      const wasmSelected = this._wasm.getSelected();
      if (!wasmSelected) return void 0;
      return new StaticDomainValue({
        id: wasmSelected.id,
        selected: wasmSelected.selected,
        text: wasmSelected.text
      });
    }
    valueFromId(id) {
      const wasmValue = this._wasm.valueFromId(id);
      if (!wasmValue) return void 0;
      return new StaticDomainValue({
        id: wasmValue.id,
        selected: wasmValue.selected,
        text: wasmValue.text
      });
    }
  }
  class NodeConfigManager {
    constructor() {
      __publicField(this, "_backendManager", null);
      __publicField(this, "_cache", /* @__PURE__ */ new Map());
      __publicField(this, "_graphsLoaded", /* @__PURE__ */ new Set());
    }
    getBackendManager() {
      if (!this._backendManager) {
        if (getBackend() === "napi") {
          const napi = globalThis.__alizarin_napi;
          if (napi) {
            this._backendManager = new napi.NapiNodeConfigManager();
          } else {
            this._backendManager = new WasmNodeConfigManager();
          }
        } else {
          this._backendManager = new WasmNodeConfigManager();
        }
      }
      return this._backendManager;
    }
    get wasmManager() {
      return this.getBackendManager();
    }
    loadFromGraph(graph) {
      const graphId = graph.graphId;
      if (this._graphsLoaded.has(graphId)) return;
      const mgr = this.getBackendManager();
      if (typeof mgr.fromGraph === "function") {
        mgr.fromGraph(graph.handle);
      } else if (typeof mgr.buildFromGraph === "function") {
        mgr.buildFromGraph(graph.handle);
      } else if (typeof mgr.buildFromGraphJson === "function") {
        mgr.buildFromGraphJson(safeStringify(graph.toJSON()));
      }
      this._graphsLoaded.add(graphId);
    }
    retrieve(node) {
      const { nodeId: nodeid, datatype } = node;
      if (this._cache.has(nodeid)) {
        return this._cache.get(nodeid) ?? null;
      }
      const mgr = this.getBackendManager();
      const config = typeof mgr.hasConfig === "function" && mgr.hasConfig(nodeid) ? this.getConfigFromWasm(nodeid, datatype) : null;
      this._cache.set(nodeid, config);
      return config;
    }
    getConfigFromWasm(nodeid, datatype) {
      const wasmManager = this.getBackendManager();
      switch (datatype) {
        case "boolean": {
          const wasm2 = wasmManager.getBoolean(nodeid);
          return wasm2 ? new StaticNodeConfigBoolean(wasm2) : null;
        }
        case "domain-value":
        case "domain-value-list": {
          const wasm2 = wasmManager.getDomain(nodeid);
          return wasm2 ? new StaticNodeConfigDomain(wasm2) : null;
        }
        case "concept":
        case "concept-list": {
          const wasm2 = wasmManager.getConcept(nodeid);
          return wasm2 ? new StaticNodeConfigConcept(wasm2) : null;
        }
        default: {
          const adapter = extensionAdapters.get(datatype);
          const config = adapter ? wasmManager.getExtensionConfig(nodeid) : null;
          return config ? adapter(config) : null;
        }
      }
    }
    clear() {
      this._cache.clear();
      this._graphsLoaded.clear();
      if (this._backendManager && typeof this._backendManager.clear === "function") {
        this._backendManager.clear();
      }
    }
    hasGraph(graphId) {
      return this._graphsLoaded.has(graphId);
    }
  }
  nodeConfigManager = new NodeConfigManager();
  nodeConfig = Object.freeze(Object.defineProperty({
    __proto__: null,
    NodeConfigManager,
    StaticNodeConfigBoolean,
    StaticNodeConfigConcept,
    StaticNodeConfigDomain,
    nodeConfigManager,
    registerNodeConfigAdapter
  }, Symbol.toStringTag, {
    value: "Module"
  }));
  _a = Symbol.toPrimitive;
  const _ResourceInstanceViewModel = class _ResourceInstanceViewModel {
    constructor(id, modelWrapper, instanceWrapperFactory, cacheEntry) {
      __publicField(this, "_");
      __publicField(this, "$");
      __publicField(this, "__");
      __publicField(this, "__parentPseudo");
      __publicField(this, "__cacheEntry", null);
      __publicField(this, "id");
      __publicField(this, "then");
      __publicField(this, _a);
      __publicField(this, "gm");
      __publicField(this, "describeField", () => this.__parentPseudo ? this.__parentPseudo.describeField() : null);
      __publicField(this, "describeFieldGroup", () => this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null);
      this.id = id;
      this.$ = instanceWrapperFactory ? instanceWrapperFactory(this) : null;
      this.__ = modelWrapper;
      if (cacheEntry instanceof ResourceInstanceCacheEntry) {
        this.__cacheEntry = cacheEntry;
      }
      return new Proxy(this, {
        set: (object, key, value) => {
          const k = typeof key === "symbol" ? key.description || "" : key;
          if (key in object) {
            object[key] = value;
          } else if (k in object || k.startsWith("__")) {
            object[k] = value;
          } else if (object.$) {
            object.$.assign(null, null, k, value);
          } else {
            void this.retrieve().then(() => {
              if (!object.$) {
                throw new Error("Could not retrieve resource");
              }
              object.$.assign(null, null, k, value);
            });
          }
          return true;
        },
        get: (object, key) => {
          const k = typeof key === "symbol" ? key.description || "" : key;
          if (key in object) {
            return object[key];
          } else if (k in object || k.startsWith("__")) {
            return object[k];
          }
          return new AttrPromise(async (resolve) => {
            if (!object.$) {
              await this.retrieve();
              if (!object.$) {
                throw new Error("Could not retrieve resource");
              }
            }
            const p = object.$.getOrmAttribute(k);
            return p.then((v) => {
              return resolve(v);
            });
          });
        }
      });
    }
    toString() {
      if (!this.__) {
        return `[Resource:${this.id}]`;
      }
      return `[${this.__.wkrm.modelClassName}:${this.id ?? "-"}]`;
    }
    $commit() {
      if (!this.$) {
        throw Error("Nothing to commit: this resource hasn't been retrieved");
      }
      return this.$.commitEdits();
    }
    $discard() {
      var _a2;
      (_a2 = this.$) == null ? void 0 : _a2.discardEdits();
    }
    async getName(retrieveIfNeeded = false) {
      var _a2;
      return ((_a2 = await this.getDescriptors(retrieveIfNeeded)) == null ? void 0 : _a2.name) ?? null;
    }
    async getSlug(retrieveIfNeeded = false) {
      var _a2;
      return ((_a2 = await this.getDescriptors(retrieveIfNeeded)) == null ? void 0 : _a2.slug) ?? null;
    }
    async getDescription(retrieveIfNeeded = false) {
      var _a2;
      return ((_a2 = await this.getDescriptors(retrieveIfNeeded)) == null ? void 0 : _a2.description) ?? null;
    }
    async getMapPopup(retrieveIfNeeded = false) {
      var _a2;
      return ((_a2 = await this.getDescriptors(retrieveIfNeeded)) == null ? void 0 : _a2.mapPopup) ?? null;
    }
    async getDescriptors(retrieveIfNeeded = false) {
      var _a2;
      if (this.$) {
        return this.$.getDescriptors();
      }
      if ((_a2 = this.__cacheEntry) == null ? void 0 : _a2.descriptors) {
        return new ResourceDescriptors(this.__cacheEntry.descriptors);
      }
      if (retrieveIfNeeded) {
        const [iw] = await this.retrieve();
        if (iw) {
          return iw.getDescriptors();
        }
      }
      return void 0;
    }
    async __has(key) {
      if (!this.$) {
        return void 0;
      }
      return (await this.$.getRootViewModel() || /* @__PURE__ */ new Map()).__has(key);
    }
    async __asTileData() {
      return {
        resourceId: this.id
      };
    }
    async forJson(cascade = false) {
      const forJsonStart = performance.now();
      let rootJson = null;
      if (cascade) {
        let t0 = performance.now();
        if (!this.$) {
          await this.retrieve();
          if (!this.$) {
            throw new Error("Could not retrieve resource");
          }
        }
        recordNativeTiming("forJson: retrieve check", performance.now() - t0);
        t0 = performance.now();
        if (!this.$.handle.tilesLoaded()) {
          await this.$.ensureTilesLoaded();
        }
        rootJson = this.$.handle.toJson();
        recordNativeTiming("forJson: toJson", performance.now() - t0);
      }
      recordNativeTiming("forJson total (viewModels)", performance.now() - forJsonStart);
      if (!cascade && this.__cacheEntry) {
        return {
          type: this.__cacheEntry.type,
          graphId: this.__cacheEntry.graphId,
          id: this.__cacheEntry.id,
          title: this.__cacheEntry.title || void 0,
          descriptors: this.__cacheEntry.descriptors || void 0,
          meta: this.__cacheEntry.meta || void 0,
          root: rootJson
        };
      } else if (this.__) {
        return {
          type: this.__.wkrm.modelClassName,
          graphId: this.__.wkrm.graphId,
          id: this.id,
          title: void 0,
          descriptors: void 0,
          meta: void 0,
          root: rootJson
        };
      } else {
        return {
          type: "(unknown)",
          graphId: "",
          id: this.id,
          title: void 0,
          descriptors: void 0,
          meta: void 0,
          root: rootJson
        };
      }
    }
    async forDisplayJson(cascade = false, language) {
      const forJsonStart = performance.now();
      let rootJson = null;
      if (cascade) {
        let t0 = performance.now();
        if (!this.$) {
          await this.retrieve();
          if (!this.$) {
            throw new Error("Could not retrieve resource");
          }
        }
        recordNativeTiming("forDisplayJson: retrieve check", performance.now() - t0);
        const lang = language || DEFAULT_LANGUAGE;
        const rdmCache = getBackend() === "napi" ? getRdmCache() : getGlobalWasmRdmCache();
        const ncm = nodeConfigManager.wasmManager;
        t0 = performance.now();
        if (!this.$.handle.tilesLoaded()) {
          await this.$.ensureTilesLoaded();
        }
        rootJson = this.$.handle.toDisplayJson(rdmCache, ncm, lang, staticStore.registry.handle);
        recordNativeTiming("forDisplayJson: toDisplayJson", performance.now() - t0);
      }
      recordNativeTiming("forDisplayJson total (viewModels)", performance.now() - forJsonStart);
      if (!cascade && this.__cacheEntry) {
        return {
          type: this.__cacheEntry.type,
          graphId: this.__cacheEntry.graphId,
          id: this.__cacheEntry.id,
          title: this.__cacheEntry.title || void 0,
          descriptors: this.__cacheEntry.descriptors || void 0,
          meta: this.__cacheEntry.meta || void 0,
          root: rootJson
        };
      } else if (this.__) {
        return {
          type: this.__.wkrm.modelClassName,
          graphId: this.__.wkrm.graphId,
          id: this.id,
          title: void 0,
          descriptors: void 0,
          meta: void 0,
          root: rootJson
        };
      } else {
        return {
          type: "(unknown)",
          graphId: "",
          id: this.id,
          title: void 0,
          descriptors: void 0,
          meta: void 0,
          root: rootJson
        };
      }
    }
    async retrieve() {
      let iw;
      let mw;
      if (viewContext.graphManager) {
        const replacement = await viewContext.graphManager.getResource(this.id, true);
        iw = replacement.$;
        mw = replacement.__;
      } else {
        throw new Error("Cannot traverse resource relationships without a GraphManager");
      }
      this.$ = iw;
      this.__ = mw;
      return [
        iw,
        mw
      ];
    }
    static async __create(tile, node, value, cacheEntry) {
      let val = value;
      if (tile) {
        if (value !== null) {
          if (!value) {
            val = null;
          } else if (value instanceof Promise) {
            return value.then((value2) => {
              return _ResourceInstanceViewModel.__create(tile, node, value2, cacheEntry);
            });
          } else if (typeof value == "string") {
            if (/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.exec(value)) {
              val = value;
            } else {
              throw new Error(`Set resource instances using id, not strings in node ${node.alias}: ${value}`);
            }
          } else if (value instanceof Object && value.resourceId) {
            val = value.resourceId;
          } else if (value instanceof Map && value.get("resourceId")) {
            val = value.get("resourceId");
          } else if (value instanceof Array && value.length < 2) {
            if (value.length == 1) {
              return _ResourceInstanceViewModel.__create(tile, node, value[0], cacheEntry);
            }
          } else {
            throw new Error("Could not set resource instance from this data");
          }
        }
      }
      if (!tile || !val) {
        return null;
      }
      const related = cacheEntry ? null : staticStore.registry.relatedEntry(val);
      const entry = cacheEntry ?? (related ? new ResourceInstanceCacheEntry({
        meta: related.meta ?? void 0,
        id: related.id,
        type: related.type,
        graphId: related.graphId,
        title: related.title ?? null,
        descriptors: related.descriptors ?? null
      }) : null);
      const str = new _ResourceInstanceViewModel(val, null, null, entry);
      return str;
    }
  };
  let ResourceInstanceViewModel = _ResourceInstanceViewModel;
  class ResourceInstanceListViewModel extends Array {
    constructor() {
      super(...arguments);
      __publicField(this, "_");
      __publicField(this, "__parentPseudo");
      __publicField(this, "describeField", () => this.__parentPseudo ? this.__parentPseudo.describeField() : null);
      __publicField(this, "describeFieldGroup", () => this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null);
      __publicField(this, "_value", null);
    }
    toString() {
      return this.map((v) => (v == null ? void 0 : v.toString()) ?? "").filter((s) => s).join(", ");
    }
    async forJson() {
      const value = await this._value;
      return value ? Promise.all(value.map(async (v) => v ? v.forJson() : null)) : null;
    }
    static async __create(tile, node, value, cacheEntry = null) {
      if (!tile || value === null || value === void 0) {
        return null;
      }
      if (!Array.isArray(value)) {
        throw new Error(`Cannot set an (entire) resource list value on node ${node.nodeId} except via an array: ${JSON.stringify(value)}`);
      }
      const items = await Promise.all(value.map((v, i) => {
        if (v instanceof ResourceInstanceViewModel) {
          return v;
        }
        return ResourceInstanceViewModel.__create(tile, node, v, cacheEntry && cacheEntry._[i] ? cacheEntry._[i] : null);
      }));
      const list = new ResourceInstanceListViewModel();
      list.push(...items);
      list._value = Promise.resolve(items);
      return list;
    }
    async __asTileData() {
      const value = await this._value;
      return value ? Promise.all(value.map(async (v) => v ? v.__asTileData() : null)) : null;
    }
  }
  class StringViewModel extends String {
    constructor(value, language = null) {
      const lang = value.get(language || getCurrentLanguage$2()) ?? value.get(DEFAULT_LANGUAGE);
      let displayValue;
      if (lang) {
        if (typeof lang == "string") {
          displayValue = lang;
        } else {
          displayValue = lang.value;
        }
      } else {
        displayValue = "";
      }
      super(displayValue);
      __publicField(this, "_");
      __publicField(this, "__parentPseudo");
      __publicField(this, "describeField", () => this.__parentPseudo ? this.__parentPseudo.describeField() : null);
      __publicField(this, "describeFieldGroup", () => this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null);
      __publicField(this, "_value");
      this._value = value;
    }
    forJson() {
      return this.toString();
    }
    lang(language) {
      const elt = this._value.get(language);
      if (elt) {
        if (elt instanceof Object) {
          return elt.value;
        }
        return elt;
      } else {
        return void 0;
      }
    }
    static __create(tile, node, value) {
      if (value instanceof Promise) {
        return value.then((value2) => StringViewModel.__create(tile, node, value2));
      }
      let val = value;
      if (val !== null && val !== void 0 && !(val instanceof Object)) {
        val = {
          [DEFAULT_LANGUAGE]: val
        };
      }
      if (!tile || val === null || val === void 0) {
        return null;
      }
      let mapVal;
      if (val instanceof Map) {
        mapVal = val;
      } else {
        mapVal = new Map(Object.entries(val));
      }
      const str = new StringViewModel(mapVal);
      return str;
    }
    __asTileData() {
      return this._value;
    }
  }
  class DateViewModel extends Date {
    constructor(val) {
      super(val);
      __publicField(this, "_");
      __publicField(this, "__parentPseudo");
      __publicField(this, "__original");
      __publicField(this, "then");
      __publicField(this, "describeField", () => this.__parentPseudo ? this.__parentPseudo.describeField() : null);
      __publicField(this, "describeFieldGroup", () => this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null);
      this.__original = val;
    }
    static __create(tile, node, value) {
      if (value instanceof Promise) {
        return value.then((value2) => DateViewModel.__create(tile, node, value2));
      }
      let val = value;
      if (val && typeof val == "object" && val["en"] !== void 0) {
        val = val.en;
      }
      if (!tile || val === null || val === void 0 || val === "") {
        return null;
      }
      if (typeof val != "string") {
        throw new Error("Date should be a string");
      }
      const str = new DateViewModel(val);
      return str;
    }
    async forJson() {
      try {
        return this.toISOString();
      } catch (e) {
        console.warn(e);
        return this.__original;
      }
    }
    __asTileData() {
      return this.toISOString();
    }
  }
  _b = Symbol.toPrimitive;
  const _GeoJSONViewModel = class _GeoJSONViewModel {
    constructor(jsonData) {
      __publicField(this, "_");
      __publicField(this, "__parentPseudo");
      __publicField(this, "then");
      __publicField(this, _b);
      __publicField(this, "describeField", () => this.__parentPseudo ? this.__parentPseudo.describeField() : null);
      __publicField(this, "describeFieldGroup", () => this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null);
      __publicField(this, "_value");
      this._value = jsonData;
      return new Proxy(this, {
        get: (object, key) => {
          const k = typeof key === "symbol" ? key.description || "" : key;
          if (key in object) {
            return object[key];
          } else if (k in object) {
            return object[k];
          }
          return this._value[k];
        },
        set: (object, key, value) => {
          const k = typeof key === "symbol" ? key.description || "" : key;
          if (key in object) {
            object[key] = value;
          } else if (k in object) {
            object[k] = value;
          } else {
            this._value[k] = value;
          }
          return true;
        }
      });
    }
    static __create(tile, node, value) {
      if (value instanceof Promise) {
        return value.then((value2) => _GeoJSONViewModel.__create(tile, node, value2));
      }
      const val = value;
      if (!tile || val === null || val === void 0) {
        return null;
      }
      if (!(val instanceof Object)) {
        throw new Error("GeoJSON should be a JSON object");
      }
      const str = new _GeoJSONViewModel(val);
      return str;
    }
    toString() {
      var _a2;
      const val = this._value;
      const type = (val == null ? void 0 : val.type) || "GeoJSON";
      if (type === "FeatureCollection" && Array.isArray(val.features)) {
        const geomTypes = new Set(val.features.map((f2) => {
          var _a3;
          return (_a3 = f2 == null ? void 0 : f2.geometry) == null ? void 0 : _a3.type;
        }).filter(Boolean));
        if (geomTypes.size > 0) {
          return `${type} (${[
            ...geomTypes
          ].join(", ")})`;
        }
      } else if (type === "Feature" && ((_a2 = val.geometry) == null ? void 0 : _a2.type)) {
        return `${type} (${val.geometry.type})`;
      }
      return type;
    }
    async forJson() {
      return await this._value;
    }
    __asTileData() {
      const warnings = validateGeoJSONCoordinates(this._value);
      for (const w of warnings) {
        console.warn(`GeoJSON: ${w}`);
      }
      return this._value;
    }
  };
  let GeoJSONViewModel = _GeoJSONViewModel;
  function checkCoordinateRanges(coords, warnings) {
    if (!Array.isArray(coords)) return;
    if (coords.length >= 2 && typeof coords[0] === "number" && typeof coords[1] === "number") {
      const lng = coords[0];
      const lat = coords[1];
      if (lng < -180 || lng > 180) {
        warnings.push(`GeoJSON coordinate longitude ${lng} is outside valid range (-180..180)`);
      }
      if (lat < -90 || lat > 90) {
        warnings.push(`GeoJSON coordinate latitude ${lat} is outside valid range (-90..90)`);
      }
    } else {
      for (const item of coords) {
        checkCoordinateRanges(item, warnings);
      }
    }
  }
  function validateGeoJSONCoordinates(value) {
    if (!value || typeof value !== "object") return [];
    const warnings = [];
    const geoType = value.type;
    if (geoType === "FeatureCollection" && Array.isArray(value.features)) {
      for (const f2 of value.features) {
        warnings.push(...validateGeoJSONCoordinates(f2));
      }
    } else if (geoType === "Feature" && value.geometry) {
      warnings.push(...validateGeoJSONCoordinates(value.geometry));
    } else if (geoType === "GeometryCollection" && Array.isArray(value.geometries)) {
      for (const g of value.geometries) {
        warnings.push(...validateGeoJSONCoordinates(g));
      }
    } else if (geoType && value.coordinates) {
      checkCoordinateRanges(value.coordinates, warnings);
    }
    return warnings;
  }
  class EDTFViewModel extends String {
    constructor() {
      super(...arguments);
      __publicField(this, "_");
      __publicField(this, "__parentPseudo");
      __publicField(this, "describeField", () => this.__parentPseudo ? this.__parentPseudo.describeField() : null);
      __publicField(this, "describeFieldGroup", () => this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null);
    }
    forJson() {
      return this.toString();
    }
    static __create(tile, node, value) {
      if (value instanceof Promise) {
        return value.then((value2) => EDTFViewModel.__create(tile, node, value2));
      }
      const val = value;
      if (!tile || val === null || val === void 0) {
        return null;
      }
      const string = new EDTFViewModel(val);
      return string;
    }
    __asTileData() {
      return `${this}`;
    }
  }
  class NonLocalizedStringViewModel extends String {
    constructor() {
      super(...arguments);
      __publicField(this, "_");
      __publicField(this, "__parentPseudo");
      __publicField(this, "describeField", () => this.__parentPseudo ? this.__parentPseudo.describeField() : null);
      __publicField(this, "describeFieldGroup", () => this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null);
    }
    forJson() {
      return this.toString();
    }
    static __create(tile, node, value) {
      if (value instanceof Promise) {
        return value.then((value2) => NonLocalizedStringViewModel.__create(tile, node, value2));
      }
      const val = value;
      if (!tile || val === null || val === void 0) {
        return null;
      }
      const string = new NonLocalizedStringViewModel(val);
      return string;
    }
    __asTileData() {
      return `${this}`;
    }
  }
  class NumberViewModel extends Number {
    constructor() {
      super(...arguments);
      __publicField(this, "_");
      __publicField(this, "__parentPseudo");
      __publicField(this, "describeField", () => this.__parentPseudo ? this.__parentPseudo.describeField() : null);
      __publicField(this, "describeFieldGroup", () => this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null);
    }
    toString() {
      return `${this.valueOf()}`;
    }
    forJson() {
      return this.valueOf();
    }
    static __create(tile, node, value) {
      if (value instanceof Promise) {
        return value.then((value2) => NumberViewModel.__create(tile, node, value2));
      }
      const val = value;
      if (!tile || val === null || val === void 0) {
        return null;
      }
      const num = new NumberViewModel(val);
      return num;
    }
    __asTileData() {
      return this.valueOf();
    }
  }
  class BooleanViewModel extends Boolean {
    constructor(value, config) {
      super(value);
      __publicField(this, "_");
      __publicField(this, "__parentPseudo");
      __publicField(this, "__config");
      __publicField(this, "describeField", () => this.__parentPseudo ? this.__parentPseudo.describeField() : null);
      __publicField(this, "describeFieldGroup", () => this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null);
      this.__config = config;
    }
    toString(lang) {
      const labelLang = lang || DEFAULT_LANGUAGE;
      return this.valueOf() ? this.__config && this.__config.trueLabel ? this.__config.trueLabel[labelLang] || "true" : "true" : this.__config && this.__config.trueLabel ? this.__config.falseLabel[labelLang] || "false" : "false";
    }
    forJson() {
      return this.valueOf();
    }
    static __create(tile, node, value) {
      if (value instanceof Promise) {
        return value.then((value2) => BooleanViewModel.__create(tile, node, value2));
      }
      const val = value;
      if (!tile || val === null || val === void 0) {
        return null;
      }
      const config = nodeConfigManager.retrieve(node);
      if (!config || !(config instanceof StaticNodeConfigBoolean)) {
        throw new Error(`Cannot form boolean value for ${node.nodeId} without config`);
      }
      if (typeof val !== "boolean" && val !== 0 && val !== 1) {
        throw new Error(`Refusing to use truthiness for value ${val} in boolean`);
      }
      const bool = new BooleanViewModel(val ? true : false, config);
      return bool;
    }
    __asTileData() {
      return this.valueOf();
    }
  }
  class UrlViewModel extends String {
    constructor(value) {
      const displayValue = value.url_label || value.url;
      super(displayValue);
      __publicField(this, "_");
      __publicField(this, "__parentPseudo");
      __publicField(this, "describeField", () => this.__parentPseudo ? this.__parentPseudo.describeField() : null);
      __publicField(this, "describeFieldGroup", () => this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null);
      __publicField(this, "_value");
      this._value = value;
    }
    forJson() {
      return {
        url: this._value.url,
        url_label: this._value.url_label || ""
      };
    }
    label() {
      return this._value.url_label || this._value.url;
    }
    href() {
      return this._value.url;
    }
    static __create(tile, node, value) {
      if (value instanceof Promise) {
        return value.then((value2) => UrlViewModel.__create(tile, node, value2));
      }
      let val = value;
      if (value instanceof UrlViewModel) {
        val = {
          url: value._value.url,
          url_label: value._value.url_label
        };
      } else if (value instanceof Object && !(value instanceof Map)) {
        if (!value.url) {
          throw new Error(`A URL must be null or have a 'url' field: ${value}`);
        }
        val = {
          url: value.url,
          url_label: value.url_label
        };
      }
      if (!tile || val === null || val === void 0) {
        return null;
      }
      let url;
      if (typeof val !== "object") {
        url = new Url(`${val}`);
      } else if (val instanceof Map) {
        url = new Url(val.get("url"), val.get("url_label"));
      } else if ("url" in val && typeof val === "object" && typeof val.url === "string" && "url_label" in val && (val.url_label === void 0 || typeof val.url_label === "string")) {
        url = new Url(val.url, val.url_label);
      } else {
        throw new Error(`Unrecognised URL type: ${val}`);
      }
      const str = new UrlViewModel(url);
      return str;
    }
    __asTileData() {
      return this.forJson();
    }
  }
  class DomainValueViewModel extends String {
    constructor(value) {
      super(value.toString());
      __publicField(this, "_");
      __publicField(this, "__parentPseudo");
      __publicField(this, "describeField", () => this.__parentPseudo ? this.__parentPseudo.describeField() : null);
      __publicField(this, "describeFieldGroup", () => this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null);
      __publicField(this, "_value");
      this._value = value;
    }
    async forJson() {
      return this._value;
    }
    getValue() {
      return this._value;
    }
    async lang(lang) {
      return (await this._value).lang(lang);
    }
    static async __create(tile, node, value) {
      let val = value;
      if (tile) {
        if (value !== null) {
          if (!value && !(value instanceof StaticDomainValue)) {
            val = null;
          } else if (value instanceof Promise) {
            return value.then((value2) => {
              return DomainValueViewModel.__create(tile, node, value2);
            });
          } else if (typeof value == "string") {
            if (/^[0-9a-f]{8}-[0-9a-f]{4}-[0-5][0-9a-f]{3}-[089ab][0-9a-f]{3}-[0-9a-f]{12}$/i.exec(value)) {
              const config = nodeConfigManager.retrieve(node);
              if (!config || !(config instanceof StaticNodeConfigDomain)) {
                const graphLoaded = nodeConfigManager.hasGraph(node.graphId);
                const configType = config ? "non-domain config" : "no config";
                throw new Error(`Cannot form domain value for ${node.nodeId} (${node.alias || "no alias"}): ${configType}. Graph ${node.graphId} loaded: ${graphLoaded}. Ensure nodeConfigManager.loadFromGraph(graph) is called before creating ViewModels.`);
              }
              val = config.valueFromId(value) || null;
            } else {
              throw new Error("Set domain values using values from domain lists, not strings");
            }
          } else {
            throw new Error("Could not set domain value from this data");
          }
        }
      }
      if (!tile || !val) {
        return null;
      }
      const str = new DomainValueViewModel(val);
      return str;
    }
    async __asTileData() {
      const value = await this._value;
      return value ? value.id : null;
    }
  }
  class DomainValueListViewModel extends Array {
    constructor() {
      super(...arguments);
      __publicField(this, "_");
      __publicField(this, "__parentPseudo");
      __publicField(this, "describeField", () => this.__parentPseudo ? this.__parentPseudo.describeField() : null);
      __publicField(this, "describeFieldGroup", () => this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null);
      __publicField(this, "_value", null);
    }
    toString() {
      return this.map((v) => (v == null ? void 0 : v.toString()) ?? "").filter((s) => s).join(", ");
    }
    async forJson() {
      const value = await this._value;
      return value ? Promise.all(value.map(async (v) => v ? v.forJson() : null)) : null;
    }
    static async __create(tile, node, value) {
      let items = [];
      if (tile && value !== null && value !== void 0) {
        if (!Array.isArray(value)) {
          throw new Error(`Cannot set an (entire) domain list value on node ${node.nodeId} except via an array: ${JSON.stringify(value)}`);
        }
        items = await Promise.all(value.map((c) => {
          if (c instanceof DomainValueViewModel) {
            return c;
          }
          return DomainValueViewModel.__create(tile, node, c);
        }));
      }
      const list = new DomainValueListViewModel();
      list.push(...items);
      list._value = Promise.resolve(items);
      return list;
    }
    async __asTileData() {
      const value = await this._value;
      return value ? Promise.all(value.map(async (v) => v ? v.__asTileData() : null)) : null;
    }
  }
  cachedConceptValue = function(collectionId, valueId) {
    if (getBackend() === "napi") {
      return getNapiModule().cachedConceptValue(collectionId, valueId) ?? null;
    }
    return cachedConceptValue$1(collectionId, valueId) ?? null;
  };
  extensionCacheEntry = function(store, key) {
    if (getBackend() === "napi") {
      return getNapiModule().extensionCacheEntry(store, key) ?? null;
    }
    return extensionCacheEntry$1(store, key) ?? null;
  };
  clearLoadedValueCaches = function() {
    if (getBackend() === "napi") {
      getNapiModule().clearLoadedValueCaches();
      return;
    }
    clearLoadedValueCaches$1();
  };
  class ConceptValueViewModel extends String {
    constructor(value, collectionId) {
      super(value.value);
      __publicField(this, "_");
      __publicField(this, "__parentPseudo");
      __publicField(this, "describeField", () => this.__parentPseudo ? this.__parentPseudo.describeField() : null);
      __publicField(this, "describeFieldGroup", () => this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null);
      __publicField(this, "_value");
      __publicField(this, "_collectionId", null);
      this._value = value;
      this._collectionId = collectionId ?? null;
    }
    async parent() {
      const value = await this._value;
      const conceptId = value.__conceptId;
      if (!conceptId || !this._collectionId) {
        return null;
      }
      const collection = await RDM.retrieveCollection(this._collectionId);
      if (!collection.getParentId) {
        throw new Error(`Collection ${this._collectionId} does not support hierarchy lookups. Ensure WASM is initialized and the collection is a StaticCollection.`);
      }
      const parentId = collection.getParentId(conceptId);
      if (!parentId) {
        return null;
      }
      const parentConcept = collection.__allConcepts[parentId];
      if (!(parentConcept == null ? void 0 : parentConcept.getPrefLabel)) {
        return null;
      }
      const parentValue = parentConcept.getPrefLabel();
      return new ConceptValueViewModel(parentValue, this._collectionId);
    }
    async ancestors() {
      const result = [];
      let current = await this.parent();
      while (current !== null) {
        result.push(current);
        current = await current.parent();
      }
      return result;
    }
    async forJson() {
      return this._value;
    }
    getValue() {
      return this._value;
    }
    static async __create(tile, node, value, cacheEntry) {
      var _a2;
      const collectionId = (_a2 = node.config) == null ? void 0 : _a2.rdmCollection;
      if (!collectionId) {
        throw new Error(`Node ${node.alias} (${node.nodeId}) missing rdmCollection in config`);
      }
      let val = value;
      if (tile) {
        if (value !== null) {
          if (value instanceof StaticConcept) {
            if (value.getPrefLabel) {
              val = value.getPrefLabel();
            } else {
              throw new Error("Recognizing value as StaticConcept, but no getPrefLabel member");
            }
          }
          if (!value) {
            val = null;
          } else if (value instanceof StaticValue) ;
          else if (value instanceof Promise) {
            return value.then((value2) => {
              return ConceptValueViewModel.__create(tile, node, value2, cacheEntry);
            });
          } else if (typeof value == "string") {
            if (/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.exec(value)) {
              const cached = cacheEntry ?? (RDM.hasCollection(collectionId) ? null : cachedConceptValue(collectionId, value));
              if (cached) {
                val = new StaticValue({
                  id: cached.id,
                  value: cached.value,
                  __concept: null,
                  __conceptId: cached.conceptId
                }, cached.conceptId);
                return new ConceptValueViewModel(val, collectionId);
              } else {
                const collection = RDM.retrieveCollection(collectionId);
                return collection.then((collection2) => {
                  if (!collection2.getConceptValue) {
                    throw new Error(`Collection ${collection2.id} must be a StaticCollection here, not a key/value object`);
                  }
                  const val2 = collection2.getConceptValue(value);
                  if (!val2) {
                    console.error("Could not find concept for value", value, "for", node.alias, "in collection", collectionId);
                  }
                  if (!tile || !val2) {
                    return null;
                  }
                  const str2 = new ConceptValueViewModel(val2, collectionId);
                  return str2;
                });
              }
            } else {
              throw new Error(`Set concepts using values from collections, not strings: ${value}`);
            }
          } else {
            throw new Error("Could not set concept from this data");
          }
          if (!(val instanceof Promise)) {
            if (!val) {
              console.error("Could not find concept for value", value, "for", node.alias, "in collection", collectionId);
            }
          }
        }
      }
      if (!tile || !val) {
        return null;
      }
      const str = new ConceptValueViewModel(val, collectionId);
      return str;
    }
    async __asTileData() {
      const value = await this._value;
      return value ? value.id : null;
    }
  }
  class ConceptListViewModel extends Array {
    constructor() {
      super(...arguments);
      __publicField(this, "_");
      __publicField(this, "__parentPseudo");
      __publicField(this, "describeField", () => this.__parentPseudo ? this.__parentPseudo.describeField() : null);
      __publicField(this, "describeFieldGroup", () => this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null);
      __publicField(this, "_value", null);
    }
    toString() {
      return this.map((v) => (v == null ? void 0 : v.toString()) ?? "").filter((s) => s).join(", ");
    }
    async forJson() {
      const value = await this._value;
      return value ? Promise.all(value.map(async (v) => v ? v.forJson() : null)) : null;
    }
    static async __create(tile, node, value, cacheEntry = null) {
      let items = [];
      if (value !== null && value !== void 0) {
        if (!Array.isArray(value)) {
          throw new Error(`Cannot set an (entire) concept list value on node ${node.nodeId} except via an array: ${JSON.stringify(value)}`);
        }
        items = await Promise.all(value.map((c, i) => {
          if (c instanceof ConceptValueViewModel) {
            return c;
          }
          return ConceptValueViewModel.__create(tile, node, c, cacheEntry && cacheEntry._[i] ? cacheEntry._[i] : null);
        }));
      }
      const list = new ConceptListViewModel();
      list.push(...items);
      list._value = Promise.resolve(items);
      return list;
    }
    async __asTileData() {
      const value = await this._value;
      return value ? Promise.all(value.map(async (v) => v ? v.__asTileData() : null)) : null;
    }
  }
  _c = Symbol.toPrimitive;
  const _NodeViewModel = class _NodeViewModel {
    constructor(parentPseudo, parentWkrm) {
      __publicField(this, "then");
      __publicField(this, _c);
      __publicField(this, "__parentPseudo");
      __publicField(this, "__parentWkrm");
      this.__parentPseudo = parentPseudo;
      this.__parentWkrm = parentWkrm;
      return new Proxy(this, {
        set: (object, key, value) => {
          const k = typeof key === "symbol" ? key.description || "" : key;
          if (key in object) {
            object[key] = value;
          } else if (k.startsWith("__") || k in object) {
            object[k] = value;
          } else {
            throw new Error("Cannot set values on a node");
          }
          return true;
        },
        get: (object, key) => {
          const k = typeof key === "symbol" ? key.description || "" : key;
          if (key.toString() === "Symbol.toStringTag") {
            return () => this.constructor.name;
          }
          if (key in object) {
            return object[key];
          } else if (k.startsWith("__") || k in object) {
            return object[k];
          } else if (k == "_") {
            return this.__parentPseudo.node;
          } else if (k.endsWith("$edge")) {
            return this.__getEdgeTo(k.substring(0, k.length - 5));
          }
          if (k == "length") {
            return object.__parentPseudo.size;
          }
          return new AttrPromise((resolve) => {
            object.__get(k).then(resolve);
          });
        }
      });
    }
    async toString() {
      if (!this.__parentPseudo) {
        return "[NodeViewModel]";
      }
      const alias = this.__parentPseudo.alias;
      return alias || "[unnamed]";
    }
    async __getEdgeTo(key) {
      const childNode = this.__parentPseudo.childNodes.get(key);
      if (!childNode) {
        throw new Error(`Child node key ${key} missing`);
      }
      const domainId = this.__parentPseudo.nodeid;
      const rangeId = childNode.nodeid;
      const edges = this.__parentWkrm.getEdgeObjects().filter((edge) => edge.domainNodeId === domainId && edge.rangeNodeId === rangeId);
      if (edges.length !== 1) {
        throw new Error(`Number of edges from ${domainId}->${rangeId} != 1`);
      }
      return edges[0];
    }
    async __get(key) {
      const pseudo = this.__parentWkrm.createPseudoNodeChild(key, this.__parentPseudo);
      return _NodeViewModel.__create(pseudo, this.__parentWkrm);
    }
    static async __create(pseudo, parent) {
      const node = new _NodeViewModel(pseudo, parent);
      return node;
    }
  };
  let NodeViewModel = _NodeViewModel;
  const timingStats = {
    wasmCalls: 0,
    wasmTotalMs: 0,
    wrapCalls: 0,
    wrapTotalMs: 0
  };
  resetTimingStats = function() {
    timingStats.wasmCalls = 0;
    timingStats.wasmTotalMs = 0;
    timingStats.wrapCalls = 0;
    timingStats.wrapTotalMs = 0;
  };
  getTimingStats = function() {
    return {
      ...timingStats,
      wasmAvgMs: timingStats.wasmCalls > 0 ? timingStats.wasmTotalMs / timingStats.wasmCalls : 0,
      wrapAvgMs: timingStats.wrapCalls > 0 ? timingStats.wrapTotalMs / timingStats.wrapCalls : 0
    };
  };
  logTimingStats = function(label = "") {
    const stats = getTimingStats();
    console.log(`[timing-stats] ${label} wasm: ${stats.wasmCalls} calls, ${stats.wasmTotalMs.toFixed(1)}ms total (${stats.wasmAvgMs.toFixed(2)}ms avg) | wrap: ${stats.wrapCalls} calls, ${stats.wrapTotalMs.toFixed(1)}ms total`);
  };
  async function jsonOf(value) {
    if (typeof (value == null ? void 0 : value.forJson) === "function") {
      return value.forJson();
    }
    if (Array.isArray(value)) {
      return Promise.all(value.map(jsonOf));
    }
    return value;
  }
  class SemanticViewModel {
    constructor(parentWkri, tile, node) {
      __publicField(this, "_");
      __publicField(this, "then");
      __publicField(this, _d);
      __publicField(this, "__parentPseudo");
      __publicField(this, "__childValues");
      __publicField(this, "__parentWkri");
      __publicField(this, "__tile");
      __publicField(this, "__node");
      __publicField(this, "describeField", () => this.__parentPseudo ? this.__parentPseudo.describeField() : null);
      __publicField(this, "describeFieldGroup", () => this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null);
      this.__childValues = /* @__PURE__ */ new Map();
      this.__parentWkri = parentWkri;
      this.__tile = tile;
      this.__node = node;
      return new Proxy(this, {
        set: (object, key, value) => {
          var _a2;
          const k = typeof key === "symbol" ? key.description || "" : key;
          if (k.startsWith("__") || key in object) {
            object[k] = value;
            return true;
          }
          const wrapper = (_a2 = object.__parentWkri) == null ? void 0 : _a2.$;
          if (!wrapper) {
            throw Error(`Cannot set ${k}: this value has no resource to edit`);
          }
          wrapper.assign(object.__tile, object.__node, k, value);
          return true;
        },
        get: (object, key) => {
          const k = typeof key === "symbol" ? key.description || "" : key;
          if (key in object) {
            return object[key];
          } else if (k.startsWith("__") || k in object) {
            return object[k];
          }
          if (k == "length") {
            throw Error("TODO");
          }
          return new AttrPromise((resolve, reject) => {
            const p = object.__get(k);
            p.then(resolve, reject);
          });
        }
      });
    }
    get [(_d = Symbol.toPrimitive, Symbol.toStringTag)]() {
      return "SemanticViewModel";
    }
    async forJson() {
      const children = await this.toObject();
      const out = {};
      for (const [alias, value] of Object.entries(children)) {
        out[alias] = await jsonOf(value);
      }
      return out;
    }
    toString() {
      return `[${this.__node.alias ?? this.__node.nodeId}]`;
    }
    async toObject() {
      var _a2, _b2;
      if (!this.__parentWkri || !this.__parentWkri.$) {
        return {};
      }
      const handle = this.__parentWkri.$.handle;
      const model = this.__parentWkri.$.model;
      const t0 = performance.now();
      const missingNodegroups = handle.getMissingNodegroupsForChildren(this.__node.nodeId);
      timingStats.wasmCalls++;
      timingStats.wasmTotalMs += performance.now() - t0;
      const t1 = performance.now();
      await this.__parentWkri.$.fetchNodegroups(missingNodegroups);
      timingStats.wasmCalls++;
      timingStats.wasmTotalMs += performance.now() - t1;
      const t3 = performance.now();
      const childValues = handle.getAllSemanticChildValues(((_a2 = this.__tile) == null ? void 0 : _a2.tileId) || null, this.__node.nodeId, this.__node.nodegroupId || null);
      timingStats.wasmCalls++;
      timingStats.wasmTotalMs += performance.now() - t3;
      const t4 = performance.now();
      const wrappedChildren = [];
      const childEntries = childValues instanceof Map ? childValues.entries() : Object.entries(childValues).map(([alias, snapshot]) => {
        var _a3;
        return [
          alias,
          snapshot === null ? null : handle.getSemanticChildValue(((_a3 = this.__tile) == null ? void 0 : _a3.tileId) || null, this.__node.nodeId, this.__node.nodegroupId || null, alias)
        ];
      });
      for (const [alias, rustValue] of childEntries) {
        if (rustValue === null || rustValue === void 0) {
          continue;
        }
        const child = wrapRustPseudo(rustValue, this.__parentWkri, model);
        timingStats.wrapCalls++;
        if (child === null || child === void 0) {
          continue;
        }
        if (Array.isArray(child) && child.parenttileId === void 0) {
          child.parenttileId = ((_b2 = this.__tile) == null ? void 0 : _b2.tileId) ?? void 0;
        }
        this.__childValues.set(alias, child);
        wrappedChildren.push([
          alias,
          child
        ]);
      }
      const valuePromises = wrappedChildren.map(([alias, child]) => child.getValue().then((value) => [
        alias,
        value
      ]));
      const resolvedValues = await Promise.all(valuePromises);
      const result = {};
      for (const [alias, value] of resolvedValues) {
        result[alias] = value;
      }
      timingStats.wrapTotalMs += performance.now() - t4;
      return result;
    }
    __emptyChildList(key) {
      var _a2, _b2, _c2, _d2;
      const wrapper = (_a2 = this.__parentWkri) == null ? void 0 : _a2.$;
      const child = wrapper == null ? void 0 : wrapper.model.getChildNodes(this.__node.nodeId).get(key);
      if (!wrapper || !(child == null ? void 0 : child.nodegroupId) || child.nodegroupId === ((_b2 = this.__tile) == null ? void 0 : _b2.nodegroupId)) {
        return null;
      }
      if (((_c2 = wrapper.model.getNodegroupObjects().get(child.nodegroupId)) == null ? void 0 : _c2.cardinality) !== "n") {
        return null;
      }
      const list = new PseudoList();
      list.initialize(child, this.__parentWkri);
      list.__alias = key;
      list.parenttileId = ((_d2 = this.__tile) == null ? void 0 : _d2.tileId) ?? void 0;
      list.__editable = true;
      return list;
    }
    async __get(key) {
      var _a2, _b2, _c2;
      const pending = (_c2 = (_a2 = this.__parentWkri) == null ? void 0 : _a2.$) == null ? void 0 : _c2.pendingValue((_b2 = this.__tile) == null ? void 0 : _b2.tileId, key);
      if (pending) {
        return pending.value;
      }
      const childValue = await this.__getChildValue(key);
      if (!childValue) {
        return null;
      }
      return childValue.getValue();
    }
    __has(key) {
      const childAliases = this.__parentWkri.$.model.getChildNodeAliases(this.__node.nodeId);
      return childAliases.includes(key);
    }
    async __getChildValue(key) {
      var _a2;
      const parent = this.__parentWkri;
      const tile = this.__tile;
      const node = this.__node;
      const handle = parent.$.handle;
      const childAliases = parent.$.model.getChildNodeAliases(node.nodeId);
      if (!childAliases.includes(key)) {
        throw Error(`Semantic node does not have this key: ${key} (${childAliases.join(", ")})`);
      }
      if (this.__childValues.has(key)) {
        return this.__childValues.get(key);
      }
      let rustValue;
      const t0 = performance.now();
      try {
        rustValue = handle.getSemanticChildValue((tile == null ? void 0 : tile.tileId) || null, node.nodeId, node.nodegroupId || null, key);
        timingStats.wasmCalls++;
        timingStats.wasmTotalMs += performance.now() - t0;
      } catch (e) {
        const errorStr = (e == null ? void 0 : e.message) || String(e);
        if (errorStr.startsWith("TILES_NOT_LOADED:")) {
          const nodegroupIds = errorStr.slice("TILES_NOT_LOADED:".length).split(" ")[0].split(",");
          const t1 = performance.now();
          await parent.$.fetchNodegroups(nodegroupIds);
          timingStats.wasmCalls++;
          timingStats.wasmTotalMs += performance.now() - t1;
          const t3 = performance.now();
          rustValue = handle.getSemanticChildValue((tile == null ? void 0 : tile.tileId) || null, node.nodeId, node.nodegroupId || null, key);
          timingStats.wasmCalls++;
          timingStats.wasmTotalMs += performance.now() - t3;
        } else {
          throw e;
        }
      }
      const t4 = performance.now();
      const child = wrapRustPseudo(rustValue, parent, parent.$.model);
      timingStats.wrapCalls++;
      timingStats.wrapTotalMs += performance.now() - t4;
      if (child === null || child === void 0) {
        return this.__emptyChildList(key) ?? child;
      }
      if (Array.isArray(child) && child.parenttileId === void 0) {
        child.parenttileId = ((_a2 = this.__tile) == null ? void 0 : _a2.tileId) ?? void 0;
      }
      this.__childValues.set(key, child);
      return child;
    }
    static async __create(tile, node, _value, parent) {
      return new SemanticViewModel(parent, tile, node);
    }
    async __asTileData() {
      const relationships = [];
      for (const [_, child] of this.__childValues.entries()) {
        if (child && typeof child.getTile === "function") {
          const [, childRelationships] = await child.getTile();
          relationships.push(...childRelationships);
        }
      }
      return [
        null,
        relationships
      ];
    }
  }
  async function getViewModel(parentPseudo, tile, node, data, parent, isInner = false) {
    let vm;
    const datatype = isInner ? "semantic" : CUSTOM_DATATYPES.get(node.datatype) ?? node.datatype;
    if (!(typeof datatype == "string")) {
      vm = await datatype.__create(tile, node, data, null);
    } else {
      switch (datatype) {
        case "semantic":
          vm = await SemanticViewModel.__create(tile, node, data, parent);
          break;
        case "domain-value":
          vm = await DomainValueViewModel.__create(tile, node, data);
          break;
        case "domain-value-list":
          vm = await DomainValueListViewModel.__create(tile, node, data);
          break;
        case "concept":
          vm = await ConceptValueViewModel.__create(tile, node, data, null);
          break;
        case "resource-instance":
          vm = await ResourceInstanceViewModel.__create(tile, node, data, null);
          break;
        case "resource-instance-list":
          vm = await ResourceInstanceListViewModel.__create(tile, node, data, null);
          break;
        case "concept-list":
          vm = await ConceptListViewModel.__create(tile, node, data, null);
          break;
        case "date":
          vm = await DateViewModel.__create(tile, node, data);
          break;
        case "geojson-feature-collection":
          vm = await GeoJSONViewModel.__create(tile, node, data);
          break;
        case "boolean":
          vm = await BooleanViewModel.__create(tile, node, data);
          break;
        case "string":
          vm = await StringViewModel.__create(tile, node, data);
          break;
        case "number":
          vm = await NumberViewModel.__create(tile, node, data);
          break;
        case "edtf":
          vm = await EDTFViewModel.__create(tile, node, data);
          break;
        case "url":
          vm = await UrlViewModel.__create(tile, node, data);
          break;
        case "non-localized-string":
          vm = await NonLocalizedStringViewModel.__create(tile, node, data);
          break;
        default:
          console.warn("Missing type for tile", tile.tileId, "on node", node.alias, "with type", node.datatype);
          vm = await NonLocalizedStringViewModel.__create(tile, node, data);
      }
    }
    if (vm === null) {
      return null;
    }
    vm.__parentPseudo = parentPseudo;
    if (vm instanceof Array) {
      for (const vme of vm) {
        if (vme instanceof Promise) {
          vme.then((vmep) => {
            if (vmep !== null) vmep.__parentPseudo = parentPseudo;
          });
        } else {
          vme.__parentPseudo = parentPseudo;
        }
      }
    }
    return vm;
  }
  viewModels = Object.freeze(Object.defineProperty({
    __proto__: null,
    BooleanViewModel,
    CUSTOM_DATATYPES,
    ConceptListCacheEntry,
    ConceptListViewModel,
    ConceptValueCacheEntry,
    ConceptValueViewModel,
    DEFAULT_LANGUAGE,
    DateViewModel,
    DomainValueListViewModel,
    DomainValueViewModel,
    EDTFViewModel,
    GeoJSONViewModel,
    NodeViewModel,
    NonLocalizedStringViewModel,
    NumberViewModel,
    ResourceInstanceCacheEntry,
    ResourceInstanceListCacheEntry,
    ResourceInstanceListViewModel,
    ResourceInstanceViewModel,
    SemanticViewModel,
    StringTranslatedLanguage,
    StringViewModel,
    Url,
    UrlViewModel,
    ViewContext,
    getViewModel,
    viewContext
  }, Symbol.toStringTag, {
    value: "Module"
  }));
  class PseudoValue {
    constructor(wasm2, parent) {
      __publicField(this, "_wasm");
      __publicField(this, "parent");
      __publicField(this, "_parentValue", null);
      __publicField(this, "_inner", null);
      __publicField(this, "_cachedValue", null);
      __publicField(this, "_node", null);
      __publicField(this, "_snapshot", null);
      if (!parent) {
        throw Error("Must have a parent or parent class for a pseudo-node");
      }
      this._wasm = wasm2;
      this.parent = parent;
    }
    getSnapshot() {
      const snapshot = this._snapshot ?? this._wasm.toSnapshot();
      this._snapshot = snapshot;
      return snapshot;
    }
    get datatype() {
      return this.getSnapshot().datatype;
    }
    get isInner() {
      return this.getSnapshot().isInner;
    }
    get isOuter() {
      return this.getSnapshot().isOuter;
    }
    get tile() {
      const handle = this._wasm.tile;
      return handle ? new Tile(handle) : null;
    }
    set tile(t) {
      if (t !== null && !(t instanceof Tile)) {
        throw new TypeError("A value's tile is a Tile (Tile.create, or a resource's tiles), not a tile handle or JSON");
      }
      this._wasm.tile = t ? t.handle : null;
      this._snapshot = null;
    }
    get independent() {
      return this.getSnapshot().independent;
    }
    get node() {
      var _a2, _b2, _c2;
      if (this._node === null) {
        const model = ((_a2 = this.parent) == null ? void 0 : _a2.__) ?? ((_c2 = (_b2 = this.parent) == null ? void 0 : _b2.$) == null ? void 0 : _c2.model);
        this._node = (model == null ? void 0 : model.getNodeObjects().get(this.getSnapshot().nodeId)) ?? new Node(deepFreeze(plain(this._wasm.node)));
      }
      return this._node;
    }
    get inner() {
      if (this.getSnapshot().isOuter && !this._inner) {
        const wasmInner = this._wasm.inner;
        if (wasmInner) {
          this._inner = PseudoValue.fromWasm(wasmInner, this.parent);
          this._inner._parentValue = this;
        }
      }
      return this._inner;
    }
    get parentValue() {
      return this._parentValue;
    }
    set parentValue(newParentValue) {
      this._parentValue = newParentValue;
    }
    isIterable() {
      return this._wasm.isIterable();
    }
    describeField() {
      var _a2, _b2;
      return describeField$1(((_b2 = (_a2 = this.parent) == null ? void 0 : _a2.__) == null ? void 0 : _b2.wkrm.modelName) ?? null, this._wasm.name, false);
    }
    describeFieldGroup() {
      var _a2, _b2, _c2;
      const nodegroupId = this._wasm.nodegroupId;
      const nodegroupName = nodegroupId && ((_a2 = this.parent) == null ? void 0 : _a2.$) ? this.parent.$.model.getNodegroupName(nodegroupId) : null;
      return describeFieldGroup$1(((_c2 = (_b2 = this.parent) == null ? void 0 : _b2.__) == null ? void 0 : _c2.wkrm.modelName) ?? null, this._wasm.name, nodegroupName || null, false);
    }
    static fromWasm(wasm2, parent) {
      const pv = new PseudoValue(wasm2, parent);
      return pv;
    }
    getParentTileId() {
      const tile = this._wasm.tile;
      return tile ? tile.parenttile_id : null;
    }
    async getTile() {
      await this.updateValue();
      let relationships = [];
      if (this.inner) {
        [this.tile, relationships] = await this.inner.getTile();
      }
      if (this._cachedValue !== null && this.getSnapshot().datatype === "semantic") {
        const value = await this._cachedValue;
        if (value !== null) {
          const [, ownRelationships] = await value.__asTileData();
          relationships = [
            ...relationships,
            ...ownRelationships
          ];
        }
      }
      if (!this.getSnapshot().hasTile) {
        throw Error("No tile available");
      }
      const returnTile = this.independent ? this.tile : null;
      return [
        returnTile,
        relationships
      ];
    }
    clear() {
      this._wasm.clear();
      this._cachedValue = null;
      this._snapshot = null;
    }
    updateValue(newTile) {
      if (newTile) {
        this.tile = newTile;
      }
      if (this._cachedValue !== null) {
        return this._cachedValue;
      }
      if (!this.getSnapshot().hasTile && this.inner) {
        this._cachedValue = new AttrPromise(async (resolve) => {
          const [innerTile] = await this.inner.getTile();
          this.tile = innerTile;
          const result = await this._updateValueReal();
          resolve(result);
        });
        return this._cachedValue;
      }
      this._cachedValue = this._updateValueReal();
      return this._cachedValue;
    }
    _updateValueReal() {
      const snapshot = this.getSnapshot();
      const data = snapshot.tileData ?? null;
      if (!snapshot.hasTile) {
        this.tile = Tile.create({
          nodegroup_id: snapshot.nodegroupId || "",
          tileid: null,
          data: {},
          sortorder: snapshot.sortorder ?? null,
          resourceinstance_id: "",
          parenttile_id: null
        });
      }
      const currentTile = this.tile;
      const vmPromise = getViewModel(this, currentTile, this.node, data, this.parent, this.isInner);
      const resolveAttr = (vm) => {
        if (vm !== null && vm instanceof Object) {
          vm.__parentPseudo = this;
          if (this.isOuter && this.inner) {
            vm._ = this.inner.getValue();
          }
        }
        return vm;
      };
      return new AttrPromise((resolve) => {
        vmPromise.then((vm) => resolve(resolveAttr(vm)));
      });
    }
    getValue() {
      return this.updateValue();
    }
    async getChildTypes() {
      await this.updateValue();
      let childTypes = {};
      const value = await this._cachedValue;
      if (value && value instanceof Object && "getChildTypes" in value && typeof value.getChildTypes === "function") {
        childTypes = value.getChildTypes();
      }
      if (this.inner) {
        Object.assign(childTypes, await this.inner.getChildTypes());
      }
      return childTypes;
    }
    async forJson() {
      const value = await this.getValue();
      return value instanceof Object ? value.forJson() : value;
    }
  }
  class PseudoList extends Array {
    constructor() {
      super(...arguments);
      __publicField(this, "node");
      __publicField(this, "parent");
      __publicField(this, "parentValue", null);
      __publicField(this, "tile");
      __publicField(this, "parenttileId");
      __publicField(this, "isOuter", false);
      __publicField(this, "isSingle", false);
      __publicField(this, "__editable", false);
      __publicField(this, "__alias");
      __publicField(this, "__tileIds", []);
    }
    push(...items) {
      var _a2;
      if (!this.__editable) {
        return super.push(...items);
      }
      const wrapper = (_a2 = this.parent) == null ? void 0 : _a2.$;
      if (!wrapper || !this.__alias) {
        throw Error("Cannot add to this list: it has no resource to edit");
      }
      for (const item of items) {
        const ref = wrapper.recordEdit({
          op: "add",
          alias: this.__alias,
          parent: this.parenttileId ?? null,
          values: item ?? {}
        });
        this.__tileIds.push(ref);
        super.push(new AttrPromise((resolve) => resolve(item)));
      }
      wrapper.setPendingValue(this.parenttileId ?? null, this.__alias, this);
      return this.length;
    }
    splice(start, deleteCount, ...items) {
      var _a2;
      if (!this.__editable) {
        return deleteCount === void 0 ? super.splice(start) : super.splice(start, deleteCount, ...items);
      }
      if (items.length > 0) {
        throw Error("Add items with push: tile order follows sortorder");
      }
      const wrapper = (_a2 = this.parent) == null ? void 0 : _a2.$;
      if (!wrapper || !this.__alias) {
        throw Error("Cannot remove from this list: it has no resource to edit");
      }
      const from = start < 0 ? Math.max(this.length + start, 0) : Math.min(start, this.length);
      const count = Math.max(0, Math.min(deleteCount ?? this.length - from, this.length - from));
      const tileIds = this.__tileIds.slice(from, from + count);
      if (tileIds.some((id) => typeof id !== "string")) {
        throw Error("Cannot remove an item added since the last $commit(): $discard() instead");
      }
      for (const tile of tileIds) {
        wrapper.recordEdit({
          op: "remove",
          tile
        });
      }
      this.__tileIds.splice(from, count);
      const removed = Array.from(this).slice(from, from + count);
      for (let i = from; i + count < this.length; i++) {
        this[i] = this[i + count];
      }
      this.length -= count;
      wrapper.setPendingValue(this.parenttileId ?? null, this.__alias, this);
      return removed;
    }
    isIterable() {
      return true;
    }
    async sorted() {
      const resolved = await Promise.all(this.map(async (pn) => await pn));
      const sortorder = (val) => {
        var _a2, _b2;
        return (_b2 = (_a2 = val == null ? void 0 : val.__parentPseudo) == null ? void 0 : _a2.tile) == null ? void 0 : _b2.sortOrder;
      };
      return resolved.sort((a, b) => {
        const [x, y] = [
          sortorder(a),
          sortorder(b)
        ];
        if (x == null || y == null) {
          return Number(x == null) - Number(y == null);
        }
        return x - y;
      });
    }
    describeField() {
      var _a2, _b2;
      if (!this.node) {
        return "[(uninitialized node)]";
      }
      return describeField$1(((_b2 = (_a2 = this.parent) == null ? void 0 : _a2.__) == null ? void 0 : _b2.wkrm.modelName) ?? null, this.node.name, true);
    }
    describeFieldGroup() {
      var _a2, _b2, _c2;
      if (!this.node) {
        return "[(uninitialized node)]";
      }
      const nodegroupId = this.node.nodegroupId;
      const nodegroupName = nodegroupId && ((_a2 = this.parent) == null ? void 0 : _a2.$) ? this.parent.$.model.getNodegroupName(nodegroupId) : null;
      return describeFieldGroup$1(((_c2 = (_b2 = this.parent) == null ? void 0 : _b2.__) == null ? void 0 : _c2.wkrm.modelName) ?? null, this.node.name, nodegroupName || null, true);
    }
    initialize(node, parent) {
      this.node = node;
      if (Array.isArray(this.node)) {
        throw Error("Cannot make a list of lists");
      }
      if (!parent) {
        throw Error("Must have a parent or parent class for a pseudo-node");
      }
      this.parent = parent;
      this.tile = void 0;
      this.parenttileId = void 0;
    }
    async forJson() {
      const array = Array.from((await this.sorted()).map(async (entry) => {
        const value = await entry;
        return value && value instanceof Object && value.forJson ? value.forJson() : value;
      }));
      const resolved = await Promise.all(array);
      if (this.isSingle) {
        return resolved.length > 0 ? resolved[0] : null;
      }
      return resolved;
    }
    getValue() {
      if (this.isSingle) {
        if (this.length > 0) {
          return this[0];
        } else {
          return new AttrPromise((resolve) => resolve(null));
        }
      }
      return new AttrPromise((resolve) => resolve(this));
    }
    async flattened() {
      const resolved = await Promise.all(Array.from(this).map(async (item) => await item));
      const out = [];
      for (const entry of resolved) {
        if (Array.isArray(entry)) {
          const inner = await Promise.all(Array.from(entry).map(async (e) => await e));
          out.push(...inner.filter((e) => e !== null && e !== void 0));
        } else if (entry !== null && entry !== void 0) {
          out.push(entry);
        }
      }
      return out;
    }
    toString() {
      return `<PL: ${this.length}>`;
    }
  }
  function wrapRustPseudo(rustValue, wkri, model) {
    if (rustValue === null || rustValue === void 0) {
      return rustValue === null ? null : void 0;
    }
    if ("getAllValues" in rustValue && typeof rustValue.getAllValues === "function") {
      const wasmList = rustValue;
      const wasmValues = wasmList.getAllValues();
      const list = new PseudoList();
      if (wasmValues.length > 0) {
        const firstValue = wasmValues[0];
        const nodeId = firstValue.nodeId;
        const node = model.getNodeObjectFromId(nodeId);
        list.initialize(node, wkri);
      }
      list.isSingle = wasmList.isSingle;
      for (const wasmValue of wasmValues) {
        const pseudoValue = PseudoValue.fromWasm(wasmValue, wkri);
        list.push(pseudoValue.getValue());
        list.__tileIds.push(wasmValue.tileId ?? null);
      }
      list.parent = list.parent ?? wkri;
      list.__alias = wasmList.nodeAlias;
      list.parenttileId = wasmValues.length > 0 ? PseudoValue.fromWasm(wasmValues[0], wkri).getParentTileId() ?? void 0 : void 0;
      list.__editable = true;
      return list;
    } else {
      return PseudoValue.fromWasm(rustValue, wkri);
    }
  }
  function wrapCard(wrapper, card, parentTileId) {
    return card.cardinality === "n" ? new CardListViewModel(wrapper, card) : new CardViewModel(wrapper, card, parentTileId, "1");
  }
  function bySlug(cards, vms) {
    const index2 = /* @__PURE__ */ new Map();
    cards.forEach((card, i) => {
      if (card.slug) index2.set(card.slug, vms[i]);
      if (card.card_id) index2.set(card.card_id, vms[i]);
    });
    return index2;
  }
  async function widgetValue(wrapper, alias, tileId) {
    var _a2, _b2;
    const pending = wrapper.pendingValue(tileId, alias);
    if (pending) return pending.value;
    if (tileId === null) return null;
    for (const pseudo of await wrapper.retrievePseudo(alias) ?? []) {
      if (Array.isArray(pseudo)) {
        const index2 = ((_a2 = pseudo.__tileIds) == null ? void 0 : _a2.indexOf(tileId)) ?? -1;
        if (index2 >= 0) return await pseudo[index2];
      } else if (((_b2 = pseudo == null ? void 0 : pseudo.tile) == null ? void 0 : _b2.tileId) === tileId) {
        return pseudo.getValue();
      }
    }
    return null;
  }
  CardViewModel = class {
    constructor(wrapper, card, parentTileId, cardinality) {
      __publicField(this, "then");
      __publicField(this, "$card");
      const tileId = card.tile_id ?? null;
      const cards = (card.cards ?? []).map((child) => wrapCard(wrapper, child, tileId));
      this.$card = {
        cardId: card.card_id,
        name: card.name,
        slug: card.slug,
        tileId,
        cardinality,
        widgets: (card.widgets ?? []).map((w) => w.node_alias).filter(Boolean),
        cards
      };
      const widgets = new Set(this.$card.widgets);
      const children = bySlug(card.cards ?? [], cards);
      const slug = this.$card.slug;
      return new Proxy(this, {
        get: (object, key) => {
          if (typeof key === "symbol" || key in object) return object[key];
          if (widgets.has(key)) {
            return new AttrPromise((resolve, reject) => widgetValue(wrapper, key, tileId).then(resolve, reject));
          }
          return children.get(key);
        },
        set: (_object, key, value) => {
          const k = String(key);
          if (!widgets.has(k)) {
            throw Error(`Card '${slug}' has no widget '${k}'`);
          }
          if (tileId !== null) {
            wrapper.recordEdit({
              op: "set",
              tile: tileId,
              alias: k,
              value
            });
            wrapper.setPendingValue(tileId, k, value);
          } else if (cardinality === "n") {
            throw Error(`${slug} is multi-valued: set values on one of its instances`);
          } else {
            wrapper.recordEdit({
              op: "set",
              parent: parentTileId,
              alias: k,
              value
            });
            wrapper.setPendingValue(null, k, value);
          }
          return true;
        }
      });
    }
  };
  CardListViewModel = class extends Array {
    constructor(wrapper, card) {
      super();
      __publicField(this, "$card");
      if (card === void 0) return;
      this.$card = {
        cardId: card.card_id,
        name: card.name,
        slug: card.slug,
        cardinality: "n"
      };
      for (const instance of card.instances ?? []) {
        this.push(new CardViewModel(wrapper, {
          ...card,
          ...instance
        }, null, "n"));
      }
    }
  };
  RootCardViewModel = class {
    constructor(wrapper, rootCards) {
      __publicField(this, "then");
      __publicField(this, "$cards");
      this.$cards = rootCards.map((card) => wrapCard(wrapper, card, null));
      const index2 = bySlug(rootCards, this.$cards);
      return new Proxy(this, {
        get: (object, key) => {
          if (typeof key === "symbol" || key in object) return object[key];
          return index2.get(key);
        }
      });
    }
    [Symbol.iterator]() {
      return this.$cards[Symbol.iterator]();
    }
    async __has(key) {
      return this[key] !== void 0;
    }
  };
  function wrapEntries(raw, wrap) {
    const entries = raw instanceof Map ? [
      ...raw.entries()
    ] : Object.entries(raw);
    return new Map(entries.map(([key, value]) => [
      key,
      wrap(deepFreeze(plain(value)))
    ]));
  }
  function normalizeModelName(name) {
    return name.toLowerCase().replace(/[^a-z0-9]/g, "");
  }
  class ConfigurationOptions {
    constructor() {
      __publicField(this, "graphs", null);
      __publicField(this, "eagerLoadGraphs", false);
      __publicField(this, "defaultAllowAllNodegroups", false);
    }
  }
  class ResourceInstanceWrapper {
    constructor(wkri, model, resource, pruneTiles = true, lazy = false, assumeTilesComprehensiveForNodegroup = true) {
      __publicField(this, "wkri");
      __publicField(this, "model");
      __publicField(this, "handle");
      __publicField(this, "resource");
      __publicField(this, "_pseudoCache", /* @__PURE__ */ new Map());
      __publicField(this, "cache");
      __publicField(this, "scopes");
      __publicField(this, "tilesLoaded", false);
      __publicField(this, "pruneTiles", true);
      __publicField(this, "_pendingEdits", []);
      __publicField(this, "_pendingValues", /* @__PURE__ */ new Map());
      __publicField(this, "_traversalMode", "node");
      const constructorStart = performance.now();
      this.wkri = wkri;
      this.model = model;
      this.pruneTiles = pruneTiles;
      if (resource && !(resource instanceof Resource)) {
        throw TypeError("A resource instance wrapper takes a Resource (a registry's getFull, or Resource.create), not a resource handle or JSON");
      }
      let t0 = performance.now();
      if (resource) {
        this.handle = createInstanceWrapperForResource(resource.handle, this.model.staticStore.registry.handle, model.modelId);
        this.resource = resource;
        recordNativeTiming("createInstanceWrapperForResource", performance.now() - t0);
      } else {
        this.handle = createInstanceWrapperForModel(model.modelId, wkri.id);
        recordNativeTiming("createInstanceWrapperForModel", performance.now() - t0);
      }
      this._pseudoCache = /* @__PURE__ */ new Map();
      this.cache = resource ? resource.handle.__cache : void 0;
      this.scopes = resource ? resource.handle.__scopes : void 0;
      if (typeof this.handle.setLazy === "function") {
        t0 = performance.now();
        this.handle.setLazy(lazy);
        recordNativeTiming("setLazy", performance.now() - t0);
      }
      if (resource && typeof this.handle.setTileLoader === "function") {
        const resourceId = resource.resourceInstance.resourceInstanceId;
        t0 = performance.now();
        this.handle.setTileLoader(async (nodegroupId) => {
          const tiles = await this.model.staticStore.loadTiles(resourceId, nodegroupId);
          return tiles.map((tile) => tile.handle);
        });
        recordNativeTiming("setTileLoader", performance.now() - t0);
      }
      let tilesLoaded = false;
      if (typeof this.handle.tilesLoaded === "function") {
        t0 = performance.now();
        tilesLoaded = this.handle.tilesLoaded();
        recordNativeTiming("tilesLoaded (constructor)", performance.now() - t0);
      }
      if (!tilesLoaded && resource && resource.tilesLoaded && typeof this.handle.loadTilesFromResource === "function") {
        t0 = performance.now();
        loadTilesFromResource(this.handle, resource.handle, assumeTilesComprehensiveForNodegroup);
        recordNativeTiming("loadTilesFromResource", performance.now() - t0);
      }
      if (pruneTiles && resource) {
        t0 = performance.now();
        this.pruneResourceTiles();
        recordNativeTiming("pruneResourceTiles", performance.now() - t0);
      }
      recordNativeTiming("constructor total", performance.now() - constructorStart);
    }
    async ensureTilesLoaded() {
      var _a2;
      if (!this.handle.tilesLoaded()) {
        if (this.resource && ((_a2 = this.resource.handle.tiles) == null ? void 0 : _a2.length) > 0) {
          loadTilesFromResource(this.handle, this.resource.handle, true);
          return;
        }
        const tileLoader = typeof this.handle.getTileLoader === "function" ? this.handle.getTileLoader() : null;
        if (tileLoader) {
          const tiles = await tileLoader(null);
          if (tiles && tiles.length > 0) {
            this.handle.appendTiles(tiles);
          }
          return;
        }
        const resourceId = this.handle.getResourceId();
        const fullResource = await this.model.staticStore.ensureFullResource(resourceId);
        if (fullResource && fullResource.tilesLoaded) {
          loadTilesFromResource(this.handle, fullResource.handle, true);
        }
      }
    }
    async fetchNodegroupTiles(nodegroupId) {
      const tileLoader = typeof this.handle.getTileLoader === "function" ? this.handle.getTileLoader() : null;
      let tiles;
      if (tileLoader) {
        tiles = await tileLoader(nodegroupId);
      } else {
        const resourceId = this.handle.getResourceId();
        if (!resourceId) {
          return;
        }
        tiles = (await this.model.staticStore.loadTiles(resourceId, nodegroupId)).map((tile) => tile.handle);
      }
      this.handle.appendFetchedTiles(tiles ?? [], nodegroupId);
    }
    async fetchNodegroups(nodegroupIds) {
      if (nodegroupIds.length === 0) {
        return;
      }
      const remaining = this.handle.fetchFromTileSource(nodegroupIds);
      for (const nodegroupId of remaining) {
        await this.fetchNodegroupTiles(nodegroupId);
      }
    }
    static _pendingKey(tileId, alias) {
      return `${tileId ?? ""}/${alias}`;
    }
    assign(tile, node, key, value) {
      node = node ?? this.model.getRootNode();
      const child = this.model.getChildNodes(node.nodeId).get(key);
      if (!child) {
        throw Error(`${node.alias} has no child ${key}`);
      }
      const nodegroupId = child.nodegroupId;
      if (tile && tile.nodegroupId === nodegroupId) {
        this.recordEdit({
          op: "set",
          tile: tile.tileId,
          alias: key,
          value
        });
      } else {
        const nodegroup = nodegroupId ? this.model.getNodegroupObjects().get(nodegroupId) : void 0;
        if ((nodegroup == null ? void 0 : nodegroup.cardinality) === "n") {
          throw Error(`${key} is multi-valued: push to its list, or set values on one of its items`);
        }
        this.recordEdit({
          op: "set",
          parent: (tile == null ? void 0 : tile.tileId) ?? null,
          alias: key,
          value
        });
      }
      this._pendingValues.set(ResourceInstanceWrapper._pendingKey(tile == null ? void 0 : tile.tileId, key), value);
    }
    pendingValue(tileId, key) {
      const pendingKey = ResourceInstanceWrapper._pendingKey(tileId, key);
      return this._pendingValues.has(pendingKey) ? {
        value: this._pendingValues.get(pendingKey)
      } : void 0;
    }
    setPendingValue(tileId, key, value) {
      this._pendingValues.set(ResourceInstanceWrapper._pendingKey(tileId, key), value);
    }
    recordEdit(op) {
      const aliases = op.op === "set" ? [
        op.alias
      ] : op.op === "add" ? Object.keys(op.values ?? {}) : [];
      for (const alias of aliases) {
        this.handle.checkEditable(alias);
      }
      this._pendingEdits.push(op);
      return this._pendingEdits.length - 1;
    }
    hasPendingEdits() {
      return this._pendingEdits.length > 0;
    }
    commitEdits() {
      const ops = this._pendingEdits;
      this.discardEdits();
      if (ops.length === 0) {
        return {
          upserted: [],
          removed: []
        };
      }
      return this.handle.applyEdits(ops);
    }
    discardEdits() {
      this._pendingEdits = [];
      this._pendingValues = /* @__PURE__ */ new Map();
      this._pseudoCache = /* @__PURE__ */ new Map();
    }
    pruneResourceTiles() {
      this.handle.pruneResourceTiles();
    }
    async retrievePseudo(key, dflt = null, raiseError = false) {
      let result = this._pseudoCache.get(key);
      if (result instanceof Promise) {
        result = await result;
      }
      if (Array.isArray(result) && result.length > 0) {
        return result;
      }
      const rustValue = this.handle.getCachedPseudo(key);
      if (rustValue) {
        const wrappedValue = wrapRustPseudo(rustValue, this.wkri, this.model);
        const wrappedArray = [
          wrappedValue
        ];
        this._pseudoCache.set(key, wrappedArray);
        return wrappedArray;
      }
      if (raiseError) {
        throw Error(`Unset key ${key}`);
      }
      return dflt;
    }
    async hasPseudo(key) {
      const value = await this.retrievePseudo(key, null, false);
      return value !== null && value !== void 0;
    }
    setPseudo(key, value) {
      this._pseudoCache.set(key, value);
    }
    async setDefaultPseudo(key, value) {
      const existingValue = await this.retrievePseudo(key, null, false);
      if (existingValue !== null) {
        return existingValue;
      }
      this._pseudoCache.set(key, value);
      return value;
    }
    async loadNodes(aliases) {
      for (const key of aliases) {
        await this.retrievePseudo(key);
      }
    }
    getName(update = false) {
      this.getDescriptors(update);
      return this.handle.getName();
    }
    getDescriptors(update = false) {
      return new ResourceDescriptors(this.handle.getDescriptors(update));
    }
    getValuesAtPath(path, filterTileId) {
      const rustValue = this.handle.getValuesAtPath(path, filterTileId);
      return wrapRustPseudo(rustValue, this.wkri, this.model);
    }
    async getViewModelsAtPath(path, filterTileId) {
      const pathInfo = this.handle.resolvePath(path);
      const { nodegroupId } = pathInfo;
      if (!this.handle.isNodegroupLoaded(nodegroupId)) {
        if (!this.handle.getResourceId()) {
          return null;
        }
        const toFetch = this.handle.nodegroupsToFetch(nodegroupId);
        await this.fetchNodegroups(toFetch.length ? toFetch : [
          nodegroupId
        ]);
      }
      const pseudo = this.getValuesAtPath(path, filterTileId);
      if (!pseudo) return null;
      return pseudo.getValue();
    }
    allEntries() {
      return this._pseudoCache.entries();
    }
    get traversalMode() {
      return this._traversalMode;
    }
    set traversalMode(mode) {
      if (mode !== "node" && mode !== "card") {
        throw Error(`traversalMode must be 'node' or 'card', got '${mode}'`);
      }
      this._traversalMode = mode;
    }
    async getRootViewModel() {
      if (this._traversalMode === "card") {
        const unloaded = this.model.getNodegroupIds().filter((id) => !this.handle.isNodegroupLoaded(id));
        if (unloaded.length && this.handle.getResourceId()) {
          await this.fetchNodegroups(unloaded);
        }
        return new RootCardViewModel(this, this.handle.serializeRootCards() ?? []);
      }
      const root = await this.getRoot();
      let value = null;
      if (root) {
        const rootValue = await root.getValue();
        if (!Array.isArray(rootValue)) {
          value = rootValue;
        }
      }
      if (!value || !(value instanceof SemanticViewModel)) {
        throw Error(`Tried to get root on ${this.model.wkrm.modelClassName}, which has no root`);
      }
      return value;
    }
    getOrmAttribute(key) {
      let promise;
      if (this.resource === null) ;
      else {
        promise = new Promise((resolve) => {
          resolve();
        });
      }
      return new AttrPromise((resolve) => {
        return promise.then(() => this.getRootViewModel()).then((root) => resolve(root[key]));
      });
    }
    async getRoot() {
      const node = this.model.getRootNode();
      if (!node) {
        return void 0;
      }
      const alias = node.alias;
      if (!(typeof alias == "string")) {
        throw Error(`Alias missing for node ${node.nodeId}`);
      }
      const rootPseudo = this.handle.getRootPseudo();
      if (rootPseudo) {
        return PseudoValue.fromWasm(rootPseudo, this.wkri);
      }
      const rustValue = this.handle.makePseudoValue(alias, null, true, false);
      const value = wrapRustPseudo(rustValue, this.wkri, this.model);
      return value;
    }
    setOrmAttribute(key, value) {
      return this.getRootViewModel().then((root) => {
        if (root) {
          root[key] = value;
        } else {
          throw Error(`Tried to set ${key} on ${self}, which has no root`);
        }
      });
    }
    async populate(lazy) {
      var _a2, _b2, _c2;
      const populateStart = performance.now();
      const nodegroupObjs = this.model.getNodegroupObjects();
      const rootNode = this.model.getRootNode();
      if (rootNode.alias === null) {
        throw Error("Cannot populate a model with no proper root node");
      }
      try {
        if (!lazy) {
          let t02 = performance.now();
          const loaded = this.handle.tilesLoaded();
          recordNativeTiming("tilesLoaded (populate)", performance.now() - t02);
          if (!loaded) {
            t02 = performance.now();
            await this.ensureTilesLoaded();
            recordNativeTiming("ensureTilesLoaded", performance.now() - t02);
          }
        }
        const nodegroupIds = [
          ...nodegroupObjs.keys()
        ];
        const t0 = performance.now();
        const result = this.handle.populate(lazy, nodegroupIds, rootNode.alias);
        recordNativeTiming("populate", performance.now() - t0);
        const allNodegroups = /* @__PURE__ */ new Map();
        const updatedNodegroups = result.allNodegroupsMap;
        (_a2 = result.free) == null ? void 0 : _a2.call(result);
        if (updatedNodegroups instanceof Map) {
          for (const [key, value] of updatedNodegroups.entries()) {
            if (typeof value === "boolean") {
              allNodegroups.set(key, value);
            }
          }
        } else {
          for (const [key, value] of Object.entries(updatedNodegroups)) {
            if (typeof value === "boolean") {
              allNodegroups.set(key, value);
            }
          }
        }
        this._pseudoCache = /* @__PURE__ */ new Map();
        recordNativeTiming("populate total", performance.now() - populateStart);
      } catch (error) {
        const resourceId = ((_c2 = (_b2 = this.handle).getResourceId) == null ? void 0 : _c2.call(_b2)) || "unknown";
        console.error(`[populate] Rust implementation failed for resource ${resourceId}:`, error);
        throw new Error(`populate failed for resource ${resourceId}: ${error}`);
      }
    }
    async getValueCache(build = true, getMeta = void 0) {
      if (build) {
        this.cache = await this.buildValueCache(getMeta);
      }
      return this.cache;
    }
    async buildValueCache(getMeta) {
      await this.ensureTilesLoaded();
      const store = this.model.staticStore;
      const build = () => this.handle.valueCache(store.registry.handle, this.cache ?? null);
      let built = build();
      const unknown = [
        ...new Set(built.unknownReferences.map((reference) => reference.referenced_id))
      ];
      if (unknown.length > 0 && store.archesClient) {
        await Promise.all(unknown.map((id) => store.getMeta(id, false).catch(() => null)));
        built = build();
      }
      for (const warning of built.warnings) {
        console.warn(warning);
      }
      if (getMeta) {
        for (const entry of Object.values(built.cache.resources)) {
          const meta = await getMeta(entry);
          if (meta) {
            entry.meta = meta;
          }
        }
      }
      return built.cache;
    }
    release() {
      this._pseudoCache.clear();
      this.cache = void 0;
      this.scopes = void 0;
      this.handle.release();
      this.resource = void 0;
    }
  }
  function mutation(kind, params) {
    return {
      [kind]: params
    };
  }
  function graphHandle(graph, where) {
    if (!(graph instanceof Graph)) {
      throw TypeError(`${where} takes a Graph (Graph.fromJson, or a client's getGraph), not a graph handle or JSON`);
    }
    return graph.handle;
  }
  function translatable(value) {
    return typeof value === "string" ? value : value.toJSON();
  }
  GraphMutator = class {
    constructor(baseGraph, options = {}) {
      __publicField(this, "baseGraph");
      __publicField(this, "mutations");
      __publicField(this, "autocreateCard");
      this.baseGraph = baseGraph;
      this.mutations = [];
      this.autocreateCard = options.autocreateCard === void 0 || options.autocreateCard;
    }
    addSemanticNode(parentAlias, alias, name, cardinality, ontologyClass, parentProperty, description, options = {}, config) {
      return this._addGenericNode(parentAlias, alias, name, cardinality, "semantic", ontologyClass, parentProperty, description, options, config);
    }
    addConceptNode(parentAlias, alias, name, collection, cardinality, ontologyClass, parentProperty, description, options = {}, config) {
      config = config || {};
      if (collection == null ? void 0 : collection.id) {
        config["rdmCollection"] = collection.id;
      }
      const { is_list, ...nodeOptions } = options;
      return this._addGenericNode(parentAlias, alias, name, cardinality, is_list ? "concept-list" : "concept", ontologyClass, parentProperty, description, nodeOptions, config);
    }
    addStringNode(parentAlias, alias, name, cardinality, ontologyClass, parentProperty, description, options = {}, config) {
      return this._addGenericNode(parentAlias, alias, name, cardinality, "string", ontologyClass, parentProperty, description, options, config);
    }
    addCard(nodegroup, name, component, options = {}, config) {
      const optional2 = (value) => value ? translatable(value) : null;
      this.mutations.push(mutation("AddCard", {
        nodegroup_id: typeof nodegroup === "string" ? nodegroup : nodegroup.nodegroupId,
        name: translatable(name),
        component_id: (component == null ? void 0 : component.id) ?? null,
        options: {
          active: options.active ?? null,
          cssclass: options.cssclass ?? null,
          helpenabled: options.helpenabled ?? null,
          helptext: optional2(options.helptext),
          helptitle: optional2(options.helptitle),
          instructions: optional2(options.instructions),
          is_editable: options.is_editable ?? null,
          description: optional2(options.description),
          sortorder: options.sortorder ?? null,
          visible: options.visible ?? null
        },
        config: config ?? null
      }));
      return this;
    }
    _addGenericNode(parentAlias, alias, name, cardinality, datatype, ontologyClass, parentProperty, description, options = {}, config) {
      this.mutations.push(mutation("AddNode", {
        parent_alias: parentAlias,
        alias,
        name,
        cardinality,
        datatype,
        ontology_class: ontologyClass,
        parent_property: parentProperty,
        description: description ?? null,
        config: config ?? null,
        options
      }));
      return this;
    }
    addWidgetToCard(nodeId, widget, name, config, options = {}) {
      this.mutations.push(mutation("AddWidgetToCard", {
        node_id: nodeId,
        widget_id: widget.id,
        label: name,
        config,
        sortorder: options.sortorder ?? null,
        visible: options.visible ?? null
      }));
      return this;
    }
    apply() {
      return Graph.from(applyGraphMutations(graphHandle(this.baseGraph, "GraphMutator"), JSON.stringify({
        mutations: this.mutations,
        options: {
          autocreate_card: this.autocreateCard,
          autocreate_widget: this.autocreateCard
        }
      })));
    }
  };
  ResourceModelWrapper = class {
    constructor(wkrm, graph, viewModelClass, defaultAllow, store = staticStore) {
      __publicField(this, "_backend");
      __publicField(this, "wkrm");
      __publicField(this, "viewModelClass");
      __publicField(this, "pruneTiles", true);
      __publicField(this, "staticStore", staticStore);
      __publicField(this, "_nodes", null);
      __publicField(this, "_nodesByAlias", null);
      __publicField(this, "_rootNodeId", null);
      __publicField(this, "_edges", null);
      __publicField(this, "_nodegroups", null);
      __publicField(this, "_graph", null);
      if (typeof defaultAllow !== "boolean") {
        throw Error("new ResourceModelWrapper(wkrm, graph, viewModelClass, defaultAllow) needs defaultAllow: true (every nodegroup readable) or false (each denied until granted)");
      }
      this.wkrm = wkrm;
      this._backend = createResourceModelWrapper(wkrm, graphHandle(graph, "new ResourceModelWrapper"), defaultAllow);
      this.pruneTiles = !defaultAllow;
      this.viewModelClass = viewModelClass ?? void 0;
      this.staticStore = store;
    }
    get graph() {
      if (!this._graph) {
        this._graph = Graph.from(this._backend.graph);
      }
      return this._graph;
    }
    set graph(g) {
      graphHandle(g, "ResourceModelWrapper.graph =");
      this._backend.graph = safeStringify(g.toJSON());
      this._clearCaches();
    }
    get nodes() {
      if (!this._nodes) {
        const raw = this._backend.nodes;
        if (raw) this._nodes = wrapEntries(raw, (json) => new Node(json));
      }
      return this._nodes;
    }
    get nodesByAlias() {
      if (!this._nodesByAlias) {
        const nodes = this.nodes;
        if (nodes) {
          this._nodesByAlias = /* @__PURE__ */ new Map();
          for (const node of nodes.values()) {
            if (node.alias) this._nodesByAlias.set(node.alias, node);
          }
        }
      }
      return this._nodesByAlias;
    }
    get edges() {
      if (!this._edges) {
        const raw = this._backend.edges;
        if (raw) this._edges = raw instanceof Map ? raw : new Map(Object.entries(raw));
      }
      return this._edges;
    }
    get nodegroups() {
      if (!this._nodegroups) {
        const raw = this._backend.nodegroups;
        if (raw) this._nodegroups = wrapEntries(raw, (json) => new Nodegroup(json));
      }
      return this._nodegroups;
    }
    _clearCaches() {
      this._nodes = null;
      this._nodesByAlias = null;
      this._rootNodeId = null;
      this._edges = null;
      this._nodegroups = null;
      this._graph = null;
    }
    getRootNode() {
      if (this._rootNodeId === null) {
        const root = plain(this._backend.getRootNode());
        this._rootNodeId = root.nodeid;
      }
      return this.getNodeObjectFromId(this._rootNodeId);
    }
    getChildNodes(nodeId) {
      const byAlias = this.getNodeObjectsByAlias();
      return new Map(this.getChildNodeAliases(nodeId).map((alias) => [
        alias,
        byAlias.get(alias)
      ]));
    }
    getChildNodeAliases(nodeId) {
      return this._backend.getChildNodeAliases(nodeId);
    }
    get modelId() {
      return this._backend.modelId ?? this.wkrm.graphId;
    }
    getNodeObjectFromAlias(alias) {
      const node = this.getNodeObjectsByAlias().get(alias);
      if (!node) throw Error(`Node not found in model: ${alias}`);
      return node;
    }
    getNodeObjectFromId(id) {
      const node = this.getNodeObjects().get(id);
      if (!node) throw Error(`Node not found in model: ${id}`);
      return node;
    }
    getNodeIdFromAlias(alias) {
      return this._backend.getNodeIdFromAlias(alias);
    }
    getNodegroupIds() {
      return this._backend.getNodegroupIds();
    }
    getNodegroupName(nodegroupId) {
      return this._backend.getNodegroupName(nodegroupId);
    }
    createPseudoNode(alias) {
      return this._backend.createPseudoNode(alias);
    }
    createPseudoNodeChild(childNode, parent) {
      return this._backend.createPseudoNodeChild(childNode, parent);
    }
    getRoot() {
      const node = this.getRootNode();
      const pseudoNode = this.createPseudoNode(node.alias);
      return new NodeViewModel(pseudoNode, this);
    }
    buildNodes() {
      this._clearCaches();
    }
    getNodeObjects() {
      if (!this.nodes) {
        this.buildNodes();
      }
      if (!this.nodes) {
        throw Error("Could not build nodes");
      }
      return this.nodes;
    }
    getNodeObjectsByAlias() {
      if (!this.nodesByAlias) {
        this.buildNodes();
      }
      if (!this.nodesByAlias) {
        throw Error("Could not build nodes");
      }
      return this.nodesByAlias;
    }
    getEdges() {
      if (!this.edges) {
        this.buildNodes();
      }
      if (!this.edges) {
        throw Error("Could not build edges");
      }
      return this.edges;
    }
    getNodegroupObjects() {
      if (!this.nodegroups) {
        this.buildNodes();
      }
      if (!this.nodegroups) {
        throw Error("Could not build nodegroups");
      }
      return this.nodegroups;
    }
    getBranchPublicationIds(accessible) {
      const accessibleOnly = accessible || false;
      const nodes = [
        ...this.getNodeObjects().values()
      ];
      return [
        ...nodes.reduce((acc, node) => {
          if (node.sourceBranchPublicationId) {
            if (accessibleOnly) {
              if (this.isNodegroupPermitted(node.nodegroupId || "", null)) {
                acc.add(node.sourceBranchPublicationId);
              }
            } else {
              acc.add(node.sourceBranchPublicationId);
            }
          }
          return acc;
        }, /* @__PURE__ */ new Set())
      ];
    }
    getEdgeObjects() {
      return this.graph.edges;
    }
    getCollections(accessible) {
      const accessibleOnly = accessible || false;
      const nodes = [
        ...this.getNodeObjects().values()
      ];
      return [
        ...nodes.reduce((acc, node) => {
          var _a2;
          const collection = (_a2 = node.config) == null ? void 0 : _a2.rdmCollection;
          if ([
            "concept",
            "concept-list"
          ].includes(node.datatype) && collection) {
            if (accessibleOnly) {
              if (this.isNodegroupPermitted(node.nodegroupId || "", null)) {
                acc.add(collection);
              }
            } else {
              acc.add(collection);
            }
          }
          return acc;
        }, /* @__PURE__ */ new Set())
      ];
    }
    pruneGraph(keepFunctions) {
      this._backend.pruneGraph(keepFunctions);
      this._clearCaches();
    }
    getPruneTiles(pruneTiles) {
      if (pruneTiles === void 0) {
        pruneTiles = this.pruneTiles;
      }
      return pruneTiles;
    }
    async all(params = void 0) {
      const paramObj = params ?? {};
      const promises = [];
      for await (const resource of this.iterAll(paramObj)) {
        promises.push(resource);
      }
      return Promise.all(promises);
    }
    async *resourceGenerator(staticResources, lazy = false, pruneTiles) {
      for await (const staticResource of staticResources) {
        yield this.fromStaticResource(staticResource, lazy, pruneTiles);
      }
    }
    async *iterAll(params) {
      yield* this.resourceGenerator(this.staticStore.loadAll(this.wkrm.graphId, params.limit), params.lazy, params.pruneTiles);
    }
    async *summaryGenerator(staticSummaries, lazy = true) {
      for await (const summary of staticSummaries) {
        const summaryResource = new Resource(createStaticResourceFromSummary(summary));
        yield this.fromStaticResource(summaryResource, lazy, false);
      }
    }
    async *iterAllSummaries(params) {
      yield* this.summaryGenerator(this.staticStore.loadAllSummaries(this.wkrm.graphId, params.limit), true);
    }
    async allSummaries(params = void 0) {
      const paramObj = params || {
        limit: void 0
      };
      const promises = [];
      for await (const resource of this.iterAllSummaries(paramObj)) {
        promises.push(resource);
      }
      return Promise.all(promises);
    }
    async loadFullResource(id) {
      const fullResource = await this.staticStore.ensureFullResource(id);
      return this.fromStaticResource(fullResource, false, true);
    }
    async findStatic(id) {
      return await this.staticStore.loadOne(id);
    }
    async find(id, lazy = true, pruneTiles) {
      const rivm = await this.findStatic(id);
      const x = this.fromStaticResource(rivm, lazy, pruneTiles);
      return x;
    }
    setDefaultAllowAllNodegroups(defaultAllow) {
      this.pruneTiles = !defaultAllow;
      if (typeof this._backend.setDefaultAllowAllNodegroups === "function") {
        this._backend.setDefaultAllowAllNodegroups(defaultAllow);
      }
    }
    setPermittedNodegroups(permissions) {
      const rules = new Map([
        ...permissions
      ].map(([key, value]) => [
        key ?? "",
        value
      ]));
      this._backend.setPermittedNodegroups(getBackend() === "napi" ? Object.fromEntries(rules) : rules);
    }
    getPermittedNodegroups() {
      return new Map(Object.entries(this._backend.getPermittedNodegroups() ?? {}));
    }
    isNodegroupPermitted(nodegroupId, _tile2) {
      return this._backend.isNodegroupPermitted(nodegroupId ?? "");
    }
    makeInstance(id, resource, pruneTiles, lazy = false) {
      pruneTiles = this.getPruneTiles(pruneTiles);
      if (!this.viewModelClass) {
        throw Error(`Cannot instantiate without a viewModelClass in ${this.wkrm.modelClassName}`);
      }
      const instance = new this.viewModelClass(id, this.viewModelClass.prototype.__, (rivm) => new ResourceInstanceWrapper(rivm, this, resource, pruneTiles, lazy), null);
      return instance;
    }
    fromStaticResource(resource, lazy = false, pruneTiles) {
      const start = performance.now();
      if (!(resource instanceof Resource)) {
        throw TypeError("fromStaticResource takes a Resource (a registry's getFull, or Resource.create), not a resource handle or JSON");
      }
      const wkri = this.makeInstance(resource.resourceInstance.resourceInstanceId, resource, pruneTiles, lazy);
      recordNativeTiming("makeInstance", performance.now() - start);
      if (!wkri.$) {
        throw Error("Could not load resource from static definition");
      }
      const pop = wkri.$.populate(lazy).then(() => {
        recordNativeTiming("fromStaticResource total", performance.now() - start);
        return wkri;
      });
      return pop;
    }
    asTree() {
      return this._backend.asTree();
    }
  };
  function makeResourceModelWrapper(viewModelClass, wkrm, graph, defaultAllow, store = staticStore) {
    var _a2;
    let vmc;
    if (!viewModelClass) {
      const viewModelClassObj = {
        [wkrm.modelClassName]: (_a2 = class extends ResourceInstanceViewModel {
        }, __publicField(_a2, "_"), __publicField(_a2, "__"), _a2)
      };
      vmc = viewModelClassObj[wkrm.modelClassName];
    } else {
      vmc = viewModelClass;
    }
    const wrapper = new ResourceModelWrapper(wkrm, graph, vmc, defaultAllow, store);
    vmc.prototype.__ = wrapper;
    return vmc;
  }
  GraphManager = class {
    constructor(archesClient2, store = staticStore) {
      __publicField(this, "_initialized", false);
      __publicField(this, "_initializing");
      __publicField(this, "archesClient");
      __publicField(this, "graphs");
      __publicField(this, "wkrms");
      __publicField(this, "defaultAllow", false);
      __publicField(this, "staticStore", staticStore);
      this.archesClient = archesClient2;
      this.staticStore = store;
      this.graphs = /* @__PURE__ */ new Map();
      this.wkrms = /* @__PURE__ */ new Map();
    }
    getPruneTiles(pruneTiles) {
      if (pruneTiles === void 0) {
        pruneTiles = !this.defaultAllow;
      }
      return pruneTiles;
    }
    initialize(options) {
      if (typeof (options == null ? void 0 : options.defaultAllowAllNodegroups) !== "boolean") {
        return Promise.reject(Error("graphManager.initialize needs defaultAllowAllNodegroups: true (every nodegroup readable) or false (each denied until granted with setPermittedNodegroups)"));
      }
      this._initializing ?? (this._initializing = this.load(options));
      return this._initializing;
    }
    async load(options) {
      const configurationOptions = Object.assign(new ConfigurationOptions(), options);
      const graphJsons = await this.archesClient.getGraphs();
      this.defaultAllow = configurationOptions.defaultAllowAllNodegroups;
      let graphs = Object.entries(graphJsons["models"]);
      const allowedGraphs = configurationOptions.graphs;
      if (allowedGraphs !== null) {
        if (allowedGraphs === false) {
          throw Error("No current meaning of allowedGraphs === false");
        } else if (allowedGraphs !== true) {
          graphs = graphs.filter(([graphId, _]) => allowedGraphs.includes(graphId));
        }
      }
      graphs.forEach(([graphId, json]) => {
        const meta = json instanceof GraphMeta ? json : GraphMeta.create({
          ...json,
          graphid: json.graphid || graphId
        });
        if (!meta.graphId) meta.graphId = graphId;
        const wkrm = createWKRM(meta);
        this.wkrms.set(wkrm.modelClassName, wkrm);
      });
      if (configurationOptions.eagerLoadGraphs) {
        await Promise.all(graphs.map(([g]) => this.loadGraph(g, configurationOptions.defaultAllowAllNodegroups)));
      }
      this._initialized = true;
    }
    resolveWkrm(modelClassName) {
      var _a2;
      const exact = this.wkrms.get(modelClassName);
      if (exact !== void 0) {
        return exact;
      }
      const target = normalizeModelName(modelClassName);
      return [
        ...this.wkrms.values()
      ].find((w) => w.graphId === modelClassName) ?? ((_a2 = [
        ...this.wkrms.entries()
      ].find(([name]) => normalizeModelName(name) === target)) == null ? void 0 : _a2[1]);
    }
    unknownModel(modelClassName) {
      const known = [
        ...this.wkrms.keys()
      ].sort().join(", ") || "none: has initialize() run?";
      return Error(`No graph metadata for model ${modelClassName}. Give a model's class name (case and spaces aside) or its graph id; known: ${known}`);
    }
    async loadGraph(modelClass, defaultAllow) {
      defaultAllow = defaultAllow ?? this.defaultAllow;
      const modelClassName = typeof modelClass == "string" ? modelClass : modelClass.name;
      const wkrm = this.resolveWkrm(modelClassName);
      if (wkrm === void 0) {
        throw this.unknownModel(modelClassName);
      }
      const wrapper = this.graphs.get(wkrm.graphId);
      if (wrapper !== void 0) {
        return wrapper;
      }
      const graph = await this.archesClient.getGraph(wkrm.meta);
      if (!graph) {
        throw Error(`Could not load graph ${wkrm.graphId}`);
      }
      nodeConfigManager.loadFromGraph(graph);
      const model = typeof modelClass == "string" ? makeResourceModelWrapper(void 0, wkrm, graph, defaultAllow, this.staticStore) : makeResourceModelWrapper(modelClass, wkrm, graph, defaultAllow, this.staticStore);
      this.graphs.set(graph.graphId, model.prototype.__);
      return model.prototype.__;
    }
    async get(modelClass, defaultAllow) {
      let modelClassName;
      if (typeof modelClass == "string") {
        modelClassName = modelClass;
      } else {
        modelClassName = modelClass.name;
      }
      if (this._initializing === void 0) {
        throw Error("graphManager.get before initialize({ defaultAllowAllNodegroups })");
      }
      await this._initializing;
      const wkrm = this.resolveWkrm(modelClassName);
      if (wkrm === void 0) {
        throw this.unknownModel(modelClassName);
      }
      const wrapper = this.graphs.get(wkrm.graphId);
      if (wrapper === void 0) {
        return this.loadGraph(modelClass, defaultAllow);
      }
      return wrapper;
    }
    async getResource(resourceId, lazy = true, pruneTiles) {
      pruneTiles = this.getPruneTiles(pruneTiles);
      const rivm = await this.staticStore.loadOne(resourceId);
      const graphId = rivm.resourceInstance.graphId;
      let graph = this.graphs.get(graphId);
      if (!graph) {
        graph = await this.loadGraph(graphId, !pruneTiles);
        if (!graph) {
          throw Error(`Graph not found for resource ${resourceId}`);
        }
      }
      return graph.fromStaticResource(rivm, lazy, pruneTiles);
    }
  };
  graphManager = new GraphManager(archesClient);
  viewContext.graphManager = graphManager;
  buildGraphFromModelCsvs = function(graphCsv, nodesCsv, collectionsCsv, rdmNamespace, autocreateCard, autocreateWidget) {
    if (getBackend() === "napi") {
      const napi = getNapiModule();
      if (napi == null ? void 0 : napi.buildGraphFromModelCsvs) {
        return napi.buildGraphFromModelCsvs(graphCsv, nodesCsv, collectionsCsv ?? null, rdmNamespace, autocreateCard, autocreateWidget);
      }
    }
    return buildGraphFromModelCsvs$1(graphCsv, nodesCsv, collectionsCsv ?? null, rdmNamespace, autocreateCard, autocreateWidget);
  };
  validateModelCsvs = function(graphCsv, nodesCsv, collectionsCsv) {
    if (getBackend() === "napi") {
      const napi = getNapiModule();
      if (napi == null ? void 0 : napi.validateModelCsvs) {
        return napi.validateModelCsvs(graphCsv, nodesCsv, collectionsCsv ?? null);
      }
    }
    return validateModelCsvs$1(graphCsv, nodesCsv, collectionsCsv ?? null);
  };
  buildResourcesFromBusinessCsv = function(csvData, graph, collections, defaultLanguage, strictConcepts, uuidNamespace) {
    if (getBackend() === "napi") {
      const napi = getNapiModule();
      if (napi == null ? void 0 : napi.buildResourcesFromBusinessCsv) {
        return napi.buildResourcesFromBusinessCsv(csvData, safeStringify(graph), safeStringify(collections), defaultLanguage ?? "en", strictConcepts ?? null, uuidNamespace ?? null);
      }
    }
    return buildResourcesFromBusinessCsv$1(csvData, safeStringify(graph), safeStringify(collections), defaultLanguage ?? null, strictConcepts ?? null, uuidNamespace ?? null);
  };
  composeResourceLayers = function(resources, baseGraph, overlayGraphs = [], strict) {
    if (getBackend() === "napi") {
      const napi = getNapiModule();
      if (napi == null ? void 0 : napi.composeResourceLayers) {
        return napi.composeResourceLayers(safeStringify(resources), safeStringify(baseGraph), safeStringify(overlayGraphs), strict ?? null);
      }
    }
    return composeResourceLayers$1(safeStringify(resources), safeStringify(baseGraph), safeStringify(overlayGraphs), strict ?? null);
  };
  resourceLifecycleState = function(resource, lifecycle) {
    if (getBackend() === "napi") {
      const napi = getNapiModule();
      if (napi == null ? void 0 : napi.resourceLifecycleState) {
        return napi.resourceLifecycleState(safeStringify(resource), safeStringify(lifecycle ?? null));
      }
    }
    return resourceLifecycleState$1(safeStringify(resource), safeStringify(lifecycle ?? null));
  };
  transitionResourceLifecycle = function(resource, lifecycle, target, strict = true) {
    if (getBackend() === "napi") {
      const napi = getNapiModule();
      if (napi == null ? void 0 : napi.transitionResourceLifecycle) {
        return napi.transitionResourceLifecycle(safeStringify(resource), safeStringify(lifecycle ?? null), target, strict);
      }
    }
    return transitionResourceLifecycle$1(safeStringify(resource), safeStringify(lifecycle ?? null), target, strict);
  };
  class Cleanable extends String {
    constructor() {
      super(...arguments);
      __publicField(this, "__clean");
    }
  }
  class BaseRenderer {
    constructor() {
      __publicField(this, "renderExtension");
    }
    async render(asset) {
      if (!asset.$) {
        throw Error("Cannot render unloaded asset - do you want to await asset.retrieve()?");
      }
      const root = await await asset.$.getRootViewModel();
      return this.renderValue(root, 0);
    }
    async renderValue(value, depth) {
      if (value === null) {
        return null;
      }
      let newValue;
      if (value instanceof Promise) {
        value = await value;
      }
      if (value instanceof DomainValueViewModel) {
        newValue = this.renderDomainValue(value, depth);
      } else if (value instanceof DateViewModel) {
        newValue = this.renderDate(value, depth);
      } else if (value instanceof ConceptValueViewModel) {
        newValue = this.renderConceptValue(value, depth);
      } else if (value instanceof ResourceInstanceViewModel) {
        newValue = this.renderResourceReference(value, depth);
      } else if (value instanceof SemanticViewModel) {
        newValue = this.renderSemantic(value, depth);
      } else if (value instanceof Array) {
        newValue = this.renderArray(value, depth);
      } else if (value instanceof StringViewModel || value instanceof NonLocalizedStringViewModel || typeof value === "string") {
        newValue = this.renderString(value, depth);
      } else if (value instanceof BooleanViewModel) {
        newValue = this.renderBoolean(value, depth);
      } else if (value instanceof NumberViewModel) {
        newValue = this.renderNumber(value, depth);
      } else if (value instanceof GeoJSONViewModel) {
        newValue = this.renderGeoJSON(value, depth);
      } else if (value instanceof UrlViewModel) {
        newValue = this.renderUrl(await value, depth);
      } else {
        if (this.renderExtension) {
          const extensionRendered = this.renderExtension(value, depth);
          if (extensionRendered !== void 0) {
            return extensionRendered;
          }
        }
        if (value instanceof String && typeof value.forJson === "function") {
          newValue = value.toString();
        } else if (typeof (value == null ? void 0 : value.getDisplay) === "function") {
          newValue = await value.getDisplay();
        } else if (typeof (value == null ? void 0 : value.forJson) === "function") {
          newValue = this.renderBlock(await value.forJson(), depth);
        } else if (value instanceof Object) {
          newValue = this.renderBlock(value, depth);
        } else {
          newValue = value;
        }
      }
      return newValue;
    }
  }
  class Renderer extends BaseRenderer {
    async renderDomainValue(value, _depth) {
      return value;
    }
    async renderString(value, _depth) {
      return `${value}`;
    }
    async renderNumber(value, _depth) {
      return `${value}`;
    }
    async renderBoolean(value, _depth) {
      return value.toString();
    }
    async renderDate(value, _depth) {
      return value;
    }
    async renderConceptValue(value, _depth) {
      return value;
    }
    async renderResourceReference(value, _depth) {
      return value;
    }
    async renderSemantic(value, depth) {
      return this.renderBlock(await value.toObject(), depth);
    }
    async renderUrl(value, _depth) {
      return value;
    }
    async renderGeoJSON(value, _depth) {
      return await value.forJson();
    }
    renderBlock(block, depth) {
      return Promise.all(Object.entries(block).map(([key, value]) => this.renderValue(value, depth + 1).then((val) => [
        key,
        val
      ]))).then(Object.fromEntries);
    }
    async renderArray(value, depth) {
      return Promise.all(value.map((val) => this.renderValue(val, depth + 1)));
    }
  }
  class MarkdownRenderer extends Renderer {
    constructor(callbacks) {
      super();
      __publicField(this, "conceptValueToUrl");
      __publicField(this, "dateToText");
      __publicField(this, "domainValueToUrl");
      __publicField(this, "resourceReferenceToUrl");
      __publicField(this, "geojsonToUrl");
      __publicField(this, "nodeToUrl");
      this.conceptValueToUrl = callbacks.conceptValueToUrl;
      this.dateToText = callbacks.dateToText;
      this.domainValueToUrl = callbacks.domainValueToUrl;
      this.resourceReferenceToUrl = callbacks.resourceReferenceToUrl;
      this.geojsonToUrl = callbacks.geojsonToUrl;
      this.nodeToUrl = callbacks.nodeToUrl;
      this.renderExtension = callbacks.extensionToMarkdown;
    }
    fragment(input) {
      const { text, clean } = renderMarkdownFragment$1(input);
      const wrapper = new Cleanable(text);
      wrapper.__clean = clean;
      return wrapper;
    }
    async renderUrl(value, _depth) {
      return this.fragment({
        kind: "url",
        text: `${value}`,
        href: value.href()
      });
    }
    async renderDomainValue(domainValue, _) {
      const value = await domainValue.getValue();
      const url = this.domainValueToUrl ? await this.domainValueToUrl(domainValue) : null;
      return this.fragment({
        kind: "domain_value",
        id: value.id,
        text: value.toString(),
        url: url || null,
        clean: domainValue.toString()
      });
    }
    async renderDate(date, _) {
      const value = await date;
      const text = this.dateToText ? await this.dateToText(value) : value.toISOString();
      return this.fragment({
        kind: "date",
        text
      });
    }
    async renderConceptValue(conceptValue, _) {
      var _a2, _b2;
      const value = await conceptValue.getValue();
      const url = this.conceptValueToUrl ? await this.conceptValueToUrl(conceptValue) : null;
      return this.fragment({
        kind: "concept_value",
        id: value.id,
        text: value.value,
        url: url || null,
        concept_id: ((_a2 = value.__concept) == null ? void 0 : _a2.id) ?? null,
        concept_source: ((_b2 = value.__concept) == null ? void 0 : _b2.source) ?? null,
        clean: conceptValue.toString()
      });
    }
    async renderResourceReference(rivm, _) {
      const value = await rivm.forJson(false);
      const url = this.resourceReferenceToUrl ? await this.resourceReferenceToUrl(rivm) : null;
      return this.fragment({
        kind: "resource_reference",
        id: value.id,
        graph_id: value.graphId ?? "",
        title: value.title || value.type || "Resource",
        url: url || null,
        clean: rivm.toString()
      });
    }
    async renderGeoJSON(geojson, _depth) {
      const label = geojson.toString();
      const url = this.geojsonToUrl ? await this.geojsonToUrl(geojson) : null;
      if (url) {
        return this.fragment({
          kind: "geojson",
          label,
          url
        });
      }
      return await geojson.forJson();
    }
  }
  class FlatMarkdownRenderer extends MarkdownRenderer {
    async renderSemantic(vm, depth) {
      const childAliases = vm.__parentWkri.$.model.getChildNodeAliases(vm.__node.nodeId);
      const nodes = Object.fromEntries(childAliases.map((alias) => [
        alias,
        vm.__parentWkri.$.model.getNodeObjectFromAlias(alias)
      ]));
      const block = await super.renderSemantic(vm, depth);
      const entries = Object.entries(block).map(([key, value]) => {
        const node = nodes[key];
        return {
          name: node.name,
          url: this.nodeToUrl ? this.nodeToUrl(node) : null,
          alias: node.alias,
          value: value === null || typeof value === "string" || value instanceof String || typeof value !== "object" ? `${value}` : JSON.stringify(value)
        };
      });
      return renderMarkdownFragment$1({
        kind: "flat_semantic",
        node_name: vm.__node.name,
        entries
      }).text;
    }
    async renderArray(value, depth) {
      const rows = await super.renderArray(value, depth);
      if (value instanceof PseudoList || value.indexOf("\n") != -1) {
        return rows.map((x) => `${x}`).join("\n");
      } else {
        return rows.join(", ");
      }
    }
    async renderString(value, _depth) {
      if (value.indexOf("\n") != -1) {
        value = "\n    " + value.split("\n").join("\n    ");
      }
      return value;
    }
  }
  renderers = Object.freeze(Object.defineProperty({
    __proto__: null,
    Cleanable,
    FlatMarkdownRenderer,
    MarkdownRenderer
  }, Symbol.toStringTag, {
    value: "Module"
  }));
  version = "2.0.0-alpha.159";
  registerAlizarinTimingGetter(getTimingStats);
  registerWasmTimingGetter(getWasmTimings);
  let _wasmReadyResolve;
  wasmReady = new Promise((resolve) => {
    _wasmReadyResolve = resolve;
  });
  const _origInitWasm = initWasm;
  _wrappedInitWasm = async function() {
    await _origInitWasm();
    _wasmReadyResolve();
  };
  Object.defineProperty(_wrappedInitWasm, "name", {
    value: "initWasm"
  });
  Promise.resolve().then(() => _wrappedInitWasm().catch((e) => {
    console.debug("[alizarin] Auto-init WASM deferred:", (e == null ? void 0 : e.message) || e);
  }));
  AlizarinModel = ResourceInstanceViewModel;
  setCurrentLanguage = setCurrentLanguage$2;
  getCurrentLanguage = getCurrentLanguage$2;
  slugify = slugify$1;
})();
export {
  parseStaticGraph as $,
  AlizarinModel as A,
  createWKRM as B,
  CUSTOM_DATATYPES as C,
  ensureWasmRdmCache as D,
  extensionCacheEntry as E,
  foldMayMatch$1 as F,
  GraphManager as G,
  formatMemoryUsage as H,
  getCurrentLanguage as I,
  getDescriptorLanguages$1 as J,
  getMemoryUsage as K,
  getRdmNamespaceRaw$1 as L,
  getTimingStats as M,
  getWKRMClass as N,
  graphManager as O,
  hasDeriveProvider$1 as P,
  hasExtensionMutation$1 as Q,
  RDM as R,
  StaticStore as S,
  _wrappedInitWasm as T,
  interfaces as U,
  logTimingStats as V,
  mergeResources$1 as W,
  nodeConfig as X,
  _parseSkosXml as Y,
  _parseSkosXmlToCollection as Z,
  _collectionToSkosXml as _,
  __tla,
  getBackend as a,
  registerDeriveProvider$1 as a0,
  renderers as a1,
  resetTimingStats as a2,
  resourceLifecycleState as a3,
  setBackend as a4,
  setCurrentLanguage as a5,
  setDescriptorLanguages$1 as a6,
  setNapiModule as a7,
  setRdmNamespace$1 as a8,
  setWasmModule as a9,
  setWasmURL as aa,
  slugify as ab,
  staticStore as ac,
  staticTypes as ad,
  tilesToTree$1 as ae,
  index as af,
  transitionResourceLifecycle as ag,
  treeToTiles$1 as ah,
  utils as ai,
  validateModelCsvs as aj,
  version as ak,
  viewModels as al,
  registerExtensionMutation$1 as b,
  registerNodeConfigAdapter as c,
  CardListViewModel as d,
  CardViewModel as e,
  GraphMutator as f,
  getCurrentLanguage$2 as g,
  ResourceModelWrapper as h,
  RootCardViewModel as i,
  autoDetectBackend as j,
  batchMergeResources$1 as k,
  batchTilesToTrees$1 as l,
  batchTreesToTiles$1 as m,
  nodeConfigManager as n,
  buildGraphFromModelCsvs as o,
  buildResourcesFromBusinessCsv as p,
  cachedConceptValue as q,
  registerExtensionHandler$1 as r,
  cardsToTree$1 as s,
  clearLoadedValueCaches as t,
  client as u,
  _collectionsToSkosXml as v,
  wasmReady as w,
  compareNodes as x,
  composeResourceLayers as y,
  createResourceRegistry as z
};
