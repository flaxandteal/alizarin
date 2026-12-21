import { renderLinkedTextSearch } from "../../wasm/pkg/alizarin_linked_text_wasm";
/** The handler callbacks, over an initialised linked-text WASM module. */
export declare function linkedTextHandler(): {
    coerce: (value: unknown, config: unknown) => any;
    renderDisplay: (tileData: unknown, language: string) => string | null;
    indexSpec: (value: unknown, config: unknown) => any;
    declarations: any;
};
/** The render Derive function, over an initialised linked-text WASM module. */
export declare const linkedTextProvider: {
    derive: (resourceId: string, tiles: unknown, config: unknown, lookup: (kind: number, key: string) => unknown) => any;
};
export { renderLinkedTextSearch };
