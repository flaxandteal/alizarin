/**
 * Loading an extension's WASM (`@alizarin/clm`, `@alizarin/filelist`, ...)
 * as core's is: a separate `.wasm` beside the extension's bundle, fetched in
 * a browser and read from disk in Node, or the bytes themselves (the
 * extension's `/inline` build). One implementation for every extension.
 */

import { getBackend } from './backend';

/** Where an extension's WASM comes from: its URL, or its bytes. */
export type ExtensionWasmSource = string | URL | BufferSource;

/** A wasm-bindgen glue's `init` (its default export). */
type GlueInit = (options?: { module_or_path: unknown }) => Promise<unknown>;

const isNode = () =>
  typeof process !== 'undefined' && !!process.versions?.node && typeof window === 'undefined';

const isBytes = (source: ExtensionWasmSource): source is BufferSource =>
  typeof source !== 'string' && !(source instanceof URL);

/**
 * Initialise an extension's WASM through its glue's `init`. `source` is what
 * the extension's `setWasmURL` (or its inline build) gave; without one a
 * browser takes the glue's own default (`new URL("<name>_bg.wasm",
 * import.meta.url)`, which a consumer's bundler picks up as an asset), and
 * Node reads the first of `files` (relative to `base`, the extension
 * module's `import.meta.url`) that exists: the bundle's sibling, then the
 * source tree's.
 */
export async function loadExtensionWasm(
  init: GlueInit,
  source: ExtensionWasmSource | undefined,
  base: string,
  files: string[],
): Promise<void> {
  if (source !== undefined && isBytes(source)) {
    await init({ module_or_path: source });
    return;
  }
  if (isNode()) {
    const candidates = source !== undefined ? [new URL(String(source), base)] : files.map((f) => new URL(f, base));
    if (candidates.every((url) => url.protocol === 'file:')) {
      const fs = await import('fs');
      const { fileURLToPath } = await import('url');
      for (const url of candidates) {
        const path = fileURLToPath(url);
        if (fs.existsSync(path)) {
          await init({ module_or_path: fs.readFileSync(path) });
          return;
        }
      }
      throw new Error(
        `Extension WASM not found in any of:\n${candidates.map((u) => `  - ${fileURLToPath(u)}`).join('\n')}`,
      );
    }
  }
  await init(source === undefined ? undefined : { module_or_path: source });
}

/** An extension's WASM: where it comes from, and its one load. */
export interface ExtensionWasmLoader {
  /** Where the WASM comes from, before it loads (as core's `setWasmURL`). */
  setWasmURL(source: ExtensionWasmSource): void;
  /** Load it, once (later calls give the same promise). */
  load(): Promise<void>;
  /** Whether it has loaded. */
  readonly loaded: boolean;
}

/**
 * The loader an extension exports `setWasmURL` from and loads its WASM with
 * (see {@link loadExtensionWasm} for `base` and `files`); `name` is for its
 * errors.
 *
 * The WASM starts loading on a timer, so it downloads beside core's rather
 * than after it: the extension still registers only once core's is ready.
 * A timer, not a microtask, so `setWasmURL` can still be called straight
 * after the import, including after `await import(...)`. Not on the NAPI
 * backend, which doesn't use it (an extension that does loads it itself).
 */
export function extensionWasmLoader(
  name: string,
  init: GlueInit,
  base: string,
  files: string[],
): ExtensionWasmLoader {
  let source: ExtensionWasmSource | undefined;
  let loading: Promise<void> | null = null;
  let loaded = false;
  const loader: ExtensionWasmLoader = {
    setWasmURL(next: ExtensionWasmSource): void {
      if (loading) {
        throw new Error(`Cannot set ${name}'s WASM URL after it has started loading`);
      }
      source = next;
    },
    load(): Promise<void> {
      loading ??= loadExtensionWasm(init, source, base, files).then(() => {
        loaded = true;
      });
      return loading;
    },
    get loaded() {
      return loaded;
    },
  };
  setTimeout(() => {
    const napi =
      getBackend() === 'napi' ||
      (typeof process !== 'undefined' && process.env?.ALIZARIN_BACKEND?.toLowerCase() === 'napi');
    if (!loading && !napi) {
      // A failure surfaces where the extension awaits load(); this only
      // keeps the early start from being an unhandled rejection.
      loader.load().catch(() => {});
    }
  }, 0);
  return loader;
}
