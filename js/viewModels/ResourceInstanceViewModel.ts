import {
  IStringKeyedObject,
  IInstanceWrapper,
  IModelWrapper,
  IViewModel,
  IPseudo,
  type RenderRequest,
} from "../interfaces";
import type { StaticResourceReference, StaticTile as StaticTileJson } from "../static/data";
import { resourceReference } from "../backend";
import type { Tile } from "../static/handles";
import { ResourceDescriptors, type DescriptorString, type Node } from "../static/wrappers";
import { AttrPromise } from "../utils";
import { recordNativeTiming } from '../wasmTiming';
import { RDM } from '../rdm';
import { nodeConfigManager } from '../nodeConfig';
import { staticStore } from '../staticStore';
import { viewContext, DEFAULT_LANGUAGE } from "./types";
import { ResourceInstanceCacheEntry } from "./cacheEntries";

/**
 * A resource model's instances (exported as `AlizarinModel`). A subclass
 * names its model by `static modelName`, which `of` sets, else by its class
 * name, which a minifier may rename:
 *
 *     class Person extends AlizarinModel.of('Person') {}
 *
 * The wrappers are typed by the subclass (`this`), so the type parameter is
 * unused: it stays so that `extends AlizarinModel<Person>` still compiles.
 */
export class ResourceInstanceViewModel<_RIVM = unknown> implements IStringKeyedObject {
  /** The model this class's instances are of: its class name, or graph id. */
  static modelName?: string;

  /**
   * A base for a model's class, naming the model: `class Person extends
   * AlizarinModel.of('Person') {}`. A string survives minification, where a
   * class's own name may not.
   */
  static of<C extends abstract new (...args: any[]) => ResourceInstanceViewModel>(this: C, modelName: string): C {
    // @ts-expect-error TS can't extend an abstract constructor type param here.
    const named = class extends this {};
    Object.defineProperty(named, 'modelName', { value: modelName, enumerable: true });
    return named as unknown as C;
  }

  [key: string | symbol]: any;
  _: IViewModel | Promise<IViewModel> | undefined = undefined;
  $: IInstanceWrapper<this> | null;
  __: IModelWrapper<this> | null;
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

  // Each is null when there is none (not retrieved, or not computed). A
  // name, description or map popup is a DescriptorString: a String in the
  // current language, holding the others.
  async getName(retrieveIfNeeded: boolean=false): Promise<DescriptorString | null> {
    return (await this.getDescriptors(retrieveIfNeeded))?.name ?? null;
  }

  async getSlug(retrieveIfNeeded: boolean=false): Promise<string | null> {
    return (await this.getDescriptors(retrieveIfNeeded))?.slug ?? null;
  }

  async getDescription(retrieveIfNeeded: boolean=false): Promise<DescriptorString | null> {
    return (await this.getDescriptors(retrieveIfNeeded))?.description ?? null;
  }

  async getMapPopup(retrieveIfNeeded: boolean=false): Promise<DescriptorString | null> {
    return (await this.getDescriptors(retrieveIfNeeded))?.mapPopup ?? null;
  }

  async getDescriptors(retrieveIfNeeded: boolean=false): Promise<ResourceDescriptors | undefined> {
    // The resource itself, once retrieved; until then its cache entry's.
    if (this.$) {
      return this.$.getDescriptors();
    }
    if (this.__cacheEntry?.descriptors) {
      return new ResourceDescriptors(this.__cacheEntry.descriptors);
    }
    if (retrieveIfNeeded) {
      const [iw] = await this.retrieve();
      if (iw) {
        return iw.getDescriptors();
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

  /**
   * This resource's reference in `language` (default: the current
   * language), core's `StaticResourceReference` with `root` null: the loaded
   * resource's, else its cache entry's (or the registry's summary of it),
   * else its model's. As Python's.
   */
  __reference(language?: string): StaticResourceReference {
    const loaded = this.$?.handle.getReference(language);
    if (loaded) {
      return loaded;
    }
    const entry = this.__cacheEntry;
    return resourceReference({
      datatype: 'resource-instance',
      id: entry?.id ?? this.id,
      type: entry?.type ?? this.__?.wkrm.modelClassName ?? '',
      graphId: entry?.graphId ?? this.__?.wkrm.graphId ?? '',
      title: entry?.title ?? null,
      descriptors: entry?.descriptors ?? null,
      meta: entry?.meta ?? null,
    }, language, staticStore.registry.handle);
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
      if (!this.$.handle.tilesLoaded()) {
        await this.$.ensureTilesLoaded();
      }
      rootJson = this.$.handle.toJson();
      recordNativeTiming("forJson: toJson", performance.now() - t0);
    }
    recordNativeTiming("forJson total (viewModels)", performance.now() - forJsonStart);

    const reference = this.__reference();
    reference.root = rootJson;
    return reference;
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
      const ncm = nodeConfigManager.wasmManager;

      // Every tile, then one synchronous call, as forJson. Core labels
      // concepts through its global RDM cache, as the renderers do.
      t0 = performance.now();
      if (!this.$.handle.tilesLoaded()) {
        await this.$.ensureTilesLoaded();
      }
      await RDM.addToGlobalCache();
      rootJson = this.$.handle.toDisplayJson(ncm, lang, staticStore.registry.handle);
      recordNativeTiming("forDisplayJson: toDisplayJson", performance.now() - t0);
    }
    recordNativeTiming("forDisplayJson total (viewModels)", performance.now() - forJsonStart);

    const reference = this.__reference(language || DEFAULT_LANGUAGE);
    reference.root = rootJson;
    return reference;
  }

  /**
   * One call into core's renderers (`toRenderJson`, `renderMarkdown`,
   * `renderFlatMarkdown`, `renderValue` on the native handle), after
   * retrieving the resource and loading its tiles: the options with the
   * current language if they give none. Concepts resolve through core's
   * global RDM cache (as on Python), so the collections `RDM` holds go
   * there first.
   */
  private async renderWith<T>(
    method: "toRenderJson" | "renderMarkdown" | "renderFlatMarkdown" | "renderElements" | "renderValue",
    options: RenderRequest,
  ): Promise<T> {
    if (!this.$) {
      await this.retrieve();
      if (!this.$) {
        throw new Error("Could not retrieve resource");
      }
    }
    if (!this.$.handle.tilesLoaded()) {
      await this.$.ensureTilesLoaded();
    }
    await RDM.addToGlobalCache();
    const request = { ...options, language: options.language ?? DEFAULT_LANGUAGE };
    return this.$.handle[method](nodeConfigManager.wasmManager, request, staticStore.registry.handle);
  }

  /**
   * The render tree: each value a leaf `{"@kind", ...}` (core's Render
   * serialisation), the whole resource or `options.node`'s subtree (`tile`
   * where the node repeats), to `options.maxDepth`.
   */
  async toRenderJson(options: RenderRequest = {}): Promise<any> {
    return this.renderWith("toRenderJson", options);
  }

  /**
   * Core's markdown in the tree's shape: each value a `{text, clean}`
   * fragment, a node's own value under `"_"`. Links come from
   * `options.templates`. To change a value's link or markup, edit
   * `toRenderJson`'s tree and render it (`renderers.renderMarkdownTree`).
   */
  async renderMarkdown(options: RenderRequest = {}): Promise<any> {
    return this.renderWith("renderMarkdown", options);
  }

  /** Core's FlatMarkdownRenderer block, as `renderMarkdown`. */
  async renderFlatMarkdown(options: RenderRequest = {}): Promise<string> {
    return this.renderWith("renderFlatMarkdown", options);
  }

  /**
   * Core's custom elements (`<az-resource>`, `<az-node alias name>`, ...):
   * one string, well-formed XML and HTML both, as `renderMarkdown`
   * (`options.elementPrefix` for another prefix).
   */
  async renderElements(options: RenderRequest = {}): Promise<string> {
    return this.renderWith("renderElements", options);
  }

  /**
   * `options.node`'s own value as one `{text, clean}` fragment, or null if
   * it has none.
   */
  async renderValue(
    options: RenderRequest,
  ): Promise<{ text: string; clean: string } | null> {
    return this.renderWith("renderValue", options);
  }

  async retrieve(): Promise<[IInstanceWrapper<this>, IModelWrapper<this>]> {
    let iw: IInstanceWrapper<this>;
    let mw: IModelWrapper<this>;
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
    modelWrapper: IModelWrapper<any> | null,
    instanceWrapperFactory: ((
      rivm: any,
    ) => IInstanceWrapper<any>) | null,
    cacheEntry: object | null,
  ) {
    this.id = id;
    this.$ = instanceWrapperFactory ? instanceWrapperFactory(this) : null;
    this.__ = modelWrapper;
    if (cacheEntry instanceof ResourceInstanceCacheEntry) {
      this.__cacheEntry = cacheEntry;
    }

    return new Proxy(this, {
      // Synchronous, so an assignment the graph rules out throws where it's made.
      set: (object: ResourceInstanceViewModel, key, value): boolean => {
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
      get: (object: ResourceInstanceViewModel, key) => {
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
        if (!value) {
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
    // Without an entry given, the store's, if it knows the resource (as a
    // value cache loaded it, or loaded itself): rendered without fetching.
    const related = cacheEntry ? null : staticStore.registry.relatedEntry(val);
    const entry = cacheEntry ?? (related ? new ResourceInstanceCacheEntry({
      meta: related.meta ?? undefined,
      id: related.id,
      type: related.type,
      graphId: related.graphId,
      title: related.title ?? null,
      descriptors: related.descriptors ?? null,
    }) : null);
    const str = new ResourceInstanceViewModel(val, null, null, entry);
    return str;
  }
}
