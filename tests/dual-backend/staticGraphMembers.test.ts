/**
 * Dual-backend: the graph, list and model members every binding now has,
 * each core's. Python: crates/alizarin-python/tests/test_binding_members.py.
 *
 * Runs under both:
 *   npx vitest run tests/dual-backend/staticGraphMembers.test.ts
 *   npx vitest run -c vitest.napi.config.js tests/dual-backend/staticGraphMembers.test.ts
 */
import { beforeAll, describe, expect, test } from "vitest";
import * as fs from "fs";
import * as path from "path";
import * as wasm from "../../pkg/alizarin";
import {
  createInstanceWrapperForModel,
  createWKRM,
  getBackend,
  getNapiModule,
  parseStaticGraph,
  parseStaticResources,
} from "../../js/backend";
import { ResourceModelWrapper } from "../../js/graphManager";
import { GraphMeta } from "../../js/static/wrappers";
import { Graph } from "../../js/static/handles";

const DIR = path.join(__dirname, "../data/output-parity");
const read = (name: string) => fs.readFileSync(path.join(DIR, name), "utf8");
const backend = getBackend();
const module: any = backend === "napi" ? getNapiModule() : wasm;
const plain = (value: any) => JSON.parse(JSON.stringify(value));

const graphText = read("graph.json");
const resourceFixture = JSON.parse(read("resource.json"));
const coreGraph = JSON.parse(JSON.parse(read("expected.json")).graph);
let graph: any;

beforeAll(() => {
  graph = parseStaticGraph(graphText);
  const wkrm = createWKRM(
    GraphMeta.create({
      graphid: graph.graphid,
      name: "Parity",
      slug: "parity",
      relatable_resource_model_ids: [],
      resource_2_resource_constraints: [],
    }),
  );
  // The handle's own members are under test; the ORM takes it as a `Graph`.
  new ResourceModelWrapper(wkrm, Graph.from(graph), undefined, true);
});

describe(`graph, list and model members [${backend} backend]`, () => {
  test("a graph's fields are core's", () => {
    for (const field of [
      "color",
      "deploymentdate",
      "deploymentfile",
      "is_editable",
      "jsonldcontext",
      "ontology_id",
      "relatable_resource_model_ids",
      "resource_2_resource_constraints",
    ]) {
      expect(plain(graph[field] ?? null), field).toEqual(coreGraph[field]);
    }
    expect(graph.graphId).toBe(graph.graphid);
  });

  test("a graph's node lookups give core's node, or null", () => {
    for (const node of coreGraph.nodes) {
      expect(plain(graph.getNodeByAlias(node.alias))).toEqual(node);
      expect(plain(graph.getNodeById(node.nodeid))).toEqual(node);
    }
    expect(graph.getNodeByAlias("nope")).toBeNull();
    expect(graph.getNodeById("nope")).toBeNull();
  });

  test("a registered graph's schema is the graph's own", () => {
    graph.register();
    expect(graph.getSchema()).toEqual(module.getGraphSchema(graph.graphid));
  });

  test("a list's matching entries at the root are its root-level values", () => {
    const w = createInstanceWrapperForModel(graph.graphid);
    w.loadTilesFromResource(
      parseStaticResources(JSON.stringify({ business_data: { resources: [resourceFixture] } }))[0],
    );
    const list = w.getValuesAtPath("name");
    const tileIds = (values: any[]) => values.map((v: any) => v.tile?.tileid ?? null);
    const nodegroupId = resourceFixture.tiles[0].nodegroup_id;
    expect(tileIds(list.matchingEntries(null, nodegroupId, null))).toEqual(tileIds(list.getAllValues()));
    expect(list.matchingEntries("no-such-tile", nodegroupId, null)).toEqual([]);
  });

  test("the model registry is queried by graph id", () => {
    const Model = backend === "napi" ? module.NapiResourceModelWrapper : module.WASMResourceModelWrapper;
    expect(Model.isModelRegistered(graph.graphid)).toBe(true);
    expect(Model.isModelRegistered("nope")).toBe(false);
    expect(Model.getModelByGraphId("nope")).toBeNull();
    expect(Model.getModelByGraphId(graph.graphid)).not.toBeNull();
  });
});
