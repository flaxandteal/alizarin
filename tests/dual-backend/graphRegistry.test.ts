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

  test("instructions must start by creating or loading the graph", () => {
    const csv = "action,subject,object,params.datatype\nadd_node,monument,name,string\n";
    expect(() => module.buildGraphFromCsv(csv, null)).toThrow(/First instruction must be/);
    expect(() => module.buildGraphFromCsv("action,subject,object\n", { autocreate_card: "yes" })).toThrow(
      /Invalid build options/,
    );
  });
});
