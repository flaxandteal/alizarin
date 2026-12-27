// Alizarin datetime extension: registers handlers for the `duration` and
// `relative-time` datatypes, a length of time and a position counted from a
// named epoch, both held as whole ticks on the node's scale (its config's
// `unit` and `precision`), read and shown as ISO 8601 durations.
//
// WASM backend: both run in the datetime WASM module.
// NAPI backend: wired via the optional @alizarin/datetime-napi native peer,
// if present.
import { registerExtensionHandler, wasmReady, getBackend } from "alizarin";
import {
  initSync,
  coerceDatetime,
  coerceDatetimeJson,
  renderDatetimeDisplay,
  renderDatetimeDisplayJson,
  datetimeIndexSpec,
  checkDatetimeConfig,
  datetimeDeclarations,
} from "../../wasm/pkg/alizarin_datetime_wasm";
import wasmBytes from "../../wasm/pkg/alizarin_datetime_wasm_bg.wasm";

/** The datatypes this extension handles. */
export const DATATYPES = ["duration", "relative-time"] as const;

/** One datatype's handler callbacks, over an initialised datetime WASM module. */
export function datetimeHandler(datatype: (typeof DATATYPES)[number]) {
  return {
    coerce: (value: unknown, config: unknown) => coerceDatetime(datatype, value, config),
    // A value's display depends on its node's scale, so both take the config.
    renderDisplay: (tileData: unknown, _language: string, config: unknown) =>
      renderDatetimeDisplay(datatype, tileData, config),
    // The same over JSON text, which the host uses when it has it: no JS
    // object built between core and the WASM.
    coerceJson: (value: string, config: string | null) =>
      coerceDatetimeJson(datatype, value, config),
    renderDisplayJson: (tileData: string | null, _language: string, config: string | null) =>
      renderDatetimeDisplayJson(datatype, tileData, config) ?? null,
    indexSpec: (value: unknown, config: unknown) => datetimeIndexSpec(datatype, value, config),
    // A string refuses the config; the scale and epochDefault are fixed once set.
    checkNodeConfig: (old: unknown, config: unknown) =>
      checkDatetimeConfig(datatype, old, config),
    declarations: datetimeDeclarations(),
  };
}

// On the NAPI backend the native ext registers both (below).
const wasmRegistered = wasmReady.then(() => {
  if (getBackend() === "napi") {
    return;
  }
  initSync(wasmBytes);
  for (const datatype of DATATYPES) {
    registerExtensionHandler(datatype, datetimeHandler(datatype));
  }
});

// Also register for the NAPI backend, when it is in use and the native ext
// (@alizarin/datetime-napi) is installed. Both are OPTIONAL peers: a
// WASM/browser consumer has neither, so the import fails and this is skipped.
const napiRegistered = (async () => {
  try {
    const extPkg = "@alizarin/datetime-napi";
    await import(extPkg);
  } catch {
    // Not using the napi backend, or the native ext isn't installed.
  }
})();

/**
 * Resolves once both handlers are registered (on WASM, and on NAPI where
 * the native ext is installed): await it before loading a graph that uses
 * them.
 */
export const ready: Promise<void> = Promise.all([wasmRegistered, napiRegistered]).then(() => undefined);
