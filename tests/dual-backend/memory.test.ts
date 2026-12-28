/**
 * What is freed once dropped: an instance's backend wrapper, a replaced
 * model, and, on WASM, the linear memory they took (which getMemoryUsage
 * reports), with GC forced through Node's runtime flag; and what `free()`
 * and an instance's `release()` give back with no GC at all.
 *
 * Run with:
 *   npx vitest run tests/dual-backend/memory.test.ts
 *   npx vitest run --config vitest.napi.config.js tests/dual-backend/memory.test.ts
 */
import { beforeAll, describe, expect, test } from "vitest";
import { readFileSync } from "fs";
import v8 from "v8";
import vm from "vm";
import {
  applyGraphMutationsCreate,
  createWKRM,
  getBackend,
  getMemoryUsage,
  parseStaticResources,
  registeredModelCount,
} from "../../js/backend";
import { wasmReady } from "../../js/_wasm";
import { GraphManager, ResourceModelWrapper } from "../../js/graphManager";
import { Graph, Resource } from "../../js/static-types";
import { archesClient } from "../../js/client";

const GRAPH_ID = "c0f10000-0000-4000-8000-0000000000ad";
const RESOURCE_ID = "c0f10000-0000-4000-8000-0000000000be";
const backend = getBackend();

v8.setFlagsFromString("--expose_gc");
const gc: () => void = vm.runInNewContext("gc");

/** Collect, and let finalizers run. */
async function settle() {
  for (let i = 0; i < 3; i++) {
    gc();
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
}

function graphJson(withLayer: boolean): any {
  const mutations: any[] = [
    {"CreateGraph": {"name": "Memory Recipe", "is_resource": true, "root_alias": "recipe",
                     "root_ontology_class": "http://example.org/Recipe", "graph_id": GRAPH_ID}},
    {"AddNode": {"parent_alias": "recipe", "alias": "title", "name": "Title", "cardinality": "1",
                 "datatype": "string", "ontology_class": "http://example.org/Title",
                 "parent_property": "http://example.org/has_title", "options": {}}},
  ];
  if (withLayer) {
    mutations.push({"AddNode": {"parent_alias": "recipe", "alias": "timed", "name": "Timed",
      "cardinality": "1", "datatype": "boolean", "ontology_class": "http://example.org/Timed",
      "parent_property": "http://example.org/is_timed", "options": {}}});
  }
  return JSON.parse(JSON.stringify(applyGraphMutationsCreate(JSON.stringify({
    mutations, options: {autocreate_card: true, autocreate_widget: false},
  }))));
}

let manager: GraphManager;
let base: Graph;
let full: Graph;
let resourceJson: string;

beforeAll(async () => {
  await wasmReady;
  const plain = graphJson(false);
  const layered = graphJson(true);
  base = Graph.fromJson(JSON.stringify({ graph: [plain] }));
  full = Graph.fromJson(JSON.stringify({ graph: [layered] }));
  const title = layered.nodes.find((n: any) => n.alias === "title");
  resourceJson = JSON.stringify({ business_data: { resources: [{
    resourceinstance: { resourceinstanceid: RESOURCE_ID, graph_id: GRAPH_ID, name: "Bread", descriptors: {} },
    tiles: [{ tileid: "c0f10000-0000-4000-8000-0000000000c1", nodegroup_id: title.nodegroup_id,
      parenttile_id: null, resourceinstance_id: RESOURCE_ID, sortorder: 0,
      data: { [title.nodeid]: { en: { value: "Bread", direction: "ltr" } } } }],
    tiles_loaded: true,
  }] } });
  manager = new GraphManager(archesClient);
  manager.registerLayeredGraph(base, [full], true);
});

/** A view model of the resource, through the current model. */
async function asset(): Promise<any> {
  const [parsed] = parseStaticResources(resourceJson);
  return manager.graphs.get(GRAPH_ID)!.fromStaticResource(new Resource(parsed), false, false);
}

describe(`memory [${backend} backend]`, () => {
  test("a dropped instance's backend wrapper is freed", async () => {
    // Its tile loader, kept by the backend wrapper, once reached the
    // instance (and so the wrapper): a cycle through Rust GC can't see.
    let freed = 0;
    const registry = new FinalizationRegistry(() => freed++);
    // Each made and dropped in its own frame, so the test holds none.
    const makeAndDrop = async () => {
      const vm = await asset();
      await vm.forJson(true);
      registry.register(vm.$.handle, null);
    };
    for (let i = 0; i < 50; i++) {
      await makeAndDrop();
    }
    await settle();
    expect(freed).toBe(50);
  });

  test("layer switches release each replaced model", () => {
    const count = registeredModelCount();
    for (let i = 0; i < 50; i++) {
      manager.registerLayeredGraph(base, i % 2 ? [full] : [], true);
    }
    expect(registeredModelCount()).toBe(count);
  });

  test.runIf(backend === "wasm")("WASM memory is the module's, and levels off", async () => {
    await settle();
    const first = getMemoryUsage().wasmMemory;
    // The module's linear memory: whole 64 KiB pages, more than Node's
    // arrayBuffers count.
    expect(first % 65536).toBe(0);
    expect(first).toBeGreaterThan(1 << 20);
    for (let round = 0; round < 3; round++) {
      for (let i = 0; i < 200; i++) {
        manager.registerLayeredGraph(base, i % 2 ? [full] : [], true);
        await (await asset()).forJson(true);
      }
      await settle();
    }
    // It only grows, so it is the same once it has room for one round.
    const settled = getMemoryUsage().wasmMemory;
    for (let i = 0; i < 200; i++) {
      manager.registerLayeredGraph(base, i % 2 ? [full] : [], true);
      await (await asset()).forJson(true);
    }
    await settle();
    expect(getMemoryUsage().wasmMemory).toBe(settled);
  });

  test("a graph, instance or resource freed (released) twice is a no-op", async () => {
    const graph = Graph.fromJson(JSON.stringify({ graph: [graphJson(false)] }));
    const nodes = graph.nodes;
    const model = new ResourceModelWrapper(createWKRM(graph.meta), graph, null, true);
    graph.free();
    graph.free();
    // What was read stays; the model holds its own copy.
    expect(graph.nodes).toBe(nodes);
    expect(model.graph.nodes.length).toBe(nodes.length);
    const [parsed] = parseStaticResources(resourceJson);
    const resource = new Resource(parsed);
    const vm = await manager.graphs.get(GRAPH_ID)!.fromStaticResource(resource, false, false);
    await vm.forJson(true);
    vm.$.release();
    vm.$.release();
    resource.free();
    resource.free();
  });

  test.runIf(backend === "wasm")("a freed WASM graph or resource refuses what it hadn't read", () => {
    const graph = Graph.fromJson(JSON.stringify({ graph: [graphJson(false)] }));
    graph.free();
    expect(() => graph.copy()).toThrow();
    const resource = new Resource(parseStaticResources(resourceJson)[0]);
    resource.free();
    expect(() => resource.toJSON()).toThrow();
  });

  test.runIf(backend === "wasm")("parsing and freeing in a loop levels off, uncollected", async () => {
    // A WASM handle's memory isn't the JS collector's to count, so it
    // seldom collects one: freed explicitly, with no GC, memory stays put.
    const text = readFileSync(
      "tests/definitions/models/07883c9e-b25c-11e9-975a-a4d18cec433a.json", "utf8");
    const round = async () => {
      for (let i = 0; i < 200; i++) {
        const graph = Graph.fromJson(text);
        expect(graph.nodes.length).toBeGreaterThan(0);
        graph.free();
        const [parsed] = parseStaticResources(resourceJson);
        const resource = new Resource(parsed);
        const vm = await manager.graphs.get(GRAPH_ID)!.fromStaticResource(resource, false, false);
        await vm.forJson(true);
        // The instance first: it may read its resource.
        vm.$.release();
        resource.free();
      }
    };
    await round();
    const settled = getMemoryUsage().wasmMemory;
    for (let i = 0; i < 3; i++) await round();
    expect(getMemoryUsage().wasmMemory).toBe(settled);
    // 800 graph parses: under 2s locally, past vitest's 5s default on CI.
  }, 60_000);
});
