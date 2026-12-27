// The Vite library build every JS extension package (ext/*/js) shares: the
// package, its WASM beside it as core's is (dist/<wasm>_bg.wasm, which the
// wasm-bindgen glue fetches by `new URL(..., import.meta.url)` and a
// consumer's bundler picks up as an asset), and `/inline`, its WASM inlined
// as base64 for a single-file use. Plain config (no `vite` import), so each
// package's own Vite version builds it.
import { copyFileSync, readFileSync } from 'fs';
import { resolve } from 'path';

interface ExtensionBuild {
  /** The package's directory (its vite.config.ts's __dirname). */
  dir: string;
  /** Its bundle's name: dist/<name>.js, dist/<name>.inline.js. */
  name: string;
  /** Its UMD-style global name (unused for ES, kept for Vite). */
  globalName: string;
  /** Its wasm-pack output's name, in ../wasm/pkg: <wasm>.js, <wasm>_bg.wasm. */
  wasm: string;
  /** Its optional NAPI peer, never bundled. */
  napiPeer: string;
}

/**
 * The inline entry's `import bytes from "..._bg.wasm"`: the bytes, as base64
 * in the bundle.
 */
function wasmInlinePlugin() {
  return {
    name: 'wasm-inline',
    enforce: 'pre' as const,
    load(id: string) {
      if (id.endsWith('.wasm')) {
        const base64 = readFileSync(id).toString('base64');
        return `const base64 = "${base64}";\nconst bytes = Uint8Array.from(atob(base64), c => c.charCodeAt(0));\nexport default bytes;`;
      }
    },
  };
}

/**
 * Library mode inlines the glue's `new URL("<wasm>_bg.wasm", import.meta.url)`
 * as a data URI (as core's build finds), with `"" + import.meta.url` for its
 * base: put back the file name and the bare `import.meta.url`, the form a
 * consumer's bundler recognises as an asset to emit, and copy the file
 * beside the bundle.
 */
function externalizeWasmPlugin(wasmFile: string, wasmPath: string) {
  return {
    name: 'externalize-extension-wasm',
    enforce: 'post' as const,
    generateBundle(_options: unknown, bundle: Record<string, { type: string; code?: string }>) {
      for (const chunk of Object.values(bundle)) {
        if (chunk.type === 'chunk' && chunk.code) {
          chunk.code = chunk.code.replace(
            /new URL\(\s*["'](?:data:application\/wasm;base64,[A-Za-z0-9+/=]+|[\w.-]+_bg\.wasm)["']\s*,\s*(?:["']{2}\s*\+\s*)?import\.meta\.url\s*\)/g,
            `new URL(${JSON.stringify(wasmFile)}, import.meta.url)`,
          );
        }
      }
    },
    writeBundle(options: { dir?: string }) {
      copyFileSync(wasmPath, resolve(options.dir ?? 'dist', wasmFile));
    },
  };
}

export function extensionConfig({ dir, name, globalName, wasm, napiPeer }: ExtensionBuild) {
  const wasmFile = `${wasm}_bg.wasm`;
  return {
    plugins: [wasmInlinePlugin(), externalizeWasmPlugin(wasmFile, resolve(dir, '../wasm/pkg', wasmFile))],
    resolve: {
      alias: {
        alizarin: resolve(dir, '../../../dist/alizarin.js'),
      },
    },
    build: {
      lib: {
        entry: {
          [name]: resolve(dir, 'src/main.ts'),
          [`${name}.inline`]: resolve(dir, 'src/inline.ts'),
        },
        name: globalName,
        fileName: (_format: string, entryName: string) => `${entryName}.js`,
        formats: ['es' as const],
      },
      rollupOptions: {
        // alizarin is the consumer's; the NAPI peers are imported at run time
        // only on that backend (and mapped away for browsers in package.json).
        external: ['alizarin', '@alizarin/napi', napiPeer],
        output: {
          // The code both entries share, unhashed so package.json can list it.
          chunkFileNames: `${name}-[name].js`,
        },
      },
      copyPublicDir: false,
    },
    server: {
      fs: {
        allow: [resolve(dir, '../../..')],
      },
    },
  };
}
