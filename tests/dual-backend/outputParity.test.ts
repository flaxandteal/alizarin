/**
 * Output parity: every route that hands a static type to JS gives exactly
 * core's serialisation, as recorded in tests/data/output-parity/expected.json
 * by crates/alizarin-core/tests/output_parity_test.rs. The comparison is of
 * `JSON.stringify` output, byte for byte: key presence (`null` vs missing),
 * key order and values. Python is held to the same file in
 * crates/alizarin-python/tests/test_output_parity.py.
 *
 * Getters are checked too: none may return `undefined` (WASM's default for an
 * empty `Option`, where NAPI gives `null`), and a getter named after a field
 * returns that field's value.
 *
 * The binding parity manifest (binding-parity.json) pins which members exist;
 * this pins what they return.
 *
 * Runs under both:
 *   npx vitest run tests/dual-backend/outputParity.test.ts
 *   npx vitest run --config vitest.napi.config.js tests/dual-backend/outputParity.test.ts
 */
import { describe, expect, test, beforeAll } from "vitest";
import * as fs from "fs";
import * as path from "path";
import * as wasm from "../../pkg/alizarin";
import { GraphMeta, ResourceMetadata, ResourceSummary } from "../../js/static/wrappers";
import { Graph } from "../../js/static/handles";
import {
  getBackend,
  getNapiModule,
  parseStaticGraph,
  createWKRM,
  createStaticTile,
  createStaticNode,
  createStaticNodegroup,
  createStaticEdge,
  createStaticCard,
  createStaticPublication,
  createStaticCardsXNodesXWidgets,
  createStaticResource,
  createResourceRegistry,
  createInstanceWrapperForModel,
  loadTiles,
  parseStaticResources,
  renderMarkdownFragment,
  renderMarkdownTree,
  renderElementsTree,
  renderResource,
  resourceIdForKey,
  resourceLinks,
  resourceReference,
  quantizeEdtf,
  createStaticResourceFromSummary,
  summaryToMetadata,
  tilesToTree,
  cardsToTree,
  batchTilesToTrees,
  treeToTiles,
  batchTreesToTiles,
  mergeResources,
  batchMergeResources,
  buildPrebuildExport,
  summariesFromBusinessDataJson,
  setDescriptorLanguages,
} from "../../js/backend";
import { ResourceModelWrapper } from "../../js/graphManager";
import { composeResourceLayers, buildGraphFromModelCsvs, buildResourcesFromBusinessCsv, validateModelCsvs } from "../../js/csvModelLoader";
import { resourceLifecycleState, transitionResourceLifecycle } from "../../js/lifecycle";

const DIR = path.join(__dirname, "../data/output-parity");
const read = (name: string) => fs.readFileSync(path.join(DIR, name), "utf8");
const golden: Record<string, string> = JSON.parse(read("expected.json"));
const backend = getBackend();

const graphText = read("graph.json");
const graphFixture = JSON.parse(graphText).graph[0];
const resourceFixture = JSON.parse(read("resource.json"));
/** Nested nodegroups: an empty group, and a tile with no parent tile (also
 * the ORM scenarios' fixture). */
const nestedGraphText = read("../nested-groups/graph.json");
const nestedResourceFixture = JSON.parse(read("../nested-groups/resource.json"));
/** A real Arches 8 graph (arches-her's Monument) and resources made against
 * it: every nodegroup filled, orphans, names only. */
const monumentGraphText = JSON.stringify(JSON.parse(read("../models/Monument.json")).graph[0]);
const monumentResources: any[] = JSON.parse(read("../monument/business_data.json")).business_data.resources;
/** Arches' own test exports (scripts/fixtures/arches_upstream.py). */
const UPSTREAM_CASES = ["data_types", "jsonld", "resource_export", "spatial_views"];
const layerFixture = JSON.parse(read("resource-layer.json"));
const RESOURCE_ID = resourceFixture.resourceinstance.resourceinstanceid;
/** Arches' Standard lifecycle, as in graph.json. */
const ACTIVE = "f75bb034-36e3-4ab4-8167-f520cf0b4c58";
const RETIRED = "d95d9c0e-0e2c-4450-93a3-d788b91abcc8";
/** Fixes the ids treeToTiles gives cardinality-n tiles. */
const TILE_NAMESPACE = "0d0d0d0d-0000-4000-8000-000000000001";
/** A tree whose `name` (a string node) can't be coerced, as in output_parity_test.rs. */
const DROPPED_TREES = '[{"resourceinstanceid": "0e0e0e0e-0000-4000-8000-000000000001", "name": true}]';
/** The RDM namespace the CSV fixtures' graph is built in. */
const CSV_NAMESPACE = "https://example.org/parity";

/** Keys sorted at every level: for routes that return a string serialised
 * straight from a struct (field order, identical on every backend because
 * core writes it), compared with the golden's sorted form. */
function sortKeys(value: any): any {
  if (Array.isArray(value)) return value.map(sortKeys);
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.keys(value).sort().map((k) => [k, sortKeys(value[k])]));
  }
  return value;
}

/**
 * Getters whose value is not the field's JSON, by class: each needs a reason.
 * A getter not listed here and named after a field must return that field.
 */
const GETTER_EXCEPTIONS: Record<string, Record<string, string>> = {
  tile: { data: "a Map by design: js/backend.ts's write-through tile.data, on WASM and NAPI" },
};

let graph: any;
let nestedGraph: any;
let monumentGraph: any;
let model: any;
let full: any;
let fullByLanguage: any;

/** resource.json with its descriptors in Arches' per-language form: its own
 * (flat, so "en") under "en", the slug beside, and a name under "de"; every
 * language is kept (the golden's "resource:by_language", as
 * output_parity_test.rs makes it). */
const { slug: fixtureSlug, ...fixtureEn } = resourceFixture.resourceinstance.descriptors;
const resourceByLanguage = {
  ...resourceFixture,
  resourceinstance: {
    ...resourceFixture.resourceinstance,
    descriptors: { de: { name: "Parität eins" }, en: fixtureEn, slug: fixtureSlug },
  },
};

function loadRegistry(resource: any) {
  const registry = createResourceRegistry();
  const json = JSON.stringify([resource]);
  if (typeof registry.mergeFromResourcesJson === "function") registry.mergeFromResourcesJson(json, true);
  else registry.loadFromResourcesJson(json, true);
  return registry;
}

beforeAll(() => {
  // The handles' output is under test; the ORM takes each as a `Graph`.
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
  model = new ResourceModelWrapper(wkrm, Graph.from(graph), undefined, true);
  nestedGraph = parseStaticGraph(nestedGraphText);
  new ResourceModelWrapper(
    createWKRM(
      GraphMeta.create({
        graphid: nestedGraph.graphid,
        name: "Nested",
        slug: "nested",
        relatable_resource_model_ids: [],
        resource_2_resource_constraints: [],
      }),
    ),
    Graph.from(nestedGraph),
    undefined,
    true,
  );
  monumentGraph = parseStaticGraph(monumentGraphText);
  new ResourceModelWrapper(
    createWKRM(
      GraphMeta.create({
        graphid: monumentGraph.graphid,
        name: "Monument",
        slug: "monument",
        relatable_resource_model_ids: [],
        resource_2_resource_constraints: [],
      }),
    ),
    Graph.from(monumentGraph),
    undefined,
    true,
  );
  const registry = loadRegistry(resourceFixture);
  full = registry.getFull(RESOURCE_ID);
  (globalThis as any).__parityRegistry = registry;
  fullByLanguage = loadRegistry(resourceByLanguage).getFull(RESOURCE_ID);
});

/** Each object a route returns, with the golden label it must match. */
function routes(): [string, string, () => any][] {
  const out: [string, string, () => any][] = [
    ["graph", "graph", () => graph],
    ["graph.name", "graph.name", () => graph.name],
    ["graph.root", "graph.root", () => graph.root],
  ];
  graphFixture.nodes.forEach((n: any, i: number) =>
    out.push([`graph.nodes[${i}]`, `node:${n.alias}`, () => graph.nodes[i]]),
  );
  graphFixture.nodegroups.forEach((g: any, i: number) =>
    out.push([`graph.nodegroups[${i}]`, `nodegroup:${g.nodegroupid}`, () => graph.nodegroups[i]]),
  );
  graphFixture.edges.forEach((e: any, i: number) =>
    out.push([`graph.edges[${i}]`, `edge:${e.edgeid}`, () => graph.edges[i]]),
  );
  graphFixture.cards.forEach((c: any, i: number) => {
    out.push([`graph.cards[${i}]`, `card:${c.cardid}`, () => graph.cards[i]]);
    c.constraints.forEach((k: any, j: number) =>
      out.push([`graph.cards[${i}].constraints[${j}]`, `constraint:${k.constraintid}`, () => graph.cards[i].constraints[j]]),
    );
  });
  graphFixture.cards_x_nodes_x_widgets.forEach((x: any, i: number) =>
    out.push([`graph.cards_x_nodes_x_widgets[${i}]`, `cxnxw:${x.id}`, () => graph.cards_x_nodes_x_widgets[i]]),
  );
  graphFixture.functions_x_graphs.forEach((f: any, i: number) =>
    out.push([`graph.functions_x_graphs[${i}]`, `fxg:${f.id}`, () => graph.functions_x_graphs[i]]),
  );
  out.push(["registry.getFull", "resource", () => full]);
  out.push(["registry.getFull(per-language descriptors)", "resource:by_language", () => fullByLanguage]);
  out.push(["registry.getSummary", "resource.summary", () => (globalThis as any).__parityRegistry.getSummary(RESOURCE_ID)]);
  out.push([
    "summaryToMetadata",
    "resource.summary.metadata",
    () => summaryToMetadata((globalThis as any).__parityRegistry.getSummary(RESOURCE_ID)),
  ]);
  out.push([
    "createStaticResourceFromSummary",
    "resource.from_summary",
    () => createStaticResourceFromSummary((globalThis as any).__parityRegistry.getSummary(RESOURCE_ID)),
  ]);
  resourceFixture.tiles.forEach((t: any, i: number) => {
    out.push([`getFull().tiles[${i}]`, `tile:${t.tileid}`, () => full.tiles[i]]);
    out.push([`createStaticTile(tiles[${i}])`, `tile:${t.tileid}`, () => createStaticTile(t)]);
  });
  const resourceText = JSON.stringify(resourceFixture);
  // Against the registered graph (the model wrapper registers it).
  out.push(["tilesToTree", "tree", () => tilesToTree(resourceText)]);
  out.push(["cardsToTree", "tree:cards", () => cardsToTree(resourceText)]);
  out.push(["batchTilesToTrees", "trees:batch", () => batchTilesToTrees(`[${resourceText}]`, true)]);
  // Trees back to tiles (a tile namespace fixes the ids), and merging.
  const treeText = () => JSON.stringify(tilesToTree(resourceText));
  out.push([
    "treeToTiles",
    "tiles:tree",
    () => treeToTiles(treeText(), graph.graphid, null, null, false, true, false, null, TILE_NAMESPACE),
  ]);
  out.push([
    "batchTreesToTiles",
    "tiles:batch",
    () => batchTreesToTiles(`[${treeText()}]`, graph.graphid, null, false, true, false, false, null, false, TILE_NAMESPACE),
  ]);
  // Not strict, a value that can't be coerced is left out, with a warning.
  out.push([
    "batchTreesToTiles (not strict)",
    "tiles:batch:dropped",
    () => batchTreesToTiles(DROPPED_TREES, graph.graphid, null, false, false, false, false, null, false, TILE_NAMESPACE),
  ]);
  // Deterministic ids from fixed inputs, in the CSV fixtures' namespace.
  out.push([
    "rdm namespace ids",
    "ids",
    () => {
      const m: any = backend === "napi" ? getNapiModule() : wasm;
      m.setRdmNamespace(CSV_NAMESPACE);
      try {
        const collection = m.generateCollectionUuid("Name Types");
        const concept = m.generateConceptUuid(collection, "Preferred Name");
        return {
          collection,
          concept,
          labels: m.labelsToDeterministicString({ en: "Fort", ga: "Ráth" }),
          namespace: m.parseRdmNamespace(CSV_NAMESPACE),
          uuidV5: m.generateUuidV5("node", "g1", "name"),
          value: m.generateValueUuid(concept, "Preferred Name", "en"),
        };
      } finally {
        m.clearRdmNamespace();
      }
    },
  ]);
  // RDM cache lookups over collection.json, on a cache and the global cache.
  const rdm: any = backend === "napi" ? getNapiModule() : wasm;
  const collection = JSON.parse(read("collection.json"));
  const [CID, MONUMENT, FORT] = [
    "parity-collection",
    "c0000000-0000-4000-8000-000000000001",
    "c0000000-0000-4000-8000-000000000002",
  ];
  const rdmCache = () => {
    const cache = backend === "napi" ? new rdm.NapiRdmCache() : new rdm.WasmRdmCache();
    cache.addCollectionFromJson(CID, JSON.stringify(collection.concepts));
    return cache;
  };
  out.push([
    "RdmCache lookups",
    "rdm",
    () => {
      const cache = rdmCache();
      return {
        collectionIds: cache.getCollectionIds(),
        concept: cache.lookupConcept(CID, FORT),
        conceptIdForValue: cache.getConceptIdForValue(CID, "v0000000-0000-4000-8000-000000000004"),
        invalidValue: cache.validateValue(CID, "nope"),
        labelEn: cache.lookupLabel(CID, FORT, "en"),
        labelGa: cache.lookupLabel(CID, FORT, "ga"),
        labelMissing: cache.lookupLabel(CID, "nope", "en"),
        parent: cache.getParentId(CID, FORT),
        topParent: cache.getParentId(CID, MONUMENT),
        validValue: cache.validateValue(CID, "v0000000-0000-4000-8000-000000000003"),
        value: cache.lookupValue(CID, "v0000000-0000-4000-8000-000000000004"),
      };
    },
  ]);
  out.push([
    "global RDM cache",
    "rdm:global",
    () => {
      rdm.setGlobalRdmCache(rdmCache());
      try {
        // In call order; the golden's keys are sorted.
        const before = {
          collectionIds: rdm.globalRdmGetCollectionIds(),
          has: rdm.hasGlobalRdmCache(),
          hasCollection: rdm.globalRdmHasCollection(CID),
          label: rdm.globalRdmLookupLabel(CID, FORT, "ga"),
          parent: rdm.globalRdmGetParentId(CID, FORT),
        };
        const removed = rdm.removeFromGlobalRdmCache(CID);
        const removedAgain = rdm.removeFromGlobalRdmCache(CID);
        const { collectionIds, has, hasCollection, label, parent } = before;
        const hasCollectionAfter = rdm.globalRdmHasCollection(CID);
        return { collectionIds, has, hasCollection, hasCollectionAfter, label, parent, removed, removedAgain };
      } finally {
        rdm.clearGlobalRdmCache();
      }
    },
  ]);
  // Collection editing, on a cache and then the global cache, as core's. The
  // nested structures are parsed from text, keeping their key order.
  const [COLOURS, SKOS_ID] = ["c0c0c0c0-0000-4000-8000-000000000001", "c1c1c1c1-0000-4000-8000-000000000001"];
  const editedCache = () => {
    const cache = backend === "napi" ? new rdm.NapiRdmCache() : new rdm.WasmRdmCache();
    cache.addCollection({ id: COLOURS, name: "Colours", concepts: [] });
    const added = cache.updateCollection(COLOURS, ["Red", { en: "Green", ga: "Glas" }, " Red "]);
    const addedNested = cache.updateCollectionNested(
      COLOURS,
      JSON.parse('{"Zebra": {"Stripes": null, "Mane": null}, "Ant": null}'),
    );
    const red = cache.lookupByLabel(COLOURS, "red");
    const skosDropped = cache.loadCollectionJson(read("skos-collection.json"));
    return { cache, added, addedNested, red, skosDropped };
  };
  out.push([
    "SKOS collection JSON read",
    "skos:read",
    () => rdm.readSkosCollectionJson(read("skos-collection.json")),
  ]);
  out.push([
    "RdmCache editing",
    "rdm:editing",
    () => {
      const { cache, added, addedNested, red, skosDropped } = editedCache();
      return {
        added,
        addedNested,
        allByLabel: cache.lookupAllByLabel(COLOURS, "Red"),
        byLabel: cache.lookupByLabel(COLOURS, "glas"),
        collection: cache.getCollection(COLOURS),
        collectionIds: cache.getCollectionIds(),
        search: cache.searchAll("an", null),
        skos: cache.getCollection(SKOS_ID),
        skosDropped,
        validConcept: [cache.validateConcept(COLOURS, red.id), cache.validateConcept(COLOURS, "nope")],
      };
    },
  ]);
  out.push([
    "global RDM cache editing",
    "rdm:globalEditing",
    () => {
      const { cache, red } = editedCache();
      rdm.setGlobalRdmCache(cache);
      try {
        // In call order; the golden's keys are sorted.
        const updated = rdm.updateCollectionInGlobalRdmCache(COLOURS, ["Blue", "Red"]);
        const updatedNested = rdm.updateCollectionNestedInGlobalRdmCache(COLOURS, JSON.parse('{"Zebra": {"Hooves": null}}'));
        const value = rdm.globalRdmLookupValue(COLOURS, red.pref_label.en.id);
        const prefLabel = rdm.globalRdmConceptPrefLabel(COLOURS, red.id, "ga");
        const skosAdded = rdm.addToGlobalRdmCacheFromSkosJson(read("skos-collection.json"));
        const composed = rdm.composeCollectionsInGlobalRdmCache(
          "c2c2c2c2-0000-4000-8000-000000000001",
          [COLOURS, SKOS_ID],
          "Composed",
        );
        const composedFromCsv = rdm.composeCollectionsFromCsvInGlobalRdmCache(
          "target,sources,name\nc3c3c3c3-0000-4000-8000-000000000001,c2c2c2c2-0000-4000-8000-000000000001,Again\n",
        );
        const collectionIds = rdm.getGlobalRdmCache().getCollectionIds();
        return { collectionIds, composed, composedFromCsv, prefLabel, skosAdded, updated, updatedNested, value };
      } finally {
        rdm.clearGlobalRdmCache();
      }
    },
  ]);
  // A graph and its business data built from CSVs.
  const csv = (name: string) => read(`csv/${name}`);
  const csvGraph = () =>
    buildGraphFromModelCsvs(csv("graph.csv"), csv("nodes.csv"), csv("collections.csv"), CSV_NAMESPACE);
  out.push(["buildGraphFromModelCsvs", "csv:graph", csvGraph]);
  out.push([
    "validateModelCsvs",
    "csv:diagnostics",
    () => validateModelCsvs(csv("graph.csv"), csv("nodes.csv"), csv("collections.csv")),
  ]);
  // Graphs built from instructions, unstamped; then the CSV one registered and
  // read back through the registry, as core's.
  const native: any = backend === "napi" ? getNapiModule() : wasm;
  const fromCsv = () => native.buildGraphFromCsv(read("graph-instructions.csv"), { skip_publication: true });
  out.push(["buildGraphFromCsv", "graph:fromCsv", () => fromCsv().toJSON()]);
  out.push([
    "buildGraphFromInstructions",
    "graph:fromInstructions",
    () => native.buildGraphFromInstructions(read("graph-instructions.json")).toJSON(),
  ]);
  out.push([
    "graph registry",
    "graph:registry",
    () => {
      const id = native.registerGraph(JSON.stringify(fromCsv().toJSON()));
      const schema = native.getGraphSchema(id);
      native.overrideDescriptorTemplate(id, "name", "<Name>");
      return {
        exported: native.exportGraphs([id]),
        id,
        json: native.getGraphJson(id),
        registered: native.getRegisteredGraphIds().includes(id),
        schema,
      };
    },
  ]);
  out.push([
    "buildTreeFromTiles",
    "tree:fromTiles",
    () => native.buildTreeFromTiles(JSON.stringify(resourceFixture.tiles), RESOURCE_ID, graph.graphid),
  ]);
  // A tree's concept labels to tiles, each datatype resolving its own in the
  // node's collection (the global RDM cache's); then the tiles loaded back as
  // JSON and checked, clean and with person_type holding name_type's value.
  const conceptTiles = () => {
    const { graph: built, collections } = csvGraph();
    const graphId = native.registerGraph(JSON.stringify(built));
    native.clearGlobalRdmCache();
    native.addToGlobalRdmCacheFromSkosJson(JSON.stringify(collections));
    try {
      const tree = {
        resourceinstanceid: "0c0c0c0c-0000-4000-8000-000000000001",
        person_type: "Historical Figure",
        names: [{ name_value: "John Smith", name_type: "Preferred Name" }],
      };
      const tiles = treeToTiles(JSON.stringify(tree), graphId, null, null, false, true, false, null, TILE_NAMESPACE);
      const business = JSON.parse(JSON.stringify(tiles));
      const clean = native.validateConceptValues(JSON.stringify(business), graphId);
      const nodeId = (alias: string) => built.nodes.find((n: any) => n.alias === alias).nodeid;
      const [personType, nameType] = [nodeId("person_type"), nodeId("name_type")];
      const resourceTiles = business.business_data.resources[0].tiles;
      const nameValue = resourceTiles.find((t: any) => nameType in t.data).data[nameType];
      for (const t of resourceTiles) if (personType in t.data) t.data[personType] = nameValue;
      const wrong = native.validateConceptValues(JSON.stringify(business), graphId);
      return { tiles, validation: { clean, wrong } };
    } finally {
      native.clearGlobalRdmCache();
    }
  };
  out.push(["treeToTiles (concepts)", "tree:conceptTiles", () => conceptTiles().tiles]);
  // The value cache of a resource with concepts and related resources (the
  // fixture resource, held, and one not): populate_caches' and an instance
  // wrapper's (the ORM's getValueCache), one table, as core's.
  const cachedResource = () => {
    const { graph: built, collections } = csvGraph();
    const graphId = native.registerGraph(JSON.stringify(built));
    native.clearGlobalRdmCache();
    native.addToGlobalRdmCacheFromSkosJson(JSON.stringify(collections));
    try {
      const tree = {
        resourceinstanceid: "0c0c0c0c-0000-4000-8000-000000000002",
        person_type: "Historical Figure",
        occupations: ["Fictional Character", "Historical Figure"],
        related_place: [{ resourceId: "0b0b0b0b-0000-4000-8000-000000000001" }],
        related_people: [
          { resourceId: "0b0b0b0b-0000-4000-8000-000000000001" },
          { resourceId: "0d0d0d0d-0000-4000-8000-000000000009" },
        ],
      };
      const tiles = treeToTiles(JSON.stringify(tree), graphId, null, null, false, true, false, null, TILE_NAMESPACE);
      const resources = JSON.parse(JSON.stringify(tiles)).business_data.resources;
      const registry = createResourceRegistry();
      registry.mergeFromResourcesJson(`[${resourceText}]`, true, true);
      const populated = registry.populateCachesFromJson(JSON.stringify(resources), graphId, false, false, false);
      // The instance wrapper reads through the graph's model.
      new ResourceModelWrapper(
        createWKRM(GraphMeta.create({
          graphid: graphId,
          name: "Cached",
          slug: "cached",
          relatable_resource_model_ids: [],
          resource_2_resource_constraints: [],
        })),
        Graph.from(parseStaticGraph(JSON.stringify(built))),
        undefined,
        true,
      );
      const wrapper = createInstanceWrapperForModel(graphId, tree.resourceinstanceid);
      loadTiles(wrapper, resources[0].tiles);
      return { populated, value: wrapper.valueCache(registry, null).cache };
    } finally {
      native.clearGlobalRdmCache();
    }
  };
  out.push(["registry.populateCachesFromJson (value cache)", "cache:populated", () => cachedResource().populated]);
  out.push(["instanceWrapper.valueCache", "cache:value", () => cachedResource().value]);
  // The tree under a graph whose descriptors are a multicard function's.
  const multicardDescriptors = () => {
    const overlay = JSON.parse(read("multicard-function.json"));
    const multicard = { ...graphFixture, graphid: overlay.graphid, functions_x_graphs: overlay.functions_x_graphs };
    const id = native.registerGraph(JSON.stringify(multicard));
    const tree = JSON.stringify(tilesToTree(resourceText));
    const tiles = treeToTiles(tree, id, null, null, false, true, false, null, TILE_NAMESPACE);
    return JSON.parse(JSON.stringify(tiles)).business_data.resources[0].resourceinstance.descriptors;
  };
  out.push(["treeToTiles (multicard descriptors)", "descriptors:multicard", multicardDescriptors]);
  // In the languages the process asks for.
  out.push([
    "treeToTiles (multicard descriptors, en and ga)",
    "descriptors:multicard:languages",
    () => {
      setDescriptorLanguages(["en", "ga"]);
      try {
        return multicardDescriptors();
      } finally {
        setDescriptorLanguages(["en"]);
      }
    },
  ]);
  out.push(["validateConceptValues", "concepts:validation", () => conceptTiles().validation]);
  out.push([
    "buildAliasToCollectionMap",
    "labels:aliasMap",
    () => native.buildAliasToCollectionMap(JSON.stringify(csvGraph().graph)),
  ]);
  out.push([
    "findNeededCollections",
    "labels:neededCollections",
    () => {
      const tree = { person_type: "Historical Figure", names: [{ name_value: "John Smith", name_type: "Preferred Name" }] };
      const aliasMap = native.buildAliasToCollectionMap(JSON.stringify(csvGraph().graph));
      return native.findNeededCollections(JSON.stringify(tree), aliasMap);
    },
  ]);
  out.push([
    "collectionsForTree",
    "labels:neededCollections",
    () => {
      const tree = { person_type: "Historical Figure", names: [{ name_value: "John Smith", name_type: "Preferred Name" }] };
      const graphId = native.registerGraph(JSON.stringify(csvGraph().graph));
      return native.collectionsForTree(JSON.stringify(tree), graphId);
    },
  ]);
  out.push([
    "buildResourcesFromBusinessCsv",
    "csv:business_data",
    () => {
      const { graph: built, collections } = csvGraph();
      return buildResourcesFromBusinessCsv(csv("business.csv"), built, collections, "en", true, TILE_NAMESPACE);
    },
  ]);
  // A load that succeeds with warnings returns them.
  out.push([
    "buildResourcesFromBusinessCsv(warnings)",
    "csv:business_data:warnings",
    () => {
      const { graph: built, collections } = csvGraph();
      return buildResourcesFromBusinessCsv(csv("business-warnings.csv"), built, collections, "en", false, TILE_NAMESPACE);
    },
  ]);
  out.push([
    "buildPrebuildExport",
    "export:prebuild",
    () => buildPrebuildExport("http://localhost/", [graph.graphid]),
  ]);
  const layerText = JSON.stringify(layerFixture);
  out.push(["mergeResources", "merged", () => mergeResources(`[${resourceText},${layerText}]`)]);
  out.push([
    "batchMergeResources",
    "merged:batch",
    () => batchMergeResources(JSON.stringify([resourceText, layerText]), false, false),
  ]);
  // Read from files: NAPI's (WASM has no filesystem).
  if (backend === "napi") {
    out.push([
      "streamedMergeFromFiles",
      "merged:streamed",
      () =>
        getNapiModule().streamedMergeFromFiles(
          ["resource.json", "resource-layer.json"].map((name) => path.join(DIR, name)),
          1,
          false,
          false,
        ),
    ]);
  }
  // The factories: core builds each, on either backend.
  graphFixture.nodes.forEach((n: any) => out.push([`createStaticNode(${n.alias})`, `node:${n.alias}`, () => createStaticNode(n)]));
  graphFixture.nodegroups.forEach((g: any) =>
    out.push([`createStaticNodegroup(${g.nodegroupid})`, `nodegroup:${g.nodegroupid}`, () => createStaticNodegroup(g)]),
  );
  graphFixture.edges.forEach((e: any) => out.push([`createStaticEdge(${e.edgeid})`, `edge:${e.edgeid}`, () => createStaticEdge(e)]));
  graphFixture.cards.forEach((c: any) => out.push([`createStaticCard(${c.cardid})`, `card:${c.cardid}`, () => createStaticCard(c)]));
  graphFixture.cards_x_nodes_x_widgets.forEach((x: any) =>
    out.push([`createStaticCardsXNodesXWidgets(${x.id})`, `cxnxw:${x.id}`, () => createStaticCardsXNodesXWidgets(x)]),
  );
  out.push(["createStaticPublication", "publication", () => createStaticPublication(graphFixture.publication)]);
  // The wrappers, built by core from Arches' JSON or core's own.
  const summaryJson = () => JSON.parse(JSON.stringify((globalThis as any).__parityRegistry.getSummary(RESOURCE_ID)));
  out.push(["GraphMeta.create", "graph_meta", () => GraphMeta.create(graphFixture).toJSON()]);
  out.push(["ResourceSummary.create", "resource.summary", () => ResourceSummary.create(summaryJson()).toJSON()]);
  out.push([
    "ResourceMetadata.create",
    "resource.summary.metadata",
    () => ResourceMetadata.create(JSON.parse(JSON.stringify(
      summaryToMetadata((globalThis as any).__parityRegistry.getSummary(RESOURCE_ID)),
    ))).toJSON(),
  ]);
  out.push([
    "ResourceSummary.toMetadata",
    "resource.summary.metadata",
    () => ResourceSummary.create(summaryJson()).toMetadata().toJSON(),
  ]);
  out.push(["createStaticResource", "resource:constructed", () => createStaticResource(resourceFixture)]);
  out.push(["parseStaticResources", "business_data:resources", () => parseStaticResources(read("business-data.json"))]);
  out.push([
    "summariesFromBusinessDataJson",
    "business_data:summaries",
    () => summariesFromBusinessDataJson(read("business-data.json")),
  ]);
  out.push([
    "registry.populateCachesFromJson",
    "populate_caches",
    () => (globalThis as any).__parityRegistry.populateCachesFromJson(`[${resourceText}]`, graph.graphid, true, false, false),
  ]);
  out.push(["resolvePath", "resolve_path:part", () => createInstanceWrapperForModel(graph.graphid).resolvePath("part")]);
  out.push(["ResourceModelWrapper.asTree", "model:asTree", () => model.asTree()]);
  out.push([
    "renderMarkdownFragment",
    "markdown:fragments",
    () => JSON.parse(read("markdown-fragments.json")).map((input: any) => renderMarkdownFragment(input)),
  ]);
  {
    // A render tree with every leaf kind, against the registered graph, as
    // core's test: a template per kind, a leaf with its own url (it wins)
    // and a markup leaf.
    const options = {
      templates: {
        resource: { "*": "/resource/{id}" }, node: "/node/{alias}",
        concept: "/concept", domainValue: "/domain_value", geojson: "/geojson",
      },
      resourceId: "eeeeeeee-1111-2222-3333-444444444444",
    };
    out.push([
      "renderMarkdownTree",
      "render:markdown_tree",
      () => renderMarkdownTree(read("render-tree.json"), graph.graphid, options),
    ]);
    out.push([
      "renderFlatMarkdownTree",
      "render:flat_markdown_tree",
      () => renderMarkdownTree(read("render-tree.json"), graph.graphid, options, true),
    ]);
    out.push([
      "renderElementsTree",
      "render:elements_tree",
      () => renderElementsTree(read("render-tree.json"), graph.graphid, options),
    ]);
    // A resource's JSON with no model wrapper, as core's test.
    out.push([
      "renderResource",
      "render:resource",
      () => renderResource(read("resource.json"), graph.graphid, {}, createResourceRegistry()),
    ]);
    out.push([
      "renderResource",
      "render:resource_flat_markdown",
      () => renderResource(read("resource.json"), graph.graphid, {
        format: "flat_markdown", language: "ga", templates: { node: "/node/{alias}" },
      }, createResourceRegistry()),
    ]);
    out.push([
      "renderResource",
      "render:resource_elements",
      () => renderResource(read("resource.json"), graph.graphid, {
        format: "elements", language: "ga", elementPrefix: "her",
      }, createResourceRegistry()),
    ]);
    out.push([
      "resourceIdForKey",
      "resource:id_for_key",
      () => resourceIdForKey(graph.graphid, "ráth-mór"),
    ]);
    out.push([
      "resourceReference",
      "resource:reference",
      () => ["ga", "en"].map((language) =>
        resourceReference(JSON.parse(read("reference-entry.json")), language, createResourceRegistry())),
    ]);
  }
  out.push([
    "resourceLinks",
    "resource:links",
    () => {
      const graphId = native.registerGraph(read("links-graph.json"));
      return resourceLinks(read("links-resource.json"), graphId);
    },
  ]);
  out.push([
    "quantizeEdtf",
    "edtf:bounds",
    () => JSON.parse(read("edtf-values.json")).map((value: string) => quantizeEdtf(value)),
  ]);
  out.push([
    "instance wrapper toJson",
    "instance:toJson",
    () => {
      const w = createInstanceWrapperForModel(graph.graphid);
      w.loadTilesFromResource(
        parseStaticResources(JSON.stringify({ business_data: { resources: [resourceFixture] } }))[0],
      );
      return w.toJson();
    },
  ]);
  const nestedText = JSON.stringify(nestedResourceFixture);
  out.push(["tilesToTree (nested)", "nested:tree", () => tilesToTree(nestedText)]);
  out.push([
    "instance wrapper toJson (nested)",
    "nested:instance:toJson",
    () => {
      const w = createInstanceWrapperForModel(nestedGraph.graphid);
      w.loadTilesFromResource(
        parseStaticResources(JSON.stringify({ business_data: { resources: [nestedResourceFixture] } }))[0],
      );
      return w.toJson();
    },
  ]);
  out.push([
    "tilesToTree (Monument)",
    "monument:tree",
    () => monumentResources.map((r) => tilesToTree(JSON.stringify(r))),
  ]);
  out.push([
    "instance wrapper toJson (Monument's orphans)",
    "monument:instance:toJson",
    () => {
      const orphans = monumentResources[1];
      const w = createInstanceWrapperForModel(monumentGraph.graphid);
      w.loadTilesFromResource(
        parseStaticResources(JSON.stringify({ business_data: { resources: [orphans] } }))[0],
      );
      return w.toJson();
    },
  ]);
  // Arches' own test exports, by case: each resource's tree, and its
  // descriptors as a batch merge recomputes them.
  const upstream = (route: (data: string) => unknown) =>
    Object.fromEntries(
      UPSTREAM_CASES.map((name) => {
        const graph = JSON.parse(read(`../arches-upstream/${name}/graph.json`)).graph[0];
        native.registerGraph(JSON.stringify(graph));
        return [name, route(read(`../arches-upstream/${name}/business_data.json`))];
      }),
    );
  out.push([
    "tilesToTree (Arches' exports)",
    "upstream:tree",
    () =>
      upstream((data) =>
        JSON.parse(data).business_data.resources.map((r: any) => tilesToTree(JSON.stringify(r))),
      ),
  ]);
  out.push([
    "batchMergeResources descriptors (Arches' exports)",
    "upstream:descriptors",
    () =>
      upstream((data) =>
        batchMergeResources(JSON.stringify([data]), true, false).resources.map(
          (r: any) => r.resourceinstance.descriptors,
        ),
      ),
  ]);
  out.push([
    "populate maps",
    "populate:maps",
    () => {
      const w = createInstanceWrapperForModel(graph.graphid);
      w.loadTilesFromResource(
        parseStaticResources(JSON.stringify({ business_data: { resources: [resourceFixture] } }))[0],
      );
      const ids = [...new Set<string>(resourceFixture.tiles.map((t: any) => t.nodegroup_id))].sort();
      const result = w.populate(false, ids, graph.root.alias);
      return sortKeys({ allNodegroupsMap: result.allNodegroupsMap, allValuesMap: result.allValuesMap });
    },
  ]);
  out.push([
    "ResourceModelWrapper lookups",
    "model:lookups",
    () => {
      const nodes: any[] = graphFixture.nodes;
      const ids: string[] = model.getNodegroupIds();
      // Keyed as core's maps are (sorted); the lists keep the wrapper's order.
      return sortKeys({
        childNodeAliases: Object.fromEntries(nodes.map((n) => [n.nodeid, [...model.getChildNodes(n.nodeid).keys()]])),
        nodeIdFromAlias: Object.fromEntries(nodes.map((n) => [n.alias, model.getNodeIdFromAlias(n.alias)])),
        nodegroupIds: ids,
        nodegroupNames: Object.fromEntries(ids.map((id) => [id, model.getNodegroupName(id)])),
        rootNode: model.getRootNode().nodeId,
      });
    },
  ]);
  out.push([
    "ResourceModelWrapper permissions",
    "model:permissions",
    () => {
      // Deny by default, a grouping node's alias and the root, as core's; then
      // back to allow-all for the routes after.
      model.setDefaultAllowAllNodegroups(false);
      model.setPermittedNodegroups(new Map<string, any>([
        ["", true],
        ["part", { path: ".data.0a0a0a0a-0000-4000-8000-000000000022", allowed: ["b", "a"] }],
      ]));
      try {
        return sortKeys(Object.fromEntries(model.getPermittedNodegroups()));
      } finally {
        model.setPermittedNodegroups(new Map());
        model.setDefaultAllowAllNodegroups(true);
      }
    },
  ]);
  out.push([
    "registry.loadFromBusinessDataBytes",
    "business_data:refs",
    () => createResourceRegistry().loadFromBusinessDataBytes(fs.readFileSync(path.join(DIR, "business-data.json")), true, true),
  ]);
  out.push([
    "registry reads",
    "registry:reads",
    () => {
      const registry = createResourceRegistry();
      for (const file of ["business-data.json", "resource.json"]) {
        registry.loadFromBusinessDataBytes(fs.readFileSync(path.join(DIR, file)), true, true);
      }
      const PUBLIC = "0b0b0b0b-0000-4000-8000-000000000003";
      return {
        allFull: registry.getAllFull().map((r: any) => r.resourceinstance.resourceinstanceid).sort(),
        contains: [registry.contains(PUBLIC), registry.contains("nope")],
        filtered: registry.getFilteredTileValues(graph.graphid, "name", ["Fort"], "name", true, null),
        filteredPublic: registry.getFilteredTileValues(graph.graphid, "name", ["Fort"], "name", true, "public"),
        fullIdsForGraph: registry.getFullIdsForGraph(graph.graphid),
        graphId: registry.getGraphId(PUBLIC),
        isEmpty: registry.isEmpty,
        length: registry.length,
        memoryStats: registry.memoryStats(),
        valueIndex: registry.getValueToResourcesIndex(graph.graphid, "name", true),
      };
    },
  ]);
  out.push([
    "createStaticTile(empty)",
    "tile:empty",
    () => createStaticTile({ nodegroup_id: resourceFixture.tiles[0].nodegroup_id, resourceinstance_id: RESOURCE_ID, data: {} }),
  ]);
  out.push([
    "composeResourceLayers",
    "composed",
    () => composeResourceLayers([layerFixture, resourceFixture], graphFixture, [], false),
  ]);
  // A single-valued group under another, across three layers with their own
  // tile ids, as in output_parity_test.rs.
  out.push([
    "composeResourceLayers(nested single)",
    "composed:nestedSingle",
    () => composeResourceLayers(
      JSON.parse(read("nested-single-layers.json")),
      JSON.parse(read("nested-single-graph.json")).graph[0],
      [],
      false,
    ),
  ]);
  // Lifecycles: the base is Active and the layer copy Draft, so the composed
  // resource is a Conflict.
  const lifecycle = graphFixture.resource_instance_lifecycle;
  const composed = () => composeResourceLayers([layerFixture, resourceFixture], graphFixture, [], false).resource;
  out.push(["resourceLifecycleState", "lifecycle:state", () => resourceLifecycleState(resourceFixture, lifecycle)]);
  out.push(["resourceLifecycleState(composed)", "lifecycle:state:composed", () => resourceLifecycleState(composed(), lifecycle)]);
  out.push(["resourceLifecycleState(no lifecycle)", "lifecycle:state:none", () => resourceLifecycleState(resourceFixture, null)]);
  out.push([
    "transitionResourceLifecycle",
    "lifecycle:transition",
    () => transitionResourceLifecycle(resourceFixture, lifecycle, RETIRED),
  ]);
  out.push([
    "transitionResourceLifecycle(composed, non-strict)",
    "lifecycle:transition:resolve",
    () => transitionResourceLifecycle(composed(), lifecycle, ACTIVE, false),
  ]);
  // Realigning: `part_label` becomes a term by a decided map and `part` one
  // tile; a partial map leaves its value undecided.
  const requests = JSON.parse(read("realign-request.json"));
  const plan = (request: any) => native.planRealignment(parseStaticGraph(graphText), JSON.stringify(request));
  out.push(["planRealignment", "realign:plan", () => plan(requests.decided)]);
  out.push([
    "applyTileTransform",
    "realign:apply",
    () => native.applyTileTransform(resourceText, JSON.stringify(plan(requests.decided).transform)),
  ]);
  // A move: `name`'s group under a new `place` group (renumbered), and
  // `part_label`'s values into new `place` tiles
  out.push(["planRealignment(move)", "realign:move:plan", () => plan(requests.move).transform]);
  out.push([
    "applyTileTransform(move)",
    "realign:move:apply",
    () => native.applyTileTransform(resourceText, JSON.stringify(plan(requests.move).transform)),
  ]);
  out.push([
    "applyTileTransform(move, empty context)",
    "realign:move:apply",
    () => native.applyTileTransform(resourceText, JSON.stringify(plan(requests.move).transform), "[]"),
  ]);
  // A conversion: `part_label` to plain text, its English
  out.push(["planRealignment(convert)", "realign:convert:plan", () => plan(requests.convert).transform]);
  out.push([
    "applyTileTransform(convert)",
    "realign:convert:apply",
    () => native.applyTileTransform(resourceText, JSON.stringify(plan(requests.convert).transform)),
  ]);
  // A merge: `name` into the `part_label` list, as an entry of its own
  out.push(["planRealignment(merge)", "realign:merge:plan", () => plan(requests.merge).transform]);
  out.push([
    "applyTileTransform(merge)",
    "realign:merge:apply",
    () => native.applyTileTransform(resourceText, JSON.stringify(plan(requests.merge).transform)),
  ]);
  // Term lists in the same steps: Monument relabelled, Castle added, Fort
  // deleted and its values Castle's
  const concepts = () =>
    native.planRealignment(
      parseStaticGraph(graphText),
      JSON.stringify(requests.concepts),
      `[${read("collection.json")}]`,
    );
  out.push([
    "planRealignment(concepts)",
    "realign:concepts:plan",
    () => {
      const planned = concepts();
      return { collections: planned.collections, transform: planned.transform };
    },
  ]);
  out.push([
    "applyTileTransform(concepts)",
    "realign:concepts:apply",
    () => native.applyTileTransform(resourceText, JSON.stringify(concepts().transform)),
  ]);
  // The check for orphans: only the child under a tile that isn't there
  out.push(["orphanedTiles", "orphans", () => native.orphanedTiles(read("orphans.json"))]);
  // A proposed Map into collection.json: by English and Irish label, a list,
  // and a term nothing matches (the same literal as the Rust test's)
  const proposeValues = `["fort", {"ga": {"value": "Ráth", "direction": "ltr"}}, ["Monument", "Fort"], "Castle"]`;
  out.push([
    "proposeConceptMap",
    "realign:propose",
    () => native.proposeConceptMap(proposeValues, read("collection.json"), "en"),
  ]);
  out.push([
    "undecidedValues",
    "realign:undecided",
    () => native.undecidedValues(resourceText, JSON.stringify(plan(requests.partial).transform)),
  ]);
  // A node's identity: its definition and fingerprint, the id `AddNode`
  // gives an alias, and the id a graft gives a branch item.
  const definition = () => native.nodeDefinition(parseStaticGraph(graphText), "part_label");
  out.push(["nodeDefinition", "identity:definition", definition]);
  out.push([
    "nodeDefinition(missing)",
    "identity:definition:none",
    () => native.nodeDefinition(parseStaticGraph(graphText), "no_such_node"),
  ]);
  out.push([
    "nodeDefinitionFingerprint",
    "identity:fingerprint",
    () => native.nodeDefinitionFingerprint(JSON.stringify(definition())),
  ]);
  out.push(["addedNodeId", "identity:added", () => native.addedNodeId(graphFixture.graphid, "part_label")]);
  out.push([
    "graftedId",
    "identity:grafted",
    () =>
      native.graftedId(
        graphFixture.graphid,
        "card_x_node_x_widget",
        "0a0a0a0a-0000-4000-8000-000000000a22",
        "0a0a0a0a-0000-4000-8000-000000000a21",
        "copy",
      ),
  ]);
  return out;
}

/**
 * Routes whose fixture holds a float with no fraction (Arches writes a number
 * node's 63 as 63.0): core and Python keep the ".0", but JS has one number
 * type, so its 63.0 is 63. These are compared with the golden as JS reads
 * it; everything else in them is still byte for byte.
 */
const JS_NUMBERS = new Set(["upstream:tree"]);

describe(`output parity [${backend} backend]`, () => {
  test("every route gives core's JSON, byte for byte", () => {
    const wrong: string[] = [];
    for (const [route, label, get] of routes()) {
      let actual: string;
      try {
        actual = JSON.stringify(get());
      } catch (e) {
        actual = `threw ${e}`;
      }
      const expected = JS_NUMBERS.has(label) ? JSON.stringify(JSON.parse(golden[label])) : golden[label];
      if (actual !== expected) wrong.push(`${route} (${label}):\n  got      ${actual}\n  expected ${expected}`);
    }
    expect(wrong, wrong.join("\n")).toEqual([]);
  });

  test("routes returning a string give core's JSON, keys aside", () => {
    const w = createInstanceWrapperForModel(graph.graphid);
    w.loadTilesFromResource(
      parseStaticResources(JSON.stringify({ business_data: { resources: [resourceFixture] } }))[0],
    );
    const exported = JSON.parse(w.exportTilesJson());
    resourceFixture.tiles.forEach((t: any, i: number) => {
      expect(JSON.stringify(sortKeys(exported[i])), `exportTilesJson()[${i}]`).toBe(golden[`tile:${t.tileid}`]);
    });
  });

  test("a layer namespace that is no UUID is an error, and the backend still works", () => {
    const csvText = "ResourceID\nfort-1";
    expect(() => buildResourcesFromBusinessCsv(csvText, graphFixture, [], "en", true, "layer-a"))
      .toThrow(/'layer-a' is not a UUID/);
    // A panic would have left WASM unusable: the next call still works.
    expect(buildResourcesFromBusinessCsv(csvText, graphFixture, [], "en", true).business_data.resources)
      .toHaveLength(1);
  });

  test("a lifecycle transition is strict unless asked otherwise", () => {
    const lifecycle = graphFixture.resource_instance_lifecycle;
    const draft = { ...resourceFixture, resourceinstance: { ...resourceFixture.resourceinstance } };
    delete draft.resourceinstance.resource_instance_lifecycle_state_id; // initial: Draft
    expect(() => transitionResourceLifecycle(draft, lifecycle, RETIRED)).toThrow(/not permitted/);
    expect(transitionResourceLifecycle(draft, lifecycle, RETIRED, false).event.to).toBe(RETIRED);
  });

  test("a pseudo value's tile is core's JSON", () => {
    const w = createInstanceWrapperForModel(graph.graphid);
    w.loadTilesFromResource(
      parseStaticResources(JSON.stringify({ business_data: { resources: [resourceFixture] } }))[0],
    );
    const tile = w.getValuesAtPath("name").getValue(0).tile;
    expect(JSON.stringify(tile)).toBe(golden[`tile:${resourceFixture.tiles[0].tileid}`]);
  });

  test("no getter returns undefined, and a field's getter returns the field", () => {
    const wrong: string[] = [];
    for (const [route, label, get] of routes()) {
      let object: any;
      try {
        object = get();
      } catch {
        continue; // a missing route: the byte-for-byte test reports it
      }
      if (!object || typeof object !== "object") continue;
      const expected = JSON.parse(golden[label]);
      const kind = label.split(":")[0].replace(/^(resource|graph)\..*$/, "$1");
      const exceptions = GETTER_EXCEPTIONS[kind] ?? {};
      const getters = new Set<string>();
      for (let p = Object.getPrototypeOf(object); p && p !== Object.prototype; p = Object.getPrototypeOf(p)) {
        for (const [name, d] of Object.entries(Object.getOwnPropertyDescriptors(p))) if (d.get) getters.add(name);
      }
      for (const name of getters) {
        if (exceptions[name]) continue;
        let value: any;
        try {
          value = object[name];
        } catch (e) {
          wrong.push(`${route}.${name} threw ${e}`);
          continue;
        }
        if (value === undefined) {
          wrong.push(`${route}.${name} is undefined`);
          continue;
        }
        if (expected && typeof expected === "object" && !Array.isArray(expected) && name in expected) {
          const got = JSON.stringify(value);
          const want = JSON.stringify(expected[name]);
          if (got !== want) wrong.push(`${route}.${name}: got ${got}, field is ${want}`);
        }
      }
    }
    expect(wrong, wrong.join("\n")).toEqual([]);
  });
});
