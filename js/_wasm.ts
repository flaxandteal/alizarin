import init, { initSync, StaticNode as WasmStaticNode, StaticGraphMeta as WasmStaticGraphMeta, StaticTranslatableString, WasmRdmCache, getRscvTimings, parseSkosXml, parseSkosXmlToCollection, collectionToSkosXml, collectionsToSkosXml } from "../pkg/alizarin";
import * as wasmPkg from "../pkg/alizarin";
import { registerRustTimingGetter } from "./tracing";
import { setWasmModule, setWasmMemory, getBackend, getNapiModule, getWasmRdmCache, hasWasmRdmCache } from "./backend";
let wasmURL: string = (() => {
  try {
    return new URL("../pkg/alizarin_bg.wasm", import.meta.url).href;
  } catch {
    return "alizarin_bg.wasm";
  }
})();

export function setWasmURL(url: string) {
  if (wasmInitialized) {
    throw new Error("Cannot set WASM URL after initialization");
  }
  wasmURL = url;
}

let wasmInitialized = false;

/**
 * The WASM RDM cache: the same one `getRdmCache()` returns on the WASM
 * backend, so collections StaticCollection or RDM load are in it.
 * Creates the cache on first access (after WASM initialization).
 * @throws Error if WASM is not yet initialized
 */
export function getGlobalWasmRdmCache(): WasmRdmCache {
  if (!wasmInitialized) {
    throw new Error("WASM not initialized. Call initWasm() first.");
  }
  return getWasmRdmCache();
}

/**
 * Check if the global WASM RDM cache is available.
 */
export function hasGlobalWasmRdmCache(): boolean {
  return wasmInitialized && hasWasmRdmCache();
}

/**
 * Ensure the WASM RDM cache is initialized and ready.
 * This can be awaited early in the application lifecycle to ensure
 * the cache is available before any hierarchy methods are called.
 * @returns The initialized WasmRdmCache
 */
export async function ensureWasmRdmCache(): Promise<WasmRdmCache> {
  if (!wasmInitialized) {
    await initWasm();
  }
  return getGlobalWasmRdmCache();
}

/**
 * Patch a WASM class prototype to delegate unknown String methods to toString().
 * This allows `sts.trim()`, `sts.toUpperCase()`, etc. to work transparently.
 */
function patchStringLikePrototype(proto: object): void {
  const stringProto = String.prototype as Record<string, unknown>;
  const protoRecord = proto as Record<string, unknown>;

  for (const method of Object.getOwnPropertyNames(stringProto)) {
    if (typeof stringProto[method] === 'function' && !(method in protoRecord) && method !== 'constructor') {
      protoRecord[method] = function(this: { toString(): string }, ...args: unknown[]) {
        const str = this.toString();
        return (str as Record<string, unknown>)[method] instanceof Function
          ? ((str as Record<string, (...a: unknown[]) => unknown>)[method])(...args)
          : (str as Record<string, unknown>)[method];
      };
    }
  }

  // Add .length property
  Object.defineProperty(proto, 'length', {
    get(this: { toString(): string }) { return this.toString().length; },
    configurable: true,
  });

  // Add valueOf for coercion (template literals, concatenation)
  if (!('valueOf' in protoRecord)) {
    protoRecord['valueOf'] = function(this: { toString(): string }) {
      return this.toString();
    };
  }
}

/**
 * Apply prototype patches to WASM string-like classes.
 * Called once after WASM initialization.
 */
function applyPrototypePatches(): void {
  // Patch StaticTranslatableString to behave like a String
  patchStringLikePrototype(StaticTranslatableString.prototype);
}

// The initialisation under way, so concurrent calls (the package's own
// auto-init and a consumer's explicit initWasm()) share one fetch and compile
// rather than instantiating the module twice. Cleared when an attempt leaves
// WASM uninitialised (failure, or the NAPI backend), so a later call retries.
let initInFlight: Promise<void> | null = null;

export function initWasm(): Promise<void> {
  if (wasmInitialized) {
    return Promise.resolve();
  }
  if (!initInFlight) {
    initInFlight = initWasmOnce().finally(() => {
      if (!wasmInitialized) {
        initInFlight = null;
      }
    });
  }
  return initInFlight;
}

async function initWasmOnce(): Promise<void> {
  if (!wasmInitialized) {
    // Skip WASM entirely if NAPI backend is active — no need to load ~16MB binary
    if (getBackend() === 'napi' ||
        (typeof process !== 'undefined' && process.env?.ALIZARIN_BACKEND?.toLowerCase() === 'napi')) {
      console.debug('[alizarin] Skipping WASM init (NAPI backend active)');
      return;
    }

    // Check if WASM is already available (initialized by another module instance)
    try {
      // Try to use a WASM export to see if it's already initialized
      new StaticTranslatableString('test');
      console.debug('[alizarin] WASM already available from another module instance');
      wasmInitialized = true;
      setWasmModule(wasmPkg);
      return;
    } catch {
      // WASM not initialized yet, continue with normal initialization
    }

    // In Node.js environment (tests), use synchronous init with file system.
    // Electron's renderer process also exposes process.versions.node, so we
    // additionally require the absence of `window` here - otherwise this
    // branch runs inside Electron-based browsers (e.g. Cypress's Electron
    // runner) and hits the synchronous WebAssembly.Module() compile below,
    // which Chromium refuses to run on the main thread for buffers over 4KB.
    if (typeof process !== 'undefined' && process.versions?.node && typeof window === 'undefined') {
      try {
        console.debug('[alizarin] Initializing WASM in Node.js environment');

        // If WASM is available as inline data URI (from alizarin/inline build), decode directly
        if (wasmURL.startsWith('data:')) {
          const base64Data = wasmURL.slice(wasmURL.indexOf(',') + 1);
          const wasmBuffer = Buffer.from(base64Data, 'base64');
          setWasmMemory(initSync({ module: wasmBuffer }).memory);
          wasmInitialized = true;
          setWasmModule(wasmPkg);
          console.debug('[alizarin] WASM initialized from inline data URI in Node.js');

          applyPrototypePatches();
          registerRustTimingGetter(getRscvTimings);
          return;
        }

        // Import Node modules only when in Node.js environment
        const fs = await import('fs');
        const path = await import('path');
        const { fileURLToPath } = await import('url');

        // Try multiple possible locations for the WASM file
        // This handles different import contexts (direct vs through extensions)
        const moduleDir = path.dirname(fileURLToPath(import.meta.url));
        const possiblePaths = [
          // pkg/ FIRST: in a source checkout the glue is imported from ../pkg, so the
          // .wasm must come from the SAME pkg/ (a stale dist/ build would mismatch the
          // glue's import hashes → LinkError).
          path.join(moduleDir, '../pkg', 'alizarin_bg.wasm'),      // Normal: js/_wasm.ts -> pkg/
          path.join(process.cwd(), 'pkg', 'alizarin_bg.wasm'),     // Working directory
          path.join(moduleDir, 'alizarin/pkg', 'alizarin_bg.wasm'),// From parent dir (extension context)
          path.join(moduleDir, '../../pkg', 'alizarin_bg.wasm'),   // From dist/bundled location
          path.join(moduleDir, '../../../pkg', 'alizarin_bg.wasm'),// From deeply nested imports
          // Published package ships dist/ with no pkg/, so these catch the wasm beside
          // the bundled module. LAST, so a checkout prefers its live pkg/ (P3).
          path.join(moduleDir, 'alizarin_bg.wasm'),                // Published: dist/alizarin.js + dist/alizarin_bg.wasm
          path.join(moduleDir, '../dist', 'alizarin_bg.wasm'),     // Published, from a nested dist import
        ];

        let wasmPath: string | undefined;
        for (const candidate of possiblePaths) {
          if (fs.existsSync(candidate)) {
            wasmPath = candidate;
            break;
          }
        }

        if (!wasmPath) {
          const error = new Error(
            `Could not find alizarin_bg.wasm in any of these locations:\n${possiblePaths.map(p => `  - ${p}`).join('\n')}`
          );
          console.error('[alizarin]', error.message);
          throw error;
        }

        const wasmBuffer = fs.readFileSync(wasmPath);
        try {
          setWasmMemory(initSync({ module: wasmBuffer }).memory);
          wasmInitialized = true;
          setWasmModule(wasmPkg);
          console.debug('[alizarin] WASM initialized successfully in Node.js');
        } catch (initError) {
          const initMsg = initError instanceof Error ? initError.message : String(initError);
          if (initMsg.includes('memory already initialized') || initMsg.includes('unreachable')) {
            console.debug('[alizarin] WASM already initialized (detected during initSync), continuing');
            wasmInitialized = true;
            setWasmModule(wasmPkg);
            return;
          }
          throw initError;
        }
      } catch (error) {
        // Check if this is a "WASM already initialized" error
        const errorMsg = error instanceof Error ? error.message : String(error);
        if (errorMsg.includes('memory already initialized') || errorMsg.includes('unreachable')) {
          // WASM is already initialized from another import context - this is fine
          console.debug('[alizarin] WASM already initialized (from another import), continuing');
          wasmInitialized = true;
          setWasmModule(wasmPkg);
          return;
        }
        console.error('Failed to initialize WASM in Node.js:', error);
        throw error;
      }
    } else {
      // In browser environment, use async init with fetch
      // Short-circuit if the URL is clearly not a real WASM source (e.g. the
      // 'data:,' poison used by consumers to suppress auto-init).
      if (wasmURL === 'data:,' || wasmURL === '') {
        throw new Error('[alizarin] WASM URL not configured');
      }
      console.debug('[alizarin] Initializing WASM in browser environment', { wasmURL });
      try {
        setWasmMemory((await init({ module_or_path: wasmURL })).memory);
        console.debug('[alizarin] WASM initialized successfully in browser');
      } catch (error) {
        console.debug('[alizarin] Failed to initialize WASM in browser:', error);
        throw error;
      }
    }

    // Apply prototype patches after WASM is initialized
    applyPrototypePatches();

    // Register Rust timing getter for unified tracing
    registerRustTimingGetter(getRscvTimings);

    wasmInitialized = true;
    setWasmModule(wasmPkg);
  }
}

// Re-export WASM types for use in the rest of the codebase
export { WasmStaticNode, WasmStaticGraphMeta, WasmRdmCache };

// Backend-aware SKOS parsing and serialization re-exports

function _parseSkosXml(xmlContent: string, baseUri?: string): any {
  if (getBackend() === 'napi') {
    const napi = getNapiModule();
    if (napi?.parseSkosXml) return napi.parseSkosXml(xmlContent, baseUri || "http://localhost/");
    throw new Error("parseSkosXml not available in NAPI binary");
  }
  return parseSkosXml(xmlContent, baseUri || "http://localhost/");
}

function _parseSkosXmlToCollection(xmlContent: string, baseUri?: string): any {
  if (getBackend() === 'napi') {
    const napi = getNapiModule();
    if (napi?.parseSkosXmlToCollection) return napi.parseSkosXmlToCollection(xmlContent, baseUri || "http://localhost/");
    throw new Error("parseSkosXmlToCollection not available in NAPI binary");
  }
  return parseSkosXmlToCollection(xmlContent, baseUri || "http://localhost/");
}

function _collectionToSkosXml(collection: any, baseUri?: string): string {
  const uri = baseUri || "http://localhost/";
  if (getBackend() === 'napi') {
    const napi = getNapiModule();
    if (napi?.collectionToSkosXml) return napi.collectionToSkosXml(collection, uri);
    throw new Error("collectionToSkosXml not available in NAPI binary");
  }
  return collectionToSkosXml(collection, uri);
}

function _collectionsToSkosXml(collections: any[], baseUri?: string): string {
  const uri = baseUri || "http://localhost/";
  if (getBackend() === 'napi') {
    const napi = getNapiModule();
    if (napi?.collectionsToSkosXml) return napi.collectionsToSkosXml(collections, uri);
    throw new Error("collectionsToSkosXml not available in NAPI binary");
  }
  return collectionsToSkosXml(collections, uri);
}

export {
  _parseSkosXml as parseSkosXml,
  _parseSkosXmlToCollection as parseSkosXmlToCollection,
  _collectionToSkosXml as collectionToSkosXml,
  _collectionsToSkosXml as collectionsToSkosXml,
};

// Re-export extension registry function (delegates to backend).
export { registerExtensionHandler, registerDeriveProvider, hasDeriveProvider, registerExtensionMutation, hasExtensionMutation } from "./backend";
