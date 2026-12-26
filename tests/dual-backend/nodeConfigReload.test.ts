/**
 * Node configs follow the graph, not its id: the model with a layer's nodes
 * added (or changed by mutation) keeps its graph id, and its new nodes'
 * configs must still load, even after a node was asked for before it had one.
 *
 * Runs under both:
 *   npx vitest run tests/dual-backend/nodeConfigReload.test.ts
 *   npx vitest run --config vitest.napi.config.js tests/dual-backend/nodeConfigReload.test.ts
 */
import { beforeAll, expect, test } from "vitest";
import { applyGraphMutationsCreate } from "../../js/backend";
import { wasmReady } from "../../js/_wasm";
import { Graph } from "../../js/static-types";
import { nodeConfigManager, StaticNodeConfigBoolean } from "../../js/nodeConfig";

const GRAPH_ID = "c0f10000-0000-4000-8000-000000000001";

beforeAll(async () => {
  await wasmReady;
});

function model(withLayer: boolean): Graph {
  const mutations: any[] = [
    {"CreateGraph": {"name": "Recipe", "is_resource": true, "root_alias": "recipe",
                     "root_ontology_class": "http://example.org/Recipe", "graph_id": GRAPH_ID}},
    {"AddNode": {"parent_alias": "recipe", "alias": "title", "name": "Title", "cardinality": "1",
                 "datatype": "string", "ontology_class": "http://example.org/Title",
                 "parent_property": "http://example.org/has_title", "options": {}}},
  ];
  if (withLayer) {
    mutations.push(
      {"AddNode": {"parent_alias": "recipe", "alias": "timed", "name": "Timed", "cardinality": "1",
                   "datatype": "boolean", "ontology_class": "http://example.org/Timed",
                   "parent_property": "http://example.org/is_timed", "options": {},
                   "config": {"trueLabel": {"en": "timed"}, "falseLabel": {"en": "untimed"}}}},
    );
  }
  const raw = JSON.parse(JSON.stringify(applyGraphMutationsCreate(JSON.stringify({
    mutations, options: {autocreate_card: true, autocreate_widget: false},
  }))));
  return Graph.fromJson(JSON.stringify({ graph: [raw] }));
}

test("a layer's new node gets its config under the same graph id", () => {
  const base = model(false);
  const layered = model(true);
  expect(layered.graphId).toBe(base.graphId);
  const timed = (layered.toJSON() as any).nodes.find((n: any) => n.alias === "timed");
  const node = { nodeId: timed.nodeid, datatype: "boolean" } as any;

  nodeConfigManager.loadFromGraph(base);
  // Asked for before any loaded graph has it: none, and cached as none.
  expect(nodeConfigManager.retrieve(node)).toBeNull();

  nodeConfigManager.loadFromGraph(layered);
  expect(nodeConfigManager.retrieve(node)).toBeInstanceOf(StaticNodeConfigBoolean);
});
