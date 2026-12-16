/**
 * Backend benchmark — WASM vs NAPI comparison.
 *
 * Run with:
 *   npx vitest bench --run --config benchmarks/vitest.bench.wasm.config.js
 *   npx vitest bench --run --config benchmarks/vitest.bench.napi.config.js
 *
 * CI script: node benchmarks/compare.mjs (runs both, outputs markdown table)
 */
import { bench, describe } from "vitest";
import {
  getBackend,
  createInstanceWrapperForModel,
  createResourceRegistry,
  createStaticGraphMeta,
  parseStaticGraph,
  createStaticTile,
  loadTiles,
  loadTilesFromResource,
  parseStaticResources,
} from "../js/backend";
import * as fs from "fs";
import * as path from "path";
import { ArchesClientLocal } from "../js/client";
import { ResourceModelWrapper, createWKRM, graphManager, staticStore } from "../js/graphManager";
import { RDM } from "../js/rdm";
import { Graph, Resource } from "../js/static/handles";
import { IWKRM } from "../js/interfaces";
import * as MonumentJSON from "../tests/data/models/Monument.json";
import * as GroupJSON from "../tests/data/models/Group.json";
import * as PersonJSON from "../tests/definitions/models/22477f01-1a44-11e9-b0a9-000d3ab1e588.json";
import * as GroupResourceJSON from "../tests/definitions/resources/_07883c9e-b25c-11e9-975a-a4d18cec433a.json";

// ---------------------------------------------------------------------------
// Setup (module-level, runs once before benchmarks)
// ---------------------------------------------------------------------------

const backend = getBackend();

// The ORM over Monument (433 nodes; 3 resources, 43 tiles), read from disk.
// The local client takes its graph list from a file; this one is in memory.
const MONUMENT_ID = "076f9381-7b00-11e9-8d6b-80000b44d1d9";
const MONUMENT_DATA = "tests/data/monument/business_data.json";
class MonumentClient extends ArchesClientLocal {
  async getGraphs(): Promise<any> {
    const meta = createStaticGraphMeta({ graphid: MONUMENT_ID, name: { en: "Monument" }, isresource: true });
    return { models: { [MONUMENT_ID]: meta } };
  }
}
const archesClient = new MonumentClient({
  allGraphFile: () => "",
  graphIdToGraphFile: (graphId: string) => (graphId === MONUMENT_ID ? "tests/data/models/Monument.json" : ""),
  graphIdToResourcesFiles: (graphId: string) => (graphId === MONUMENT_ID ? [MONUMENT_DATA] : []),
  resourceIdToFile: () => MONUMENT_DATA,
  collectionIdToFile: (collectionId: string) => `tests/definitions/collections/${collectionId}.json`,
});
graphManager.archesClient = archesClient;
staticStore.archesClient = archesClient;
RDM.archesClient = archesClient;
await graphManager.initialize({ defaultAllowAllNodegroups: true });
const monuments = await graphManager.get("Monument");

function createTestWKRM(graphData: any): IWKRM {
  const meta = createStaticGraphMeta({
    graphid: graphData.graphid,
    name: graphData.name || "Test Graph",
    slug: "test_graph",
    relatable_resource_model_ids: [],
    resource_2_resource_constraints: [],
    extra_fields: {},
  });
  return createWKRM(meta);
}

const groupGraphJson = JSON.stringify(GroupJSON);
const personGraphJson = JSON.stringify(PersonJSON);

// Pre-parse for benchmarks that need a ready graph
const groupGraph = parseStaticGraph(groupGraphJson);
const personGraph = parseStaticGraph(personGraphJson);

// Register group model
const groupWkrm = createTestWKRM(groupGraph);
const groupModelWrapper = new ResourceModelWrapper(groupWkrm, groupGraph, undefined, true);

// Set up instance wrapper with tiles
const groupWrapper = createInstanceWrapperForModel(groupGraph.graphid);
const resources = (GroupResourceJSON as any).business_data.resources;
loadTilesFromResource(groupWrapper, resources[0]);

// Find the root node alias for populate/toJson
const groupNodes = groupGraph.nodes || [];
const groupRootAlias =
  (groupNodes.find((n: any) => n.istopnode) || groupNodes[0])?.alias || "group";

// Pre-create a tile for data operations
const benchTile = createStaticTile({
  nodegroup_id: "bench-ng-001",
  tileid: "bench-tile-001",
  sortorder: 0,
  resourceinstance_id: "bench-res-001",
  parenttile_id: null,
  data: new Map<string, any>(),
});

// ---------------------------------------------------------------------------
// Benchmarks
// ---------------------------------------------------------------------------

describe(`Graph parsing [${backend}]`, () => {
  bench("parse Group graph (60KB, ~30 nodes)", () => {
    parseStaticGraph(groupGraphJson);
  });

  bench("parse Person graph (228KB, ~100 nodes)", () => {
    parseStaticGraph(personGraphJson);
  });
});

describe(`Model registration [${backend}]`, () => {
  bench("register Group model + build nodes", () => {
    const wkrm = createTestWKRM(groupGraph);
    new ResourceModelWrapper(wkrm, groupGraph, undefined, true);
  });

  bench("register Person model + build nodes", () => {
    const wkrm = createTestWKRM(personGraph);
    new ResourceModelWrapper(wkrm, personGraph, undefined, true);
  });
});

describe(`Tile loading [${backend}]`, () => {
  const tilesOnly = resources[0]?.tiles || [];

  // Free each wrapper: GC can't see the WASM heap behind the handle, so in a
  // loop like this the finalizers lag and WASM runs out of memory.
  bench("loadTiles (tiles array only)", () => {
    const wrapper = createInstanceWrapperForModel(groupGraph.graphid);
    loadTiles(wrapper, tilesOnly);
    wrapper.free?.();
  });

  bench("loadTilesFromResource (full resource)", () => {
    const wrapper = createInstanceWrapperForModel(groupGraph.graphid);
    loadTilesFromResource(wrapper, resources[0]);
    wrapper.free?.();
  });
});

describe(`Path resolution [${backend}]`, () => {
  bench("getValuesAtPath('basic_info.name')", () => {
    groupWrapper.getValuesAtPath("basic_info.name");
  });

  bench("getValuesAtPath('basic_info')", () => {
    groupWrapper.getValuesAtPath("basic_info");
  });
});

describe(`Populate + serialize [${backend}]`, () => {
  // Ensure populated before serialization benchmarks
  groupWrapper.populate(false, [], groupRootAlias);

  // Freed, as the ORM frees it: on WASM the result is on the WASM heap.
  bench("populate (full)", () => {
    groupWrapper.populate(false, [], groupRootAlias).free?.();
  });

  bench("toJson (full serialization)", () => {
    groupWrapper.toJson();
  });
});

describe(`Tile data operations [${backend}]`, () => {
  bench("tile.data.set + get (100 keys)", () => {
    for (let i = 0; i < 100; i++) {
      benchTile.data.set(`node-${i}`, { en: { value: `value-${i}` } });
    }
    for (let i = 0; i < 100; i++) {
      benchTile.data.get(`node-${i}`);
    }
  });

  bench("tile.data.has + delete (100 keys)", () => {
    for (let i = 0; i < 100; i++) {
      benchTile.data.set(`tmp-${i}`, "x");
    }
    for (let i = 0; i < 100; i++) {
      if (benchTile.data.has(`tmp-${i}`)) {
        benchTile.data.delete(`tmp-${i}`);
      }
    }
  });
});

describe(`Resource registry [${backend}]`, () => {
  const resourcesJson = JSON.stringify(resources);

  // Simulate the raw-bytes path (as if read from disk with fs.readFile)
  const businessDataBytes = new Uint8Array(
    Buffer.from(JSON.stringify(GroupResourceJSON))
  );

  // Create a larger payload (~100KB) by duplicating resources to simulate realistic file sizes
  const bulkResources = Array.from({ length: 50 }, (_, i) => {
    const r = JSON.parse(JSON.stringify(resources[0]));
    r.resourceinstance.resourceinstanceid = `bulk-${i}-${r.resourceinstance.resourceinstanceid}`;
    return r;
  });
  const bulkBusinessData = { business_data: { resources: bulkResources } };
  const bulkBytes = new Uint8Array(Buffer.from(JSON.stringify(bulkBusinessData)));

  bench("registry: merge resources JSON (string)", () => {
    const registry = createResourceRegistry();
    if (typeof registry.mergeFromResourcesJson === "function") {
      registry.mergeFromResourcesJson(resourcesJson, true);
    } else if (typeof registry.loadFromResourcesJson === "function") {
      registry.loadFromResourcesJson(resourcesJson, true);
    }
  });

  bench("registry: loadFromBusinessDataBytes (3KB)", () => {
    const registry = createResourceRegistry();
    registry.loadFromBusinessDataBytes(businessDataBytes, true, true);
  });

  bench("registry: loadFromBusinessDataBytes (bulk ~100KB)", () => {
    const registry = createResourceRegistry();
    registry.loadFromBusinessDataBytes(bulkBytes, true, true);
  });
});

// What the static wrappers (notes/static-wrapper-design.md) change: reading
// fields across a large graph's lists and a resource's tiles, through the
// public objects, and the ORM walking resources over them. Run before and
// after each phase.
describe(`Static access [${backend}]`, () => {
  const monumentGraph = parseStaticGraph(
    JSON.stringify((MonumentJSON as any).graph[0]),
  );
  const monumentResources = parseStaticResources(fs.readFileSync(
    path.resolve(__dirname, "../tests/data/monument/business_data.json"), "utf8",
  ));
  let sink = 0;

  bench("graph.nodes: read alias, nodegroup_id, datatype (Monument, 433)", () => {
    for (const node of monumentGraph.nodes) {
      sink += (node.alias?.length ?? 0) + (node.nodegroup_id ? 1 : 0) + node.datatype.length;
    }
  });

  bench("graph.nodes: find by alias (Monument)", () => {
    sink += monumentGraph.nodes.find((node: any) => node.alias === "monument_names") ? 1 : 0;
  });

  bench("graph.edges + cards: read ids (Monument)", () => {
    for (const edge of monumentGraph.edges) sink += edge.domainnode_id.length;
    for (const card of monumentGraph.cards) sink += card.nodegroup_id.length;
  });

  bench("resource.tiles: read nodegroup_id and data (Monument, 3 resources)", () => {
    for (const resource of monumentResources) {
      for (const tile of resource.tiles ?? []) {
        sink += tile.nodegroup_id.length + (tile.data ? 1 : 0);
      }
    }
  });

  // The same through the wrappers (js/static/handles): a graph's lists are
  // read from the handle once and kept, so these read plain JS.
  const graph = Graph.from(monumentGraph);
  const resources = monumentResources.map((handle: any) => new Resource(handle));

  bench("Graph wrapper: nodes, read alias, nodegroupId, datatype (Monument, 433)", () => {
    for (const node of graph.nodes) {
      sink += (node.alias?.length ?? 0) + (node.nodegroupId ? 1 : 0) + node.datatype.length;
    }
  });

  bench("Graph wrapper: getNodeByAlias (Monument)", () => {
    sink += graph.getNodeByAlias("monument_names") ? 1 : 0;
  });

  bench("Graph wrapper: edges + cards, read ids (Monument)", () => {
    for (const edge of graph.edges) sink += edge.domainNodeId.length;
    for (const card of graph.cards ?? []) sink += card.nodegroupId.length;
  });

  bench("Graph wrapper: first nodes read, on a copied handle (Monument)", () => {
    const copy = monumentGraph.copy();
    sink += Graph.from(copy).nodes.length;
    copy.free?.();
  });

  bench("graph handle: copy alone, the case above's overhead (Monument)", () => {
    const copy = monumentGraph.copy();
    sink += copy.graphid.length;
    copy.free?.();
  });

  bench("Resource wrapper: tiles, read nodegroupId and data (Monument, 3 resources)", () => {
    for (const resource of resources) {
      for (const tile of resource.getTiles()) {
        sink += tile.nodegroupId.length + (tile.data ? 1 : 0);
      }
    }
  });

  bench("ORM: Monument resources, all() and the root's forJson (3)", async () => {
    for (const monument of await monuments.all({ pruneTiles: false })) {
      const root = await monument.$.getRootViewModel();
      sink += JSON.stringify(await root.forJson()).length;
    }
  });
});
