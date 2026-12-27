/**
 * clm's `reference` and filelist's `file-list` through the ORM, on the
 * extensions' current builds: each registers as its JS package does (the
 * package's own code on WASM; the native handler pointer on NAPI, as
 * @alizarin/*-napi's register.js does), then a resource's values are read and
 * rendered for display by core through the registered handlers. Both backends
 * must give the same values. Python checks the same in
 * crates/alizarin-python/tests/test_extensions.py.
 *
 * Runs under both:
 *   npx vitest run
 *   npx vitest run --config vitest.napi.config.js
 */
import { beforeAll, describe, expect, test } from "vitest";
import { createRequire } from "module";
import {
  parseStaticGraph,
  parseStaticResources,
  createWKRM,
  getBackend,
  getNapiModule,
  hasDeriveProvider,
  tilesToTree,
  treeToTiles,
} from '../../js/backend';
import * as wasm from '../../pkg/alizarin';
import REGISTRATIONS from '../data/extension-registrations.json';
import { ResourceModelWrapper, GraphMutator } from '../../js/graphManager';
import type { ResourceInstanceWrapper } from '../../js/graphManager';
import { ResourceInstanceViewModel } from '../../js/viewModels/ResourceInstanceViewModel';
import { Graph, GraphMeta, Resource, StaticCollection, StaticConcept } from '../../js/static-types';
import { RDM } from '../../js/rdm';
import { nodeConfigManager } from '../../js/nodeConfig';

/** Every extension with handlers (scripts/guards/extension_matrix.py checks this against ext/). */
const EXTENSIONS = Object.keys(REGISTRATIONS).filter((name) => !name.startsWith("_"));
/** Each extension's JS package entry, by path. */
const PACKAGES = import.meta.glob("../../ext/*/js/src/main.ts");

const CRM = "http://www.cidoc-crm.org/cidoc-crm/";
const RESOURCE_ID = "eeeeeeee-1111-2222-3333-444444444444";
const LIST_ID = "2730d609-3a8d-49dc-bf51-6ac34e80294a";

/** clm's fixture reference (ext/clm/js/tests/data). */
const REFERENCE = [{
  labels: [{
    id: "0ea39e2e-6663-467c-8707-ab492896d23e", language_id: "en",
    list_item_id: "6672d187-dfc3-4424-8c63-7a3b377b4159", value: "Item 1>1", valuetype_id: "prefLabel",
  }],
  list_id: LIST_ID,
  uri: "http://localhost:8000/plugins/controlled-list-manager/item/6672d187-dfc3-4424-8c63-7a3b377b4159",
}];
const FILES = [
  { name: "file1.pdf", url: "/files/1", file_id: "id-1", type: "application/pdf" },
  { name: "file2.jpg", url: "/files/2", file_id: "id-2", type: "image/jpeg" },
];

beforeAll(async () => {
  // Each package registers its WASM handler and view models on import, and
  // its `ready` resolves once they are registered.
  const readies: Promise<void>[] = [];
  for (const ext of EXTENSIONS) {
    const load = PACKAGES[`../../ext/${ext}/js/src/main.ts`];
    if (!load) {
      throw new Error(`${ext} has no JS package (ext/${ext}/js/src/main.ts)`);
    }
    const mod: any = await load();
    if (!(mod.ready instanceof Promise)) {
      throw new Error(`${ext}'s JS package exports no \`ready\` promise`);
    }
    readies.push(mod.ready);
  }
  await Promise.all(readies);
  if (getBackend() === 'napi') {
    // What importing each @alizarin/*-napi does, against this host.
    const require = createRequire(import.meta.url);
    for (const ext of EXTENSIONS) {
      require(`../../ext/${ext}/napi/registration.js`).register(getNapiModule());
    }
  }
});

/** The record's graph (see `record`), as plain data. */
function recordGraphJson(): any {
  const mutator = new GraphMutator(Graph.new({ name: "Record", rootAlias: "record", isResource: true, author: "Test" }));
  const add = (mutator as any)._addGenericNode.bind(mutator);
  add(null, "attachments", "Attachments", "1", "string", `${CRM}E31_Document`, `${CRM}P70i_is_documented_in`);
  add(null, "kind", "Kind", "1", "string", `${CRM}E55_Type`, `${CRM}P2_has_type`);
  const raw = JSON.parse(JSON.stringify(mutator.apply()));
  const node = (alias: string) => raw.nodes.find((n: any) => n.alias === alias);
  node("attachments").datatype = "file-list";
  node("kind").datatype = "reference";
  node("kind").config = { controlledList: LIST_ID, multiValue: true };
  return raw;
}

/** A record with a file-list and a reference node, and a value in each. */
async function record(kind: unknown = REFERENCE): Promise<any> {
  const mutator = new GraphMutator(Graph.new({ name: "Record", rootAlias: "record", isResource: true, author: "Test" }));
  const add = (mutator as any)._addGenericNode.bind(mutator);
  // Added as strings, then given their datatypes, as the Python test does
  // (file-list declares no widget, so GraphMutator couldn't add it directly).
  add(null, "attachments", "Attachments", "1", "string", `${CRM}E31_Document`, `${CRM}P70i_is_documented_in`);
  add(null, "kind", "Kind", "1", "string", `${CRM}E55_Type`, `${CRM}P2_has_type`);
  const raw = JSON.parse(JSON.stringify(mutator.apply()));
  const node = (alias: string) => raw.nodes.find((n: any) => n.alias === alias);
  node("attachments").datatype = "file-list";
  node("kind").datatype = "reference";
  node("kind").config = { controlledList: LIST_ID, multiValue: true };
  const graph = Graph.fromJson(JSON.stringify({ graph: [raw] }));
  // As loadGraph does: view models read node configs (a reference's
  // multiValue) from here.
  nodeConfigManager.loadFromGraph(graph);
  const wkrm = createWKRM(GraphMeta.create({
    graphid: graph.graphId, name: "Record", slug: "record",
    relatable_resource_model_ids: [], resource_2_resource_constraints: [],
  }));
  class Record extends ResourceInstanceViewModel<any> {
    static _: ResourceInstanceWrapper<any> | null;
    static __: ResourceModelWrapper<any> | null;
  }
  const wrapper = new ResourceModelWrapper(wkrm, graph, Record, true);
  Record.prototype.__ = wrapper;
  const tile = (alias: string, value: unknown) => ({
    tileid: `${alias}-tile`, nodegroup_id: node(alias).nodegroup_id, resourceinstance_id: RESOURCE_ID,
    parenttile_id: null, data: { [node(alias).nodeid]: value }, sortorder: 0, provisionaledits: null,
  });
  const resources = parseStaticResources(JSON.stringify({
    business_data: {
      resources: [{
        resourceinstance: {
          descriptors: { name: "Record", description: "", map_popup: "", slug: "record" },
          graph_id: graph.graphId, legacyid: null, name: "Record", resourceinstanceid: RESOURCE_ID,
        },
        tiles: [tile("attachments", FILES), tile("kind", kind)],
        tiles_loaded: true,
      }],
    },
  }));
  return wrapper.fromStaticResource(new Resource(resources[0]), false, false);
}

describe(`extensions through the ORM [${getBackend()} backend]`, () => {
  test("both handlers are registered with the backend", () => {
    const native: any = getBackend() === 'napi' ? getNapiModule() : wasm;
    expect(native.hasExtensionHandler("reference")).toBe(true);
    expect(native.hasExtensionHandler("file-list")).toBe(true);
  });

  test.each(EXTENSIONS)(
    "importing %s registers what it does on every binding",
    (extension) => {
      // The same fixture crates/alizarin-python/tests/test_extensions.py reads.
      const expected = REGISTRATIONS[extension];
      const native: any = getBackend() === 'napi' ? getNapiModule() : wasm;
      const handlers: string[] = native.getRegisteredExtensionHandlers();
      const mutations: string[] = native.getRegisteredExtensionMutations();
      expect(expected.handlers.filter((h: string) => !handlers.includes(h))).toEqual([]);
      expect(expected.mutations.filter((m: string) => !mutations.includes(m))).toEqual([]);
      expect(expected.derive.filter((d: string) => !hasDeriveProvider(d))).toEqual([]);
    },
  );

  test("values read through the ORM", async () => {
    const asset = await record();
    const files = await asset.attachments;
    expect(files).toHaveLength(2);
    // Item by item: how a list view model stringifies differs per binding
    // (PARITY-RESEARCH.md, G-6).
    expect([...(await asset.kind)].map(String)).toEqual(["Item 1>1"]);
  });

  test("a list datatype's value converts tiles to tree and back as one value", async () => {
    // As arches-controlled-lists and Arches store them: several references, or
    // several files, are one tile value (an array), not one value each. The
    // extension's declarations make each a list datatype (core's tree-to-tiles
    // reads that); before they did, WASM and NAPI split the array.
    const second = structuredClone(REFERENCE[0]);
    second.labels[0].list_item_id = "7772d187-dfc3-4424-8c63-7a3b377b4159";
    second.labels[0].value = "Item 1>2";
    const asset = await record([REFERENCE[0], second]);
    const graph = asset.__.graph;
    const resource = {
      resourceinstance: { graph_id: graph.graphId, resourceinstanceid: RESOURCE_ID, name: "Record" },
      tiles: asset.$.resource.tiles.map((t: any) => (t.toJSON ? t.toJSON() : t)),
    };
    const tree = tilesToTree(JSON.stringify(resource));
    // References go in as clm takes them (list item ids; the native handlers
    // refuse pre-formed reference objects as input).
    tree.kind = [REFERENCE[0].labels[0].list_item_id, second.labels[0].list_item_id];
    const tiles = treeToTiles(JSON.stringify(tree), graph.graphId).business_data.resources[0].tiles;
    const kind = asset.__.getNodeObjectsByAlias().get("kind");
    const files = asset.__.getNodeObjectsByAlias().get("attachments");
    const valuesOf = (node: any) => tiles.filter((t: any) => node.nodeId in t.data).map((t: any) => t.data[node.nodeId]);
    expect(valuesOf(kind).map((v: any) => v.length)).toEqual([2]);
    expect(valuesOf(files).map((v: any) => v.length)).toEqual([2]);
  });

  test("a reference label becomes Arches' reference, from a CSV and from a tree, on every binding", async () => {
    // The list in the global RDM cache: clm's handler resolves its markers
    // against it, through the host, as core resolves a concept.
    const native: any = getBackend() === 'napi' ? getNapiModule() : wasm;
    const item = REFERENCE[0].labels[0];
    native.clearGlobalRdmCache();
    native.addCollectionToGlobalRdmCache({
      id: LIST_ID, name: "List",
      concepts: [{ id: item.list_item_id, prefLabels: { en: { id: item.id, value: item.value } } }],
    });
    try {
      const graphJson = recordGraphJson();
      const kindNode = graphJson.nodes.find((n: any) => n.alias === "kind");
      const references = (resource: any) => resource.tiles.find((t: any) => kindNode.nodeid in t.data).data[kindNode.nodeid];
      const expected = [expect.objectContaining({
        list_id: LIST_ID,
        labels: [expect.objectContaining({ list_item_id: item.list_item_id, value: item.value })],
      })];

      const { buildResourcesFromBusinessCsv } = await import('../../js/csvModelLoader');
      const fromCsv = buildResourcesFromBusinessCsv(`ResourceID,kind\nr1,${item.value}\n`, graphJson, [], "en", true);
      expect(references(fromCsv.business_data.resources[0])).toEqual(expected);

      const graphId = native.registerGraph(JSON.stringify(graphJson));
      const tree = { resourceinstanceid: RESOURCE_ID, kind: [item.value] };
      const fromTree = treeToTiles(JSON.stringify(tree), graphId).business_data.resources[0];
      expect(references(fromTree)).toEqual(expected);

      // A bare list item id resolves in the node's collection, given its
      // config; without one it can't know where to look (G-15)
      const bare = [item.list_item_id];
      expect(native.extensionResolveMarkers("reference", bare, "en", kindNode.config)).toEqual(expected);
      expect(native.extensionResolveMarkers("reference", bare, "en")).toEqual(bare);
    } finally {
      native.clearGlobalRdmCache();
    }
  });

  test("clm refuses a pre-formed reference object as tree input on every binding", async () => {
    // WASM's handler had no coerce, so took one as it was; the native
    // handlers refused it. All three now coerce through alizarin_clm_core.
    const asset = await record();
    const graph = asset.__.graph;
    const tree = { kind: [REFERENCE[0]] };
    expect(() => treeToTiles(JSON.stringify(tree), graph.graphId)).toThrow(
      /Pre-formed reference objects are not valid input/,
    );
  });

  test("a handler is reached directly through the extension functions on every binding", () => {
    const native: any = getBackend() === 'napi' ? getNapiModule() : wasm;
    expect(native.hasDisplayRenderer("reference")).toBe(true);
    expect(native.hasDisplayRenderer("no-such-datatype")).toBe(false);
    expect(native.extensionRenderDisplay("reference", REFERENCE, "en")).toBe("Item 1>1");
    // An id nothing resolves shows as the id, as in clm's in-process handler (G-15)
    const unresolved = [{ uuid: "550e8400-e29b-41d4-a716-446655440000", __needs_rdm_lookup: true }];
    expect(native.extensionRenderDisplay("reference", unresolved, "en")).toBe("550e8400-e29b-41d4-a716-446655440000");
    expect(native.extensionRenderDisplay("no-such-datatype", REFERENCE, "en")).toBeNull();
    expect(native.extensionCoerce("no-such-datatype", "x", null)).toBeNull();
    expect(() => native.extensionCoerce("reference", REFERENCE[0], null)).toThrow(
      /Pre-formed reference objects are not valid input/,
    );
    // Nothing to resolve: the tile data comes back as it went in.
    expect(native.extensionResolveMarkers("reference", REFERENCE, "en")).toEqual(REFERENCE);
    expect(native.unregisterExtensionHandler("no-such-datatype")).toBe(false);
  });

  test("the extensions' declarations are core's registries on every binding", () => {
    const native: any = getBackend() === 'napi' ? getNapiModule() : wasm;
    for (const [extension, expected] of Object.entries(REGISTRATIONS)) {
      if (extension.startsWith("_")) continue;
      const declared: any = expected;
      expect(declared.lists.filter((d: string) => !native.isListDatatype(d))).toEqual([]);
      for (const [datatype, widget] of Object.entries(declared.widgets)) {
        expect(native.getWidgetForDatatype(datatype)).toBe(widget);
      }
    }
  });

  test("core renders both for display through their handlers", async () => {
    const asset = await record();
    const display = await asset.forDisplayJson(true, "en");
    // A multi-value reference displays as a list (clm's displayAsList).
    expect(display.root).toEqual({ attachments: "file1.pdf, file2.jpg", kind: ["Item 1>1"] });
  });

  test("an unresolved reference displays as on every binding", async () => {
    // A value not yet resolved against its list (the concept wasn't in the RDM
    // cache at conversion): clm renders a label marker by its label, as
    // Python does (crates/alizarin-python/tests/test_extensions.py).
    // eslint-disable-next-line @typescript-eslint/naming-convention -- core's marker key
    const marker = { __needs_rdm_label_lookup: true, label: "Bowl", controlledList: LIST_ID };
    const asset = await record([marker]);
    const display = await asset.forDisplayJson(true, "en");
    expect(display.root.kind).toEqual(["Bowl"]);
  });

  test("a reference's URI is built on the base URI set through @alizarin/clm", async () => {
    // A concept with no stored URI, looked up from a bare id: its URI is built,
    // on the base set here, by clm's Rust (as Python's set_clm_base_uri sets it).
    const clm: any = await import('../../ext/clm/js/src/main');
    const collection = StaticCollection.fromConceptScheme({
      collectionid: LIST_ID, name: "Kinds",
      conceptScheme: StaticConcept.fromValue(null, "Kinds", ["Bowl"]),
    });
    RDM.addCollection(collection);
    const bowl = Object.keys((collection as any).__allConcepts).find(
      (id) => (collection as any).__allConcepts[id].prefLabels?.en?.value === "Bowl",
    )!;
    clm.setClmBaseUri("https://lists.example.org/item/");
    try {
      expect(clm.getClmBaseUri()).toBe("https://lists.example.org/item/");
      const asset = await record([bowl]);
      const [kind] = [...(await asset.kind)];
      expect((await kind.getValue()).uri).toBe(`https://lists.example.org/item/${bowl}`);
    } finally {
      clm.clearClmBaseUri();
    }
    // What keeps it for core's marker resolution: on NAPI the native ext (which
    // @alizarin/clm forwards to once it has loaded it), on WASM clm's WASM build.
    const holder = getBackend() === 'napi'
      ? createRequire(import.meta.url)('../../ext/clm/napi/registration.js').binding
      : clm;
    holder.setClmBaseUri("https://lists.example.org/item/");
    expect(holder.getClmBaseUri()).toBe("https://lists.example.org/item/");
    holder.clearClmBaseUri();
    expect(holder.getClmBaseUri()).toBeNull();
  });

  test("clm's mutation points a reference node at another list", () => {
    // Registered by importing the package: from clm's WASM build on WASM, its
    // native handler on NAPI; the same Rust either way.
    const native: any = getBackend() === 'napi' ? getNapiModule() : wasm;
    expect(native.hasExtensionMutation("clm.reference_change_collection")).toBe(true);
    const graph = parseStaticGraph(JSON.stringify({ graph: [recordGraphJson()] }));
    // eslint-disable-next-line @typescript-eslint/naming-convention -- core's mutation variant
    const request = { mutations: [{ Extension: {
      name: "clm.reference_change_collection",
      params: { subject: "kind", object: "new-list" },
      conformance: "AlwaysConformant",
    } }], options: {} };
    const mutated = JSON.parse(JSON.stringify(native.applyMutationsWithExtensions(graph, JSON.stringify(request))));
    const kind = mutated.nodes.find((n: any) => n.alias === "kind");
    expect(kind.config).toEqual({ controlledList: "new-list", multiValue: true });

    // Strict, a list no store holds is refused: the mutator checks it through
    // clm's collection_id, as it checks a concept node's (realign item 4)
    const strict = { ...request, options: { strict_ontology: true } };
    expect(() => native.applyMutationsWithExtensions(graph, JSON.stringify(strict))).toThrow(/new-list/);
  });

  test("a realignment rewrites the references a list change touches, through clm, on every binding", () => {
    // A reference keeps a copy of its item's labels, so relabelling the item
    // needs RefreshLabels, and deleting it a Map or Drop; clm's
    // rewrite_concepts does the rewrite (the same Rust on every binding). As
    // crates/alizarin-python/tests/test_extensions.py.
    const native: any = getBackend() === 'napi' ? getNapiModule() : wasm;
    const item = REFERENCE[0].labels[0].list_item_id;
    const other = "6672d187-dfc3-4424-8c63-7a3b377b4160";
    const concept = (id: string, valueId: string, label: string) => ({
      id, uri: `http://example.org/item/${id}`, prefLabels: { en: { id: valueId, value: label } },
    });
    const collections = JSON.stringify([{ id: LIST_ID, name: "Kinds", concepts: [
      concept(item, REFERENCE[0].labels[0].id, "Item 1>1"),
      concept(other, "0ea39e2e-6663-467c-8707-ab492896d240", "Item 2"),
    ] }]);
    const graph = recordGraphJson();
    const kindNode = graph.nodes.find((n: any) => n.alias === "kind");
    const kind = kindNode.nodeid;
    const plan = (mutation: any, data: any) => native.planRealignment(
      parseStaticGraph(JSON.stringify({ graph: [graph] })),
      JSON.stringify({ steps: [{ Collection: { mutation, data } }] }),
      collections,
    );
    const resource = JSON.stringify({
      resourceinstance: {
        descriptors: { name: "Record", description: "", map_popup: "", slug: "record" },
        graph_id: graph.graphid, legacyid: null, name: "Record", resourceinstanceid: RESOURCE_ID,
      },
      tiles: [{
        tileid: "kind-tile", nodegroup_id: kindNode.nodegroup_id, resourceinstance_id: RESOURCE_ID, parenttile_id: null,
        data: { [kind]: REFERENCE }, sortorder: 0, provisionaledits: null,
      }],
    });
    const apply = (planned: any) => {
      const out = JSON.parse(JSON.stringify(native.applyTileTransform(resource, JSON.stringify(planned.transform))));
      return [out.resource.tiles[0].data[kind], out.report.rules[0]];
    };

    // eslint-disable-next-line @typescript-eslint/naming-convention -- core's mutation variant
    const relabel = { RelabelConcept: { collection: LIST_ID, concept: item, labels: { en: "Item one" } } };
    expect(() => plan(relabel, null)).toThrow(/RefreshLabels/);
    // eslint-disable-next-line @typescript-eslint/naming-convention -- core's rule variant
    const [relabelled, refreshed] = apply(plan(relabel, { RefreshLabels: {} }));
    expect(relabelled[0].labels.map((l: any) => [l.id, l.value])).toEqual([[REFERENCE[0].labels[0].id, "Item one"]]);
    expect(refreshed.values_rewritten).toBe(1);

    // eslint-disable-next-line @typescript-eslint/naming-convention -- core's mutation variant
    const remove = { DeleteConcept: { collection: LIST_ID, concept: item } };
    expect(() => plan(remove, null)).toThrow(/Map or Drop/);
    // eslint-disable-next-line @typescript-eslint/naming-convention -- core's rule variant
    const [mapped] = apply(plan(remove, { Map: { to: other } }));
    expect(mapped.map((r: any) => [r.labels[0].list_item_id, r.labels[0].value, r.list_id]))
      .toEqual([[other, "Item 2", LIST_ID]]);
    // eslint-disable-next-line @typescript-eslint/naming-convention -- core's rule variant
    const [dropped, report] = apply(plan(remove, { Drop: {} }));
    expect(dropped).toBeNull();
    expect(report.values_dropped).toBe(1);
  });

  test("an edit is coerced by the handler before it is stored", async () => {
    const asset = await record();
    asset.attachments = [FILES[1]];
    const delta = asset.$commit();
    expect(delta.upserted.map((t: any) => Object.values(t.data)[0])).toEqual([[{
      accepted: false, content: null, file_id: "id-2", index: 0, last_modified: null, name: "file2.jpg",
      path: null, renderer: null, selected: false, size: null, status: null, type: "image/jpeg", url: "/files/2",
    }]]);
  });
});
