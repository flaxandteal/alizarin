// @alizarin/linked-text/inline: the package with its WASM inlined (base64, by
// the build) instead of fetched beside the bundle, for a single-file or CDN
// use. Larger, and the WASM can't be cached apart from the JS.
import wasmBytes from "../../wasm/pkg/alizarin_linked_text_wasm_bg.wasm";
import { setWasmURL } from "./main";

setWasmURL(wasmBytes);

export * from "./main";
