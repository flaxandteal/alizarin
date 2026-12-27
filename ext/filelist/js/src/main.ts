import { utils, viewModels, registerExtensionHandler, wasmReady } from "alizarin";
import type { interfaces, staticTypes } from "alizarin";
import {
  initSync,
  coerceFileList,
  coerceFileListJson,
  renderFileListDisplay,
  renderFileListDisplayJson,
  fileListRenderLeavesJson,
  fileListDeclarations,
} from "../../wasm/pkg/alizarin_filelist_wasm";
import wasmBytes from "../../wasm/pkg/alizarin_filelist_wasm_bg.wasm";
type IPseudo = interfaces.IPseudo;
type IViewModel = interfaces.IViewModel;
// The ORM's tile: a Tile over core's handle.
type StaticTile = staticTypes.Tile;
// The ORM's node: core's JSON, read camelCase.
type StaticNode = staticTypes.Node;

// WASM initialization is deferred - registrations that need it use wasmReady.then()

// =============================================================================
// Localized String Types
// =============================================================================

interface LocalizedStringValue {
  direction: string;
  value: string;
}

type LocalizedString = { [lang: string]: LocalizedStringValue };

// =============================================================================
// FileListItem Type
// =============================================================================

interface FileListItemData {
  accepted?: boolean;
  alt_text?: LocalizedString;
  attribution?: LocalizedString;
  content?: string;
  description?: LocalizedString;
  file_id?: string;
  index?: number;
  last_modified?: number;
  name: string;
  path?: string;
  selected?: boolean;
  size?: number;
  status?: string;
  title?: LocalizedString;
  type?: string;
  url?: string;
  renderer?: string;
}

class FileListItem {
  accepted: boolean;
  alt_text?: LocalizedString;
  attribution?: LocalizedString;
  content?: string;
  description?: LocalizedString;
  file_id?: string;
  index?: number;
  last_modified?: number;
  name: string;
  path?: string;
  selected: boolean;
  size?: number;
  status?: string;
  title?: LocalizedString;
  type?: string;
  url?: string;
  renderer?: string;

  constructor(data: FileListItemData) {
    this.accepted = data.accepted ?? false;
    this.alt_text = data.alt_text ?? undefined;
    this.attribution = data.attribution ?? undefined;
    this.content = data.content;
    this.description = data.description ?? undefined;
    this.file_id = data.file_id;
    this.index = data.index;
    this.last_modified = data.last_modified;
    this.name = data.name || "";
    this.path = data.path;
    this.selected = data.selected ?? false;
    this.size = data.size;
    this.status = data.status;
    this.title = data.title ?? undefined;
    this.type = data.type;
    this.url = data.url;
    this.renderer = data.renderer;
  }

  /**
   * Get the display string for this file.
   * Uses title if available (in specified language), otherwise falls back to filename.
   */
  toDisplayString(lang?: string): string {
    const targetLang = lang || utils.getCurrentLanguage() || "en";

    // Try title first
    if (this.title) {
      if (this.title[targetLang]?.value) {
        return this.title[targetLang].value;
      }
      // Try any language
      for (const localized of Object.values(this.title)) {
        if (localized.value) {
          return localized.value;
        }
      }
    }

    // Fall back to filename
    if (this.name) {
      return this.name;
    }

    // Last resort
    return this.file_id || "(unnamed file)";
  }

  /**
   * Get the alt text in a specific language.
   */
  getAltText(lang?: string): string | null {
    const targetLang = lang || utils.getCurrentLanguage() || "en";

    if (this.alt_text) {
      if (this.alt_text[targetLang]?.value) {
        return this.alt_text[targetLang].value;
      }
    }
    return null;
  }

  /**
   * Check if this is an image file based on MIME type.
   */
  isImage(): boolean {
    return this.type?.startsWith("image/") ?? false;
  }

  /**
   * Convert to plain object for JSON serialization.
   */
  toJson(): FileListItemData {
    const result: FileListItemData = {
      name: this.name,
      accepted: this.accepted,
      selected: this.selected,
    };

    if (this.alt_text) result.alt_text = this.alt_text;
    if (this.attribution) result.attribution = this.attribution;
    if (this.content) result.content = this.content;
    if (this.description) result.description = this.description;
    if (this.file_id) result.file_id = this.file_id;
    if (this.index !== undefined) result.index = this.index;
    if (this.last_modified) result.last_modified = this.last_modified;
    if (this.path) result.path = this.path;
    if (this.size !== undefined) result.size = this.size;
    if (this.status) result.status = this.status;
    if (this.title) result.title = this.title;
    if (this.type) result.type = this.type;
    if (this.url) result.url = this.url;
    if (this.renderer) result.renderer = this.renderer;

    return result;
  }
}

// =============================================================================
// Display Serializers
// =============================================================================

// Register the file-list extension handler (after WASM is ready)
const wasmRegistered = wasmReady.then(() => {
  // Initialize the filelist WASM module (bytes are inlined by vite at build time)
  initSync(wasmBytes);

  // Coercion and display are alizarin-filelist-core's (WASM), the same Rust
  // as the napi/python handlers.
  registerExtensionHandler('file-list', {
    coerce: (value: unknown) => coerceFileList(value),
    renderDisplay: (tileData: unknown, language: string) =>
      tileData ? renderFileListDisplay(tileData, language) : null,
    // The same over JSON text, which the host uses when it has it: no JS
    // object built between core and the WASM (the above stay, for an older
    // host).
    coerceJson: (value: string) => coerceFileListJson(value),
    renderDisplayJson: (tileData: string | null, language: string) =>
      renderFileListDisplayJson(tileData, language) ?? null,
    // Each file as a `file` leaf (its URL, alt text, whether an image) for
    // core's renderers, as the native handlers' render_leaves gives it: a
    // node's values in one call, as JSON text.
    renderLeavesJson: (valuesJson: string, language: string) =>
      fileListRenderLeavesJson(valuesJson, language),
    // A file-list value is a list. The native handlers' own declarations
    // (alizarin_filelist_core::DECLARATIONS).
    declarations: fileListDeclarations(),
  });
});

// Also register for the NAPI backend, when it is in use and the native ext
// (@alizarin/filelist-napi) is installed. Both are OPTIONAL peers: a
// WASM/browser consumer has neither, so the import fails and this is skipped.
// Importing the ext registers its handler with @alizarin/napi (its
// register.js), as @alizarin/clm and @alizarin/geo do theirs.
const napiRegistered = (async () => {
  try {
    const extPkg = "@alizarin/filelist-napi";
    await import(extPkg);
  } catch {
    // Not using the napi backend, or the native ext isn't installed — nothing to do.
  }
})();

/**
 * Resolves once the file-list handler is registered (on WASM, and on NAPI
 * where the native ext is installed): await it before loading a graph that
 * uses it.
 */
export const ready: Promise<void> = Promise.all([wasmRegistered, napiRegistered]).then(() => undefined);

// =============================================================================
// View Models
// =============================================================================

class FileItemViewModel extends String implements IViewModel {
  _: IViewModel | Promise<IViewModel> | undefined = undefined;
  __parentPseudo: IPseudo | undefined;

  describeField = () => (this.__parentPseudo ? this.__parentPseudo.describeField() : null)
  describeFieldGroup = () => (this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null)

  _file: FileListItem;

  constructor(file: FileListItem) {
    super(file.toDisplayString());
    this._file = file;
  }

  async forJson(): Promise<FileListItemData> {
    return this._file.toJson();
  }

  getValue(): FileListItem {
    return this._file;
  }

  get name(): string {
    return this._file.name;
  }

  get url(): string | undefined {
    return this._file.url;
  }

  get file_id(): string | undefined {
    return this._file.file_id;
  }

  get fileType(): string | undefined {
    return this._file.type;
  }

  get size(): number | undefined {
    return this._file.size;
  }

  isImage(): boolean {
    return this._file.isImage();
  }

  getAltText(lang?: string): string | null {
    return this._file.getAltText(lang);
  }

  async __asTileData(): Promise<FileListItemData | null> {
    return this._file ? this._file.toJson() : null;
  }
}

class FileListViewModel extends Array<FileItemViewModel | Promise<FileItemViewModel | null> | null> implements IViewModel {
  _: IViewModel | Promise<IViewModel> | undefined = undefined;
  __parentPseudo: IPseudo | undefined;

  describeField = () => (this.__parentPseudo ? this.__parentPseudo.describeField() : null)
  describeFieldGroup = () => (this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null)
  _value: Promise<(FileItemViewModel | null)[]> | null = null;

  // Its items' strings, joined with ", " (as every list view model, on every binding).
  toString(): string {
    return this.map(v => (v instanceof Promise ? '' : v?.toString() ?? '')).filter(s => s).join(', ');
  }

  async forJson(): Promise<(FileListItemData | null)[] | null> {
    const value = await this._value;
    if (!value) return null;
    return Promise.all(value.map(async (v) => (v ? v.forJson() : null)));
  }

  /**
   * Get only image files from the list.
   */
  async getImages(): Promise<FileItemViewModel[]> {
    const items = Array.from(this);
    const resolved = await Promise.all(items);
    return resolved.filter((item): item is FileItemViewModel =>
      item !== null && item.isImage()
    );
  }

  /**
   * Find a file by name.
   */
  async getByName(name: string): Promise<FileItemViewModel | null> {
    const items = Array.from(this);
    const resolved = await Promise.all(items);
    return resolved.find((item): item is FileItemViewModel =>
      item !== null && item.name === name
    ) ?? null;
  }

  /**
   * Find a file by ID.
   */
  async getById(fileId: string): Promise<FileItemViewModel | null> {
    const items = Array.from(this);
    const resolved = await Promise.all(items);
    return resolved.find((item): item is FileItemViewModel =>
      item !== null && item.file_id === fileId
    ) ?? null;
  }

  static async __create(
    tile: StaticTile,
    node: StaticNode,
    value: unknown,
    _cacheEntry: object | null = null
  ): Promise<FileListViewModel> {
    const nodeid = node.nodeId;
    let val: (FileItemViewModel | Promise<FileItemViewModel | null> | null)[] = [];

    // Built from core's value for this node; the tile's data is a copy, so
    // it is neither read nor written here (as alizarin's own view models).
    if (value !== null && value !== undefined) {
      // Handle awaitable value
      if (value instanceof Promise) {
        const resolved = await value;
        return FileListViewModel.__create(tile, node, resolved, _cacheEntry);
      }

      // Ensure we have an array
      let items: unknown[];
      if (Array.isArray(value)) {
        items = value;
      } else if (typeof value === 'object') {
        // Single file object - wrap in array
        items = [value];
      } else {
        throw new Error(
          `Cannot set file-list value on node ${nodeid} except via array or object: ${JSON.stringify(value)}`
        );
      }

      // Create FileItemViewModel for each item
      val = items.map((item, idx) => {
        if (item instanceof FileItemViewModel) {
          return item;
        }
        if (typeof item === 'object' && item !== null) {
          const fileData = item as FileListItemData;
          if (fileData.index === undefined) {
            fileData.index = idx;
          }
          const file = new FileListItem(fileData);
          return new FileItemViewModel(file);
        }
        return null;
      });
    } else {
      val = [];
    }

    const viewModel = new FileListViewModel(...val);
    viewModel._value = Promise.all(val) as Promise<(FileItemViewModel | null)[]>;
    return viewModel;
  }

  async __asTileData(): Promise<(FileListItemData | null)[] | null> {
    return this.forJson();
  }
}

// =============================================================================
// Factory / DataType Registration
// =============================================================================

class FileListDataType {
  static async __create(
    tile: StaticTile,
    node: StaticNode,
    value: unknown,
    _cacheEntry: object
  ): Promise<FileListViewModel> {
    return FileListViewModel.__create(tile, node, value, _cacheEntry);
  }
}

// Register with alizarin's custom datatypes
viewModels.CUSTOM_DATATYPES.set("file-list", FileListDataType);

// Also register the file-list handler for the NAPI backend, when it is in use and
// the native ext (@alizarin/filelist-napi) is installed. Both are OPTIONAL peers:
// a WASM/browser consumer has neither, so the imports fail and this is skipped —
// no native binary is pulled. A napi consumer adds @alizarin/filelist-napi to its
// deps and this wires it up, so `import '@alizarin/filelist'` covers both backends.
(async () => {
  try {
    // Variable specifiers so the bundler/tsc don't resolve these optional peers
    // at build time — loaded (and typed `any`) only at runtime.
    const napiPkg = "@alizarin/napi";
    const extPkg = "@alizarin/filelist-napi";
    const napi = await import(napiPkg) as { registerExtensionHandler(ptr: bigint): unknown };
    const ext = await import(extPkg) as { fileListHandlerPtr(): bigint };
    napi.registerExtensionHandler(ext.fileListHandlerPtr());
  } catch {
    // Not using the napi backend, or the native ext isn't installed — nothing to do.
  }
})();

// =============================================================================
// Exports
// =============================================================================

export {
  FileListItem,
  FileItemViewModel,
  FileListViewModel,
  FileListDataType,
};

export type {
  LocalizedStringValue,
  LocalizedString,
  FileListItemData,
};
