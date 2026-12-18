import {
  IStringKeyedObject,
  IInstanceWrapper,
  IModelWrapper,
  IViewModel,
  IPseudo,
  IRIVM,
  GetMeta,
} from "../interfaces";
import { StaticResource, StaticResourceReference } from "../static-types";
import type { StaticTile as StaticTileJson } from "../static/data";
import type { Tile } from "../static/handles";
import type { Node } from "../static/wrappers";
import { AttrPromise } from "../utils";
import { recordNativeTiming } from '../wasmTiming';
import { getGlobalWasmRdmCache } from '../_wasm';
import { getRdmCache, getBackend } from '../backend';
import { nodeConfigManager } from '../nodeConfig';
import { staticStore } from '../staticStore';
import { viewContext, DEFAULT_LANGUAGE } from "./types";
import { ResourceInstanceCacheEntry, ResourceDescriptors } from "./cacheEntries";

export class ResourceInstanceViewModel<RIVM extends IRIVM<RIVM>> implements IStringKeyedObject {
  [key: string | symbol]: any;
  _: IViewModel | Promise<IViewModel> | undefined = undefined;
  $: IInstanceWrapper<RIVM> | null;
  __: IModelWrapper<RIVM> | null;
  __parentPseudo: IPseudo | undefined = undefined;
  __cacheEntry: ResourceInstanceCacheEntry | null = null;
  id: string;
  then: undefined;
  [Symbol.toPrimitive]: undefined;

  gm: typeof viewContext.graphManager;

  toString(): string {
    if (!this.__) {
      return `[Resource:${this.id}]`;
    }
    return `[${this.__.wkrm.modelClassName}:${this.id ?? "-"}]`;
  }

  /**
   * Apply every value assigned since the last commit (`place.name = ...`,
   * `place.names.push({...})`), all or nothing, through core: values coerced,
   * stored Derive functions rerun for what changed. Returns the tiles to write
   * and the ids to delete; persisting them is the caller's. As Python's
   * `commit()`.
   */
  $commit(): { upserted: StaticTileJson[]; removed: string[] } {
    if (!this.$) {
      throw Error("Nothing to commit: this resource hasn't been retrieved");
    }
    return this.$.commitEdits();
  }

  /** Drop every value assigned since the last commit. As Python's `discard()`. */
  $discard(): void {
    this.$?.discardEdits();
  }

  // As every view model, and Python's ResourceInstanceViewModel.
  describeField = () => (this.__parentPseudo ? this.__parentPseudo.describeField() : null);
  describeFieldGroup = () => (this.__parentPseudo ? this.__parentPseudo.describeFieldGroup() : null);

  // Each is null when there is none (not retrieved, or not computed), on
  // either backend: WASM's descriptors give null, NAPI's omit the key.
  async getName(retrieveIfNeeded: boolean=false): Promise<string | null> {
    return (await this.getDescriptors(retrieveIfNeeded))?.name ?? null;
  }

  async getSlug(retrieveIfNeeded: boolean=false): Promise<string | null> {
    return (await this.getDescriptors(retrieveIfNeeded))?.slug ?? null;
  }

  async getDescription(retrieveIfNeeded: boolean=false): Promise<string | null> {
    return (await this.getDescriptors(retrieveIfNeeded))?.description ?? null;
  }

  async getMapPopup(retrieveIfNeeded: boolean=false): Promise<string | null> {
    return (await this.getDescriptors(retrieveIfNeeded))?.map_popup ?? null;
  }

  async getDescriptors(retrieveIfNeeded: boolean=false): Promise<ResourceDescriptors | undefined> {
    if (this.__cacheEntry?.descriptors) {
      return this.__cacheEntry.descriptors;
    }
    if (this.$) {
      return this.$.getDescriptors();
    }
    if (retrieveIfNeeded) {
      await this.retrieve();
      if (this.$) {
        return this.$.getDescriptors();
      }
    }
    return undefined;
  }

  async __has(key: string): Promise<boolean | undefined> {
    if (!this.$) {
      return undefined;
    }
    return (await this.$.getRootViewModel() || new Map()).__has(key);
  }

  async __asTileData(): Promise<IStringKeyedObject> {
    return {
      resourceId: this.id
    };
  }

  async __forJsonCache(getMeta: GetMeta): Promise<ResourceInstanceCacheEntry> {
    let wrapper: IModelWrapper<RIVM>;
    if (!this.__) {
      if (this.__cacheEntry) {
        return this.__cacheEntry;
      } else {
        [, wrapper] = await this.retrieve();
      }
    } else {
      wrapper = this.__;
    }
    this.__cacheEntry = new ResourceInstanceCacheEntry({
      meta: getMeta ? await getMeta(this) : undefined,
      id: this.id,
      type: wrapper.wkrm.modelClassName,
      graphId: wrapper.wkrm.graphId,
      title: null,
    });
    return this.__cacheEntry;
  }

  async forJson(cascade: boolean=false) {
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

      // Every tile, then one synchronous call: core populates as it
      // serialises, on either backend.
      t0 = performance.now();
      if (!this.$.wasmWrapper.tilesLoaded()) {
        await this.$.ensureTilesLoaded();
      }
      rootJson = this.$.wasmWrapper.toJson();
      recordNativeTiming("forJson: toJson", performance.now() - t0);
    }
    recordNativeTiming("forJson total (viewModels)", performance.now() - forJsonStart);

    if (!cascade && this.__cacheEntry) {
      return {
        type: this.__cacheEntry.type,
        graphId: this.__cacheEntry.graphId,
        id: this.__cacheEntry.id,
        title: this.__cacheEntry.title || undefined,
        descriptors: this.__cacheEntry.descriptors || undefined,
        meta: this.__cacheEntry.meta || undefined,
        root: rootJson
      };
    } else if (this.__) {
      return {
        type: this.__.wkrm.modelClassName,
        graphId: this.__.wkrm.graphId,
        id: this.id,
        title: undefined,
        descriptors: undefined,
        meta: undefined,
        root: rootJson
      };
    } else {
      return {
        type: "(unknown)",
        graphId: "",
        id: this.id,
        title: undefined,
        descriptors: undefined,
        meta: undefined,
        root: rootJson
      };
    }
  }

  /**
   * Get JSON representation with display-friendly values.
   *
   * Unlike forJson() which returns tile data format (language maps, StaticReference objects),
   * this returns human-readable strings using registered display serializers.
   *
   * Use this for ETL/export/indexing where you want display strings instead of structured data.
   *
   * @param cascade - If true, ensures the resource is fully populated before serializing
   * @param language - Language code for display strings (defaults to current language)
   * @returns JSON with display-friendly values
   */
  async forDisplayJson(cascade: boolean=false, language?: string) {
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
      const rdmCache = getBackend() === 'napi' ? getRdmCache() : getGlobalWasmRdmCache();
      const ncm = nodeConfigManager.wasmManager;

      // Every tile, then one synchronous call, as forJson.
      t0 = performance.now();
      if (!this.$.wasmWrapper.tilesLoaded()) {
        await this.$.ensureTilesLoaded();
      }
      rootJson = this.$.wasmWrapper.toDisplayJson(rdmCache, ncm, lang, staticStore.registry.handle);
      recordNativeTiming("forDisplayJson: toDisplayJson", performance.now() - t0);
    }
    recordNativeTiming("forDisplayJson total (viewModels)", performance.now() - forJsonStart);

    if (!cascade && this.__cacheEntry) {
      return {
        type: this.__cacheEntry.type,
        graphId: this.__cacheEntry.graphId,
        id: this.__cacheEntry.id,
        title: this.__cacheEntry.title || undefined,
        descriptors: this.__cacheEntry.descriptors || undefined,
        meta: this.__cacheEntry.meta || undefined,
        root: rootJson
      };
    } else if (this.__) {
      return {
        type: this.__.wkrm.modelClassName,
        graphId: this.__.wkrm.graphId,
        id: this.id,
        title: undefined,
        descriptors: undefined,
        meta: undefined,
        root: rootJson
      };
    } else {
      return {
        type: "(unknown)",
        graphId: "",
        id: this.id,
        title: undefined,
        descriptors: undefined,
        meta: undefined,
        root: rootJson
      };
    }
  }

  async retrieve(): Promise<[IInstanceWrapper<RIVM>, IModelWrapper<RIVM>]> {
    let iw: IInstanceWrapper<RIVM>;
    let mw: IModelWrapper<RIVM>;
    if (viewContext.graphManager) {
      const replacement = await viewContext.graphManager.getResource(this.id, true);

      // @ts-expect-error We cannot guarantee this resource is the right type...
      iw = replacement.$;
      // @ts-expect-error We cannot guarantee this resource is the right type...
      mw = replacement.__;
    } else {
      throw new Error("Cannot traverse resource relationships without a GraphManager");
    }
    this.$ = iw;
    this.__ = mw;
    return [iw, mw];
  }

  constructor(
    id: string,
    modelWrapper: IModelWrapper<RIVM> | null,
    instanceWrapperFactory: ((
      rivm: RIVM,
    ) => IInstanceWrapper<RIVM>) | null,
    cacheEntry: object | null,
  ) {
    this.id = id;
    // @ts-expect-error I believe some deep type magic would be required to
    // convince TS that `this` is a valid RIVM.
    this.$ = instanceWrapperFactory ? instanceWrapperFactory(this) : null;
    this.__ = modelWrapper;
    if (cacheEntry instanceof ResourceInstanceCacheEntry) {
      this.__cacheEntry = cacheEntry;
    }

    return new Proxy(this, {
      // Synchronous, so an assignment the graph rules out throws where it's made.
      set: (object: ResourceInstanceViewModel<RIVM>, key, value): boolean => {
        const k: string = typeof key === 'symbol' ? key.description || '' : key;
        if (key in object) {
          object[key] = value;
        } else if (k in object || k.startsWith('__')) {
          object[k] = value;
        } else if (object.$) {
          // Retrieved: a pending edit at the root, recorded (and checked) now
          object.$.assign(null, null, k, value);
        } else {
          // Not retrieved yet: record it once it is (errors reject, as before)
          void this.retrieve().then(() => {
            if (!object.$) {
              throw new Error("Could not retrieve resource");
            }
            object.$.assign(null, null, k, value);
          });
        }
        return true;
      },
      get: (object: ResourceInstanceViewModel<RIVM>, key) => {
        const k: string = typeof key === 'symbol' ? key.description || '' : key;
        if (key in object) {
          return object[key];
        } else if (k in object || k.startsWith('__')) {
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
      },
    });
  }

  static async __create(
    tile: Tile,
    node: Node,
    value: any,
    cacheEntry: ResourceInstanceCacheEntry | null
  ): Promise<ResourceInstanceViewModel<any> | null> {
    // Built from core's value for this node; the tile's data is a copy, so
    // it is neither read nor written here.
    let val: string | null = value;
    if (tile) {
      if (value !== null) {
        if (!value && !(value instanceof StaticResource) && !(value instanceof StaticResourceReference)) {
          val = null;
        } else if (value instanceof Promise) {
          return value.then((value) => {
            return ResourceInstanceViewModel.__create(tile, node, value, cacheEntry);
          });
        } else if (typeof value == "string") {
          if (
            /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.exec(
              value,
            )
          ) {
            val = value;
          } else {
            throw new Error(
              `Set resource instances using id, not strings in node ${node.alias}: ${value}`,
            );
          }
        } else if (value instanceof Object && value.resourceId) {
          val = value.resourceId;
        } else if (value instanceof Map && value.get("resourceId")) {
          val = value.get("resourceId");
        } else if (value instanceof Array && value.length < 2 ) {
          if (value.length == 1) {
            return ResourceInstanceViewModel.__create(tile, node, value[0], cacheEntry);
          }
        } else {
          throw new Error("Could not set resource instance from this data");
        }
      }
    }

    if (!tile || !val) {
      return null;
    }
    const str = new ResourceInstanceViewModel(val, null, null, cacheEntry);
    return str;
  }
}
