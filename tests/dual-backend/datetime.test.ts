/**
 * The datetime extension's duration and relative-time datatypes end to end,
 * from tests/data/datetime/fixture.json: registered as its JS package does
 * (its native handlers over the C ABI on NAPI, its WASM build's on WASM), a
 * resource converted from a tree (each value as ticks on its node's scale),
 * displayed through the ORM on each node's scale, single values rendered
 * given a node's config, and what conversion and graph edits refuse. Python
 * checks the same in crates/alizarin-python/tests/test_datetime.py, and Rust
 * in ext/datetime/core/tests/host_test.rs.
 *
 * Runs under both:
 *   npx vitest run tests/dual-backend/datetime.test.ts
 *   npx vitest run --config vitest.napi.config.js tests/dual-backend/datetime.test.ts
 */
import { beforeAll, describe, expect, test } from "vitest";
import { createRequire } from "module";
import {
  applyGraphMutationsCreate,
  createWKRM,
  getBackend,
  getNapiModule,
  parseStaticResources,
  treeToTiles,
} from "../../js/backend";
import { wasmReady } from "../../js/_wasm";
import * as wasm from "../../pkg/alizarin";
import { ResourceModelWrapper } from "../../js/graphManager";
import type { ResourceInstanceWrapper } from "../../js/graphManager";
import { ResourceInstanceViewModel } from "../../js/viewModels/ResourceInstanceViewModel";
import { Graph, GraphMeta, Resource } from "../../js/static-types";
import { nodeConfigManager } from "../../js/nodeConfig";
import FIXTURE from "../data/datetime/fixture.json";

const backend = getBackend();
const native = (): any => (backend === "napi" ? getNapiModule() : wasm);

beforeAll(async () => {
  // As @alizarin/datetime does on import: on WASM, registered once core's
  // WASM is ready; on NAPI, what importing @alizarin/datetime-napi does.
  await import("../../ext/datetime/js/src/main");
  if (backend === "napi") {
    createRequire(import.meta.url)("../../ext/datetime/napi/registration.js").register(getNapiModule());
  }
  await wasmReady;
  // Its WASM registration runs after core's is ready.
  await new Promise((resolve) => setTimeout(resolve, 0));
});

/** The fixture's graph, as plain data. */
function graphJson(mutations: unknown[] = []): any {
  const all = { ...FIXTURE.mutations, mutations: [...FIXTURE.mutations.mutations, ...mutations] };
  return JSON.parse(JSON.stringify(applyGraphMutationsCreate(JSON.stringify(all))));
}

/** Tree to tiles against the fixture's graph, strictly. */
function convert(graphId: string, tree: object): any {
  const full = { resourceinstanceid: FIXTURE.tree.resourceinstanceid, ...tree };
  return JSON.parse(JSON.stringify(treeToTiles(JSON.stringify(full), graphId, null, null, false, true)));
}

/** Each node's stored value, by alias. */
function stored(raw: any, resource: any): Record<string, unknown> {
  const alias = Object.fromEntries(raw.nodes.map((n: any) => [n.nodeid, n.alias]));
  return Object.fromEntries(
    resource.tiles.flatMap((t: any) => Object.entries(t.data).map(([id, v]) => [alias[id], v])),
  );
}

/** The fixture's resource, through the ORM. */
async function voyage(): Promise<{ asset: any; raw: any; resource: any }> {
  const raw = graphJson();
  const graph = Graph.fromJson(JSON.stringify({ graph: [raw] }));
  nodeConfigManager.loadFromGraph(graph);
  const wkrm = createWKRM(GraphMeta.create({
    graphid: graph.graphId, name: "Voyage", slug: "voyage",
    relatable_resource_model_ids: [], resource_2_resource_constraints: [],
  }));
  class Voyage extends ResourceInstanceViewModel<any> {
    static _: ResourceInstanceWrapper<any> | null;
    static __: ResourceModelWrapper<any> | null;
  }
  const wrapper = new ResourceModelWrapper(wkrm, graph, Voyage, true);
  Voyage.prototype.__ = wrapper;
  const resource = convert(graph.graphId, FIXTURE.tree).business_data.resources[0];
  const resources = parseStaticResources(JSON.stringify({
    business_data: { resources: [{ ...resource, tiles_loaded: true }] },
  }));
  return {
    asset: await wrapper.fromStaticResource(new Resource(resources[0]), false, false),
    raw,
    resource,
  };
}

describe(`datetime [${backend} backend]`, () => {
  test("both handlers are registered", () => {
    expect(native().hasExtensionHandler("duration")).toBe(true);
    expect(native().hasExtensionHandler("relative-time")).toBe(true);
  });

  test("a tree's values are stored as ticks on each node's scale", async () => {
    const { raw, resource } = await voyage();
    expect(stored(raw, resource)).toEqual(FIXTURE.stored);
  });

  test("display shows each value on its node's scale", async () => {
    const { asset } = await voyage();
    const display = await asset.forDisplayJson(true, "en");
    for (const [alias, expected] of Object.entries(FIXTURE.display)) {
      expect(display.root[alias], alias).toBe(expected);
    }
  });

  test.each(FIXTURE.render)("$datatype $value renders as $expected", ({ datatype, value, config, expected }) => {
    expect(native().extensionRenderDisplay(datatype, value, "en", config)).toBe(expected);
  });

  test.each(FIXTURE.refused)("conversion refuses $tree", ({ tree, error }) => {
    const graphId = graphJson().graphid;
    expect(() => convert(graphId, tree)).toThrow(error);
  });

  test.each(FIXTURE.refused_mutations)("a graph edit is refused: $error", ({ mutation, error }) => {
    expect(() => graphJson([mutation])).toThrow(error);
  });
});
