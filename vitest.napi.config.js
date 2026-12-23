import { resolve } from "path";
import { configDefaults, defineConfig } from "vitest/config";
import { wasmInlinePlugin } from "./vitest.config.js";

// Every TS test runs on NAPI too, unless listed here. Shrink the "to port" and
// "NAPI gap" lists as they're fixed; only "WASM-only by design" should remain.
const NAPI_EXCLUDED = [
  // WASM-only by design: they test the WASM bindings themselves.
  "tests/graph-wasm.test.ts",
  "tests/wasmErrors.test.ts",
  "tests/wasmResourceModelWrapper.test.ts",
  // A JS-registered derive provider: NAPI's come from an extension's native
  // module, tested with the geo extension.
  "tests/deriveProvider.test.ts",
  // A JS-registered handler's cache hooks: NAPI's come from an extension's
  // native module (core's cache_entry_abi_test covers that ABI).
  "tests/jsCacheEntries.test.ts",
  // A JS-registered handler's shared, frozen node config: NAPI's handlers get
  // core's config by pointer.
  "tests/jsHandlerConfig.test.ts",
];

export default defineConfig({
  // Extensions' own WASM still loads under NAPI (their JS helpers use it).
  plugins: [wasmInlinePlugin()],
  define: {
    __ALIZARIN_VERSION__: JSON.stringify("test"),
  },
  resolve: {
    alias: [
      { find: "@", replacement: resolve(__dirname, "./js") },
      { find: "alizarin", replacement: resolve(__dirname, "./js/main.ts") },
    ],
  },
  test: {
    globals: true,
    setupFiles: ["./tests/setupVitestNapi.js"],
    testTimeout: 30000,
    include: ["tests/**/*.test.ts"],
    exclude: [...configDefaults.exclude, ...NAPI_EXCLUDED],
    // A process per file: the native module's state (current language,
    // registries) is per process, so worker threads would share it and race.
    pool: "forks",
    // Per-pool options went in vitest 4: the workers' flags are top-level.
    execArgv: ["--experimental-wasm-modules"],
    environment: "node",
  },
  server: {
    fs: {
      allow: [".."],
    },
  },
  assetsInclude: ["**/*.wasm"],
});
