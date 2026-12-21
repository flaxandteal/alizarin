/**
 * A JS extension handler's value cache hooks (the WASM backend's
 * registerExtensionHandler): `cacheEntries` keeps what a value needs by a
 * store and key, found again with `extensionCacheEntry` once a cache is
 * loaded; `indexSpec` alone caches `Link` keys as related resources; a throw
 * is a warning, not a failure. WASM-only: on NAPI and Python a handler comes
 * from an extension's native module (core's cache_entry_abi_test covers that
 * ABI).
 */
import { afterAll, beforeAll, describe, expect, test, vi } from "vitest";
import {
  parseStaticResources,
  createWKRM,
  registerExtensionHandler,
} from '../js/backend';
import { unregisterExtensionHandler } from '../pkg/alizarin';
import { ResourceModelWrapper } from '../js/graphManager';
import { staticStore } from '../js/staticStore';
import { ResourceInstanceViewModel } from '../js/viewModels/ResourceInstanceViewModel';
import { Graph, GraphMeta, Resource } from '../js/static-types';
import { extensionCacheEntry, clearLoadedValueCaches } from '../js/valueCache';
import * as GraphJSON from "./data/view-models/graph.json";
import * as ResourceJSON from "./data/view-models/resource.json";

const RESOURCE_ID = "eeeeeeee-1111-2222-3333-444444444444";
const UNKNOWN_ID = "eeeeeeee-1111-2222-3333-999999999999";
const plain = (json: any) => JSON.parse(JSON.stringify((json as any).default ?? json));

/** The view-models fixture, three of its nodes as extension datatypes. */
const RETYPED: Record<string, string> = {
  nonlocalized: "test-styled",
  number: "test-linked",
  boolean: "test-broken",
};

/** What `cacheEntries` was last handed, by datatype. */
const seen: Record<string, any> = {};

let instance: any;
let business: any;

beforeAll(async () => {
  registerExtensionHandler("test-styled", {
    // One entry per style key (the value), naming a related resource.
    cacheEntries(value: string, config: unknown, lookups: any) {
      seen.styled = { value, config, known: lookups.resource(RESOURCE_ID), unknown: lookups.resource(UNKNOWN_ID) };
      return { "test.styles": { [value]: { basemap: "osm", near: lookups.resource(RESOURCE_ID)?.title ?? null } } };
    },
  });
  registerExtensionHandler("test-linked", {
    indexSpec: () => ({ class: "Link", keys: [RESOURCE_ID] }),
  });
  registerExtensionHandler("test-broken", {
    cacheEntries() {
      throw new Error("no style here");
    },
  });

  const raw = plain(GraphJSON);
  for (const node of raw.nodes) node.datatype = RETYPED[node.alias] ?? node.datatype;
  const graph = Graph.fromJson(JSON.stringify({ graph: [raw] }));
  const wkrm = createWKRM(GraphMeta.create({
    graphid: graph.graphId,
    name: "Probe",
    slug: "probe",
    relatable_resource_model_ids: [],
    resource_2_resource_constraints: [],
  }));
  class Probe extends ResourceInstanceViewModel<any> {
    static _: any;
    static __: ResourceModelWrapper<any> | null;
  }
  const wrapper = new ResourceModelWrapper(wkrm, graph, Probe, true);
  Probe.prototype.__ = wrapper;
  business = { ...plain(ResourceJSON), tiles_loaded: true };
  const [statics] = parseStaticResources(JSON.stringify({ business_data: { resources: [business] } }));
  staticStore.registry.mergeFromResources([statics], true, true);
  instance = (await wrapper.fromStaticResource(new Resource(statics), false, false)).$;
});

afterAll(() => {
  for (const datatype of Object.values(RETYPED)) unregisterExtensionHandler(datatype);
  clearLoadedValueCaches();
});

describe("A JS handler's value cache hooks [wasm backend]", () => {
  test("cacheEntries keeps entries by store and key, with related resources looked up", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    try {
      const cache = await instance.getValueCache(true);
      expect(seen.styled.value).toBe("RM-001");
      expect(seen.styled.known).toMatchObject({ id: RESOURCE_ID, title: "P" });
      expect(seen.styled.unknown).toBeNull();
      expect(cache.extensions).toEqual({ "test.styles": { "RM-001": { basemap: "osm", near: "P" } } });
      // The broken handler's throw is a warning, and gives no entries.
      expect(warn.mock.calls.flat().join(" ")).toContain("no style here");
    } finally {
      warn.mockRestore();
    }
  });

  test("indexSpec alone caches Link keys as related resources", async () => {
    const cache = await instance.getValueCache(true);
    expect(cache.resources[RESOURCE_ID]).toMatchObject({ id: RESOURCE_ID, title: "P" });
  });

  test("a loaded cache's entries are found by store and key", async () => {
    const cache = await instance.getValueCache(true);
    // Building loads it.
    expect(extensionCacheEntry("test.styles", "RM-001")).toEqual({ basemap: "osm", near: "P" });
    clearLoadedValueCaches();
    expect(extensionCacheEntry("test.styles", "RM-001")).toBeNull();
    // Loading a resource with its cache loads them again.
    const [cached] = parseStaticResources(JSON.stringify({
      business_data: { resources: [{ ...business, __cache: cache }] },
    }));
    staticStore.registry.mergeFromResources([cached], true, true);
    expect(extensionCacheEntry("test.styles", "RM-001")).toEqual({ basemap: "osm", near: "P" });
    expect(extensionCacheEntry("test.styles", "nope")).toBeNull();
    expect(extensionCacheEntry("other.store", "RM-001")).toBeNull();
  });
});
