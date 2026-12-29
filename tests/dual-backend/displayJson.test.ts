/**
 * forDisplayJson in a language: concepts labelled through core's global RDM
 * cache, filled from RDM (a collection added with RDM.addCollection alone),
 * as the renderers and Python label them; linked resources named from the
 * registry. Rós Madair's bilingual hand-off, item 4. Fixtures in
 * tests/data/display-language/, shared with Python's test_display_json.py.
 *
 * Runs under both backends via:
 *   npx vitest run tests/dual-backend/displayJson.test.ts (WASM)
 *   npx vitest run -c vitest.napi.config.js tests/dual-backend/displayJson.test.ts (NAPI)
 */
import { beforeAll, describe, expect, test, vi } from "vitest";
import * as fs from "fs";
import * as path from "path";
import { createWKRM, getBackend, parseStaticResources } from "../../js/backend";
import { wasmReady } from "../../js/_wasm";
import { ResourceModelWrapper } from "../../js/graphManager";
import { ResourceInstanceViewModel } from "../../js/viewModels/ResourceInstanceViewModel";
import { Graph, GraphMeta, Resource } from "../../js/static-types";
import { nodeConfigManager } from "../../js/nodeConfig";
import { staticStore } from "../../js/staticStore";
import { RDM, StaticCollection } from "../../js/rdm";

const DATA = path.join(__dirname, "../data/display-language");
const read = (name: string) => fs.readFileSync(path.join(DATA, name), "utf8");
const GRAPH_JSON = read("graph.json");
const { resource: RESOURCE, targets: TARGETS, collection: COLLECTION } = JSON.parse(read("data.json"));
const GRAPH = JSON.parse(GRAPH_JSON).graph[0];
const MISSING = "4d4d4d4d-0000-4000-8000-0000000000ff";

let display: (language: string) => Promise<any>;

beforeAll(async () => {
  await wasmReady;
  const graph = Graph.fromJson(GRAPH_JSON);
  nodeConfigManager.loadFromGraph(graph);
  const wkrm = createWKRM(GraphMeta.create({
    graphid: GRAPH.graphid, name: GRAPH.name, slug: GRAPH.slug,
    relatable_resource_model_ids: [], resource_2_resource_constraints: [],
  } as any));
  class Probe extends ResourceInstanceViewModel<any> {}
  const wrapper = new ResourceModelWrapper(wkrm, graph, Probe as any, true);
  (Probe as any).prototype.__ = wrapper;
  const [parsed] = parseStaticResources(JSON.stringify({ business_data: { resources: [RESOURCE] } }));
  const targets = parseStaticResources(JSON.stringify({ business_data: { resources: TARGETS } }));
  staticStore.registry.mergeFromResources(targets.map((r: any) => new Resource(r)), false, false);
  // Added as a consumer would: no hierarchy lookup, no global-cache call.
  RDM.addCollection(new StaticCollection(COLLECTION));
  display = async (language) => {
    vi.spyOn(console, "warn").mockImplementation(() => {});
    const asset: any = await wrapper.fromStaticResource(new Resource(parsed), false, false);
    return asset.forDisplayJson(true, language);
  };
});

describe(`forDisplayJson in a language [${getBackend()} backend]`, () => {
  test("concepts are labelled in the language, from a collection RDM holds", async () => {
    expect((await display("en")).root).toMatchObject({ material: "Stone", materials: ["Stone", "Sand"] });
    expect((await display("ga")).root).toMatchObject({ material: "Cloch", materials: ["Cloch", "Gaineamh"] });
  });

  test("the reference around the tree is core's, in the language", async () => {
    const { root: _root, ...reference } = await display("ga");
    expect(reference).toEqual({
      id: RESOURCE.resourceinstance.resourceinstanceid,
      graphId: GRAPH.graphid,
      type: "ProbeModel",
      typeName: "Samhail Thástála",
      title: "Tástáil a haon",
      descriptors: RESOURCE.resourceinstance.descriptors,
      legacyid: null,
      meta: null,
    });
  });

  test("linked resources are named in the language, else their only one, else their id", async () => {
    expect((await display("ga")).root).toMatchObject({
      part_of: "Geata",
      refers_to: ["Geata", "Wall", MISSING],
    });
  });
});
