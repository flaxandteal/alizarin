/**
 * Dual-backend graph registry and builders: core's errors (the outputs are
 * golden routes graph:fromCsv, graph:fromInstructions and graph:registry).
 * Python: crates/alizarin-python/tests/test_graph_registry.py.
 *
 * Runs under both backends via:
 *   npx vitest run tests/dual-backend/graphRegistry.test.ts (WASM)
 *   npx vitest run -c vitest.napi.config.js tests/dual-backend/graphRegistry.test.ts (NAPI)
 */
import { describe, expect, test } from "vitest";
import { getBackend, getNapiModule } from '../../js/backend';
import * as wasm from '../../pkg/alizarin';

const module: any = getBackend() === 'napi' ? getNapiModule() : wasm;
const MISSING = "Graph 'nope' not registered. Call register_graph() first.";

describe(`graph registry [${getBackend()} backend]`, () => {
  test("a graph that isn't registered is an error, as core gives it", () => {
    expect(() => module.getGraphJson("nope")).toThrow(MISSING);
    expect(() => module.getGraphSchema("nope")).toThrow(MISSING);
    expect(() => module.overrideDescriptorTemplate("nope", "name", "<Name>")).toThrow(MISSING);
    expect(() => module.registerGraph("{")).toThrow(/Failed to parse graph/);
  });

  test("a graph with an unaliased node but the root is not registered", () => {
    const root = { nodeid: "root", name: "Root", datatype: "semantic", graph_id: "unaliased" };
    const child = { ...root, nodeid: "child", name: "Child", alias: null };
    const graph = { graphid: "unaliased", name: { en: "Unaliased" }, root, nodes: [root, child] };
    expect(() => module.registerGraph(JSON.stringify(graph))).toThrow(
      "Graph 'unaliased' has 1 node(s) with no alias, which Arches gives every node it saves: 'Child' (child)",
    );
    expect(() => module.getGraphJson("unaliased")).toThrow(/not registered/);
    child.alias = "child" as never;
    expect(module.registerGraph(JSON.stringify(graph))).toBe("unaliased");
  });

  test("instructions must start by creating or loading the graph", () => {
    const csv = "action,subject,object,params.datatype\nadd_node,monument,name,string\n";
    expect(() => module.buildGraphFromCsv(csv, null)).toThrow(/First instruction must be/);
    expect(() => module.buildGraphFromCsv("action,subject,object\n", { autocreate_card: "yes" })).toThrow(
      /Invalid build options/,
    );
  });
});
