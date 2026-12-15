/**
 * Dual-backend: RDM.loadCollectionsForTree loads the collections a tree's
 * values are looked up in, so tree to tiles resolves their labels. Python:
 * crates/alizarin-python/tests/test_rdm_load_collections.py.
 *
 * Runs under both:
 *   npx vitest run tests/dual-backend/rdmLoadCollections.test.ts
 *   npx vitest run -c vitest.napi.config.js tests/dual-backend/rdmLoadCollections.test.ts
 */
import { afterEach, describe, expect, test, vi } from "vitest";
import * as fs from "fs";
import * as path from "path";
import * as wasm from "../../pkg/alizarin";
import { getBackend, getNapiModule, globalRdmHasCollection, treeToTiles } from "../../js/backend";
import { buildGraphFromModelCsvs } from "../../js/csvModelLoader";
import { RDM } from "../../js/rdm";
import { StaticCollection } from "../../js/static-types";

const DIR = path.join(__dirname, "../data/output-parity/csv");
const csv = (name: string) => fs.readFileSync(path.join(DIR, name), "utf8");
const backend = getBackend();
const native: any = backend === "napi" ? getNapiModule() : wasm;
const tree = {
  resourceinstanceid: "0c0c0c0c-0000-4000-8000-000000000001",
  person_type: "Historical Figure",
  names: [{ name_value: "John Smith", name_type: "Preferred Name" }],
};

function setUp() {
  const { graph, collections } = buildGraphFromModelCsvs(
    csv("graph.csv"), csv("nodes.csv"), csv("collections.csv"), "https://example.org/parity",
  );
  const graphId = native.registerGraph(JSON.stringify(graph));
  native.clearGlobalRdmCache();
  RDM.clear();
  for (const collection of collections) RDM.addCollection(new StaticCollection(collection));
  return { graph, graphId };
}

afterEach(() => {
  native.clearGlobalRdmCache();
  RDM.clear();
  vi.restoreAllMocks();
});

describe(`RDM.loadCollectionsForTree [${backend} backend]`, () => {
  test("loads the tree's collections, so tree to tiles resolves its labels", async () => {
    const { graph, graphId } = setUp();
    const expected = native.collectionsForTree(JSON.stringify(tree), graphId);
    expect(expected.length).toBeGreaterThan(0);
    expect(() => treeToTiles(JSON.stringify(tree), graphId)).toThrow();

    expect(await RDM.loadCollectionsForTree(tree, graphId)).toEqual(expected);
    for (const id of expected) expect(globalRdmHasCollection(id)).toBe(true);
    const tiles = treeToTiles(JSON.stringify(tree), graphId);
    const personType = graph.nodes.find((n: any) => n.alias === "person_type").nodeid;
    const tile = tiles.business_data.resources[0].tiles.find((t: any) => personType in t.data);
    expect(typeof tile.data[personType]).toBe("string");
    expect(tile.data[personType]).not.toBe("Historical Figure");
  });

  test("retrieves only what the global cache doesn't hold", async () => {
    const { graphId } = setUp();
    await RDM.loadCollectionsForTree(JSON.stringify(tree), graphId);
    const retrieve = vi.spyOn(RDM, "retrieveCollection");
    await RDM.loadCollectionsForTree(tree, graphId);
    expect(retrieve).not.toHaveBeenCalled();
  });

  test("a tree with no resolvable values needs no collections", async () => {
    const { graphId } = setUp();
    expect(await RDM.loadCollectionsForTree({ names: [{ name_value: "John Smith" }] }, graphId)).toEqual([]);
  });
});
