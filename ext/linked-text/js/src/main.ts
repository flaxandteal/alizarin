// Alizarin linked-text extension: registers a handler for the `linked-text`
// datatype (translatable text with links to resources, `[[model/key|label]]`,
// and embedded node values, `{{#path}}` or `{{#.path}}`) and the `linked-text`
// Derive function, which renders such a node for a reader into a string node
// in `on_render` mode.
//
// WASM backend: both run in the linked-text WASM module.
// NAPI backend: wired via the optional @alizarin/linked-text-napi native peer,
// if present.
import { registerExtensionHandler, registerDeriveProvider, wasmReady, getBackend } from "alizarin";
import {
  initSync,
  coerceLinkedText,
  coerceLinkedTextJson,
  renderLinkedTextDisplay,
  renderLinkedTextDisplayJson,
  renderLinkedTextSearch,
  linkedTextIndexSpec,
  linkedTextDerive,
  linkedTextMergeDeclarations,
  linkedTextDeclarations,
} from "../../wasm/pkg/alizarin_linked_text_wasm";
import wasmBytes from "../../wasm/pkg/alizarin_linked_text_wasm_bg.wasm";

/** The handler callbacks, over an initialised linked-text WASM module. */
export function linkedTextHandler() {
  return {
    coerce: (value: unknown, config: unknown) => coerceLinkedText(value, config),
    renderDisplay: (tileData: unknown, language: string) =>
      tileData ? renderLinkedTextDisplay(tileData, language) : null,
    // The same over JSON text, which the host uses when it has it: no JS
    // object built between core and the WASM (the above stay, for an older
    // host).
    coerceJson: (value: string, config: string | null) => coerceLinkedTextJson(value, config),
    renderDisplayJson: (tileData: string | null, language: string) =>
      renderLinkedTextDisplayJson(tileData, language) ?? null,
    indexSpec: (value: unknown, config: unknown) => linkedTextIndexSpec(value, config),
    declarations: linkedTextDeclarations(),
  };
}

/** The render Derive function, over an initialised linked-text WASM module. */
export const linkedTextProvider = {
  derive: (resourceId: string, tiles: unknown, config: unknown, lookup: (kind: number, key: string) => unknown) =>
    linkedTextDerive(resourceId, tiles, config, lookup as any),
  // A layered graph's layers' declarations: their sources unioned.
  mergeDeclarations: (configs: unknown[]) => linkedTextMergeDeclarations(configs),
};

// On the NAPI backend the native ext registers both (below): a JS derive
// provider is refused there.
const wasmRegistered = wasmReady.then(() => {
  if (getBackend() === "napi") {
    return;
  }
  initSync(wasmBytes);
  registerExtensionHandler("linked-text", linkedTextHandler());
  registerDeriveProvider("linked-text", linkedTextProvider);
});

// Also register for the NAPI backend, when it is in use and the native ext
// (@alizarin/linked-text-napi) is installed. Both are OPTIONAL peers: a
// WASM/browser consumer has neither, so the import fails and this is skipped.
const napiRegistered = (async () => {
  try {
    const extPkg = "@alizarin/linked-text-napi";
    await import(extPkg);
  } catch {
    // Not using the napi backend, or the native ext isn't installed.
  }
})();

/**
 * Resolves once the handler and the render function are registered (on
 * WASM, and on NAPI where the native ext is installed): await it before
 * loading a graph that uses them.
 */
export const ready: Promise<void> = Promise.all([wasmRegistered, napiRegistered]).then(() => undefined);

export { renderLinkedTextSearch };
