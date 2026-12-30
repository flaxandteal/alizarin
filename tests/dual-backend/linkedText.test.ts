/**
 * The linked-text extension end to end, from tests/data/linked-text/fixture.json:
 * registered as its JS package does (its native handler and Derive function
 * over the C ABI on NAPI, its WASM build's on WASM), a resource converted from
 * a tree (its links checked against the node config's models), displayed (the
 * on-render function rendering each linked-text node into its string node,
 * with absolute and relative embeds, a subnode in a cardinality-n nodegroup
 * from its own tile), and its links cached as related resources. Python checks
 * the same in crates/alizarin-python/tests/test_linked_text.py, and Rust in
 * ext/linked-text/core/tests/render_test.rs.
 *
 * Runs under both:
 *   npx vitest run tests/dual-backend/linkedText.test.ts
 *   npx vitest run --config vitest.napi.config.js tests/dual-backend/linkedText.test.ts
 */
import { beforeAll, describe, expect, test } from "vitest";
import { createRequire } from "module";
import {
  applyGraphMutationsCreate,
  createInstanceWrapperForModel,
  createResourceRegistry,
  createWKRM,
  getBackend,
  getNapiModule,
  hasDeriveProvider,
  loadTiles,
  parseStaticResources,
  registerLayeredGraph,
  treeToTiles,
} from "../../js/backend";
import { viewModels } from "../../js/main";
import { wasmReady } from "../../js/_wasm";
import { ResourceModelWrapper } from "../../js/graphManager";
import type { ResourceInstanceWrapper } from "../../js/graphManager";
import { ResourceInstanceViewModel } from "../../js/viewModels/ResourceInstanceViewModel";
import { Graph, GraphMeta, Resource } from "../../js/static-types";
import { nodeConfigManager } from "../../js/nodeConfig";
import { staticStore } from "../../js/staticStore";
import FIXTURE from "../data/linked-text/fixture.json";
import * as wasm from "../../pkg/alizarin";
import { buildGraphFromModelCsvs } from "../../js/csvModelLoader";

const COMPUTE_TILES = "60000000-0000-0000-0000-000000000002";
const backend = getBackend();

beforeAll(async () => {
  // As @alizarin/linked-text does on import: on WASM, registered once core's
  // WASM is ready; on NAPI, what importing @alizarin/linked-text-napi does.
  const ext = await import("../../ext/linked-text/js/src/main");
  if (backend === "napi") {
    createRequire(import.meta.url)("../../ext/linked-text/napi/registration.js").register(getNapiModule());
  }
  await wasmReady;
  // Its WASM registration runs after core's is ready, once its own has loaded.
  await ext.ready;
});

/** The fixture's graph, with its on-render declarations, as plain data. */
function graphJson(): any {
  const raw = JSON.parse(JSON.stringify(applyGraphMutationsCreate(JSON.stringify(FIXTURE.mutations))));
  const nodegroup = (alias: string) => raw.nodes.find((n: any) => n.alias === alias).nodegroup_id;
  raw.functions_x_graphs = FIXTURE.functions.map((f: any) => ({
    id: f.id,
    function_id: COMPUTE_TILES,
    graph_id: raw.graphid,
    config: {
      provider: f.provider, mode: f.mode, member_of: "base",
      nodegroup: nodegroup(f.target),
      sources: f.sources.map(nodegroup),
      nodes: f.nodes,
    },
  }));
  return raw;
}

/** The same graph from mutations alone: its declarations `AddFunction`s by alias. */
function mutatedGraphJson(): any {
  const declarations = FIXTURE.functions.map((f: any) => ({
    AddFunction: {
      function_id: COMPUTE_TILES,
      config: {
        provider: f.provider, mode: f.mode, member_of: "base",
        nodegroup: f.target, sources: f.sources, nodes: f.nodes,
      },
    },
  }));
  const request = { ...FIXTURE.mutations, mutations: [...FIXTURE.mutations.mutations, ...declarations] };
  return JSON.parse(JSON.stringify(applyGraphMutationsCreate(JSON.stringify(request))));
}

/** The fixture's resource, through the ORM. */
async function documentResource(raw: any = graphJson(), tree: any = FIXTURE.tree): Promise<{ asset: any; graphId: string; resource: any }> {
  const graph = Graph.fromJson(JSON.stringify({ graph: [raw] }));
  nodeConfigManager.loadFromGraph(graph);
  const wkrm = createWKRM(GraphMeta.create({
    graphid: graph.graphId, name: "Document", slug: "document",
    relatable_resource_model_ids: [], resource_2_resource_constraints: [],
  }));
  class Document extends ResourceInstanceViewModel<any> {
    static _: ResourceInstanceWrapper<any> | null;
    static __: ResourceModelWrapper<any> | null;
  }
  const wrapper = new ResourceModelWrapper(wkrm, graph, Document, true);
  Document.prototype.__ = wrapper;
  const converted = JSON.parse(JSON.stringify(
    treeToTiles(JSON.stringify(tree), graph.graphId, null, null, false, true),
  ));
  const resource = converted.business_data.resources[0];
  const resources = parseStaticResources(JSON.stringify({
    business_data: { resources: [{ ...resource, tiles_loaded: true }] },
  }));
  // What the display names a related resource from.
  const related = parseStaticResources(JSON.stringify({ business_data: { resources: FIXTURE.related } }));
  staticStore.registry.mergeFromResources(related.map((r: any) => new Resource(r)), false, false);
  return {
    asset: await wrapper.fromStaticResource(new Resource(resources[0]), false, false),
    graphId: graph.graphId,
    resource,
  };
}

describe(`linked-text [${backend} backend]`, () => {
  test("its render function is registered", () => {
    expect(hasDeriveProvider("linked-text")).toBe(true);
  });

  test("a value reads through the ORM as a string", async () => {
    expect(viewModels.CUSTOM_DATATYPES.get("linked-text")).toBe("string");
    const { asset } = await documentResource();
    // A node with children is its own value (its children are under `_`).
    const description = await asset.description;
    expect(description).toBeInstanceOf(viewModels.StringViewModel);
    // Its source text, in each language, as a string node's.
    expect(description.toString()).toBe(FIXTURE.tree.description._.en);
    expect(description.lang("ga")).toBe(FIXTURE.tree.description._.ga);
  });

  test("display renders each linked-text node into its string node", async () => {
    const { asset } = await documentResource();
    const display = await asset.forDisplayJson(true, "en");
    const description = display.root.description;
    // The node itself shows its links as labels and its embeds as written.
    expect(description._).toBe(FIXTURE.expected.description_display);
    // Its children, in its tile and in child nodegroups, display as any do.
    expect(description.year).toBe(1613);
    expect(description.caption).toEqual(["Bishop's Gate", "Ferryquay Gate"]);
    // Absolute and relative embeds; an embed naming no node, or reaching
    // up rather than down, is left as written.
    expect(description.description_rendered).toBe(FIXTURE.expected.description_rendered.en);
  });

  test("a subnode in a cardinality-n nodegroup renders from its own entry", async () => {
    const { asset } = await documentResource();
    const display = await asset.forDisplayJson(true, "en");
    const notes = display.root.notes.map((n: any) => n.note_text.note_rendered);
    expect(notes).toEqual(FIXTURE.expected.note_rendered);
    expect(display.root.notes[0].note_text.note_sources).toEqual(["Raven 1622"]);
  });

  test("a graph from mutations alone declares each render function by alias", async () => {
    const raw = mutatedGraphJson();
    const derive = raw.functions_x_graphs.filter((f: any) => f.function_id === COMPUTE_TILES);
    // Stored as ids, as the hand-written graph has them.
    expect(derive.map((f: any) => [f.config.nodegroup, f.config.sources]))
      .toEqual(graphJson().functions_x_graphs.map((f: any) => [f.config.nodegroup, f.config.sources]));
    const { asset } = await documentResource(raw);
    const display = await asset.forDisplayJson(true, "en");
    expect(display.root.description.description_rendered).toBe(FIXTURE.expected.description_rendered.en);
    expect(display.root.notes.map((n: any) => n.note_text.note_rendered)).toEqual(FIXTURE.expected.note_rendered);
  });

  test("rendering is in the display's language", async () => {
    const { asset } = await documentResource();
    const display = await asset.forDisplayJson(true, "ga");
    expect(display.root.description.description_rendered).toBe(FIXTURE.expected.description_rendered.ga);
  });

  test("links are cached as related resources", async () => {
    const { graphId, resource } = await documentResource();
    const wrapper = createInstanceWrapperForModel(graphId, resource.resourceinstance.resourceinstanceid);
    loadTiles(wrapper, resource.tiles);
    const build = wrapper.valueCache(createResourceRegistry(), null);
    const graph = graphJson();
    for (const [alias, targets] of Object.entries(FIXTURE.expected.linked)) {
      const nodeId = graph.nodes.find((n: any) => n.alias === alias).nodeid;
      const found = build.unknownReferences
        .filter((r: any) => r.node_id === nodeId)
        .map((r: any) => r.referenced_id)
        .sort();
      expect(found).toEqual(Object.values(targets as Record<string, string>).sort());
    }
  });

  test("a layered graph runs its render function with every layer's sources", () => {
    // Its own id: the registries are process-wide.
    const base = graphJson();
    base.graphid = "d0c00000-0000-4000-8000-0000000000a1";
    const nodegroup = (alias: string) => base.nodes.find((n: any) => n.alias === alias).nodegroup_id;
    // An overlay declaring the description's function again, its text
    // embedding the title, so with the title as a source.
    const overlay = (change: (config: any) => void = () => {}) => {
      const layer = JSON.parse(JSON.stringify(base));
      layer.graphid = "d0c00000-0000-4000-8000-0000000000a2";
      const declaration = layer.functions_x_graphs.find((f: any) => f.id === "fxg-description");
      declaration.config.sources = [nodegroup("title")];
      change(declaration.config);
      layer.functions_x_graphs = [declaration];
      return layer;
    };
    // What a lazy resource fetches before rendering the description.
    const toFetch = (): string[] => {
      const model = ResourceModelWrapper.fromGraphId(base.graphid, true);
      const wrapper = createInstanceWrapperForModel(model.modelId, "d0c00000-0000-4000-8000-0000000000a3");
      wrapper.setLazy(true);
      return wrapper.nodegroupsToFetch(nodegroup("description_rendered"));
    };

    // A source under the description is every nodegroup under it in the
    // composed graph: a field an overlay adds there among them.
    const under = JSON.parse(JSON.stringify(base));
    under.functions_x_graphs.find((f: any) => f.id === "fxg-description").config.sources = [{ under: "description" }];
    const added = JSON.parse(JSON.stringify(under));
    added.graphid = "d0c00000-0000-4000-8000-0000000000a2";
    const gmNote = { ...added.nodes.find((n: any) => n.alias === "caption") };
    Object.assign(gmNote, {
      nodeid: "d0c00000-0000-4000-8000-0000000000c1", nodegroup_id: "d0c00000-0000-4000-8000-0000000000c1",
      alias: "gm_note", name: "GM note",
    });
    added.nodes.push(gmNote);
    added.nodegroups.push({
      ...added.nodegroups.find((ng: any) => ng.nodegroupid === nodegroup("caption")),
      nodegroupid: gmNote.nodeid, parentnodegroup_id: nodegroup("description"),
    });
    added.edges.push({
      ...added.edges.find((e: any) => e.rangenode_id === added.nodes.find((n: any) => n.alias === "caption").nodeid),
      edgeid: "d0c00000-0000-4000-8000-0000000000c2", rangenode_id: gmNote.nodeid,
    });
    added.functions_x_graphs = [];
    registerLayeredGraph(JSON.stringify(under), JSON.stringify([added]));
    expect(toFetch()).toEqual(expect.arrayContaining([nodegroup("description"), gmNote.nodeid]));
    expect(toFetch()).not.toContain(nodegroup("title"));

    registerLayeredGraph(JSON.stringify(base), JSON.stringify([overlay()]));
    expect(toFetch()).toEqual(expect.arrayContaining(
      [nodegroup("title"), nodegroup("description"), nodegroup("caption")],
    ));
    // The overlay toggled off: the base's own.
    registerLayeredGraph(JSON.stringify(base), "[]");
    expect(toFetch()).not.toContain(nodegroup("title"));
    // Declarations that disagree on more than their sources don't register.
    const disagreeing = overlay((config) => { config.nodes.source = "note_text"; });
    expect(() => registerLayeredGraph(JSON.stringify(base), JSON.stringify([disagreeing])))
      .toThrow(/fxg-description.*differ in `nodes`/);
  });

  test("sibling layers each add the models a text links to", () => {
    // Its own id: the registries are process-wide.
    const base = graphJson();
    base.graphid = "d0c00000-0000-4000-8000-0000000000a3";
    base.functions_x_graphs = [];
    // Each overlay re-describes the text node, mapping one more model.
    const overlay = (id: string, slug: string, graphId: string) => {
      const layer = JSON.parse(JSON.stringify(base));
      layer.graphid = id;
      layer.nodes.find((n: any) => n.alias === "description").config = { models: { [slug]: graphId } };
      return layer;
    };
    const person = overlay("d0c00000-0000-4000-8000-0000000000a4", "person", "9e750000-0000-4000-8000-000000000001");
    const ship = overlay("d0c00000-0000-4000-8000-0000000000a5", "ship", "5e190000-0000-4000-8000-000000000001");
    registerLayeredGraph(JSON.stringify(base), JSON.stringify([person, ship]));
    const model = ResourceModelWrapper.fromGraphId(base.graphid, true);
    const config = model.getNodeObjectsByAlias().get("description")!.config as any;
    expect(Object.keys(config.models).sort()).toEqual(["company", "person", "place", "ship"]);

    // Two layers mapping one model to different graphs don't register.
    const rival = overlay("d0c00000-0000-4000-8000-0000000000a6", "place", "9e750000-0000-4000-8000-000000000002");
    expect(() => registerLayeredGraph(JSON.stringify(base), JSON.stringify([rival]), false))
      .toThrow(/node description.*model 'place' to different graphs/);
  });

  test("a link to a model the node's config doesn't map fails conversion; a bare name is words", () => {
    const graphId = JSON.parse(JSON.stringify(applyGraphMutationsCreate(JSON.stringify(FIXTURE.mutations)))).graphid;
    const convert = (text: string) => treeToTiles(
      JSON.stringify({ resourceinstanceid: "d0c00000-0000-4000-8000-0000000000bb", description: text }),
      graphId, null, null, false, true,
    );
    // A bare name is kept as written: not a link.
    const bare = JSON.parse(JSON.stringify(convert("See [[Derry]] or [[Derry|the city]]")));
    expect(JSON.stringify(bare.business_data.resources[0].tiles)).toContain("See [[Derry]] or [[Derry|the city]]");
    expect(() => convert("See [[person/ann]]")).toThrow(/no model 'person'/);
  });

  test("a model CSV declares a linked-text node, its config a JSON column", () => {
    const crm = "http://www.cidoc-crm.org/cidoc-crm/";
    const config = JSON.stringify({ models: { place: "91ace000-0000-4000-8000-000000000001" } }).replace(/"/g, '""');
    const { graph } = buildGraphFromModelCsvs(
      `name,ontology_class,author,description,is_resource\nLetter,${crm}E31_Document,,,true`,
      "parent_alias,alias,name,datatype,cardinality,ontology_class,parent_property,config\n"
        + `,body,Body,linked-text,1,${crm}E33_Linguistic_Object,${crm}P3_has_note,"${config}"`,
      null,
      "https://example.org/linked-text",
    );
    const body = graph.nodes.find((n: any) => n.alias === "body");
    expect(body.datatype).toBe("linked-text");
    expect(body.config.models).toEqual({ place: "91ace000-0000-4000-8000-000000000001" });
    // The widget linked-text declares, core's text widget.
    expect(graph.cards_x_nodes_x_widgets.some((w: any) => w.node_id === body.nodeid)).toBe(true);

    // Its links are checked against that config.
    const native: any = backend === "napi" ? getNapiModule() : wasm;
    const graphId = native.registerGraph(JSON.stringify(graph));
    const convert = (text: string) => treeToTiles(
      JSON.stringify({ resourceinstanceid: "1e77e400-0000-4000-8000-000000000001", body: text }),
      graphId, null, null, false, true,
    );
    expect(() => convert("At [[place/culmore]]")).not.toThrow();
    expect(() => convert("To [[person/ann]]")).toThrow(/no model 'person'/);
  });

  test("a model CSV row of linked-text brings its rendered node and render function", async () => {
    const crm = "http://www.cidoc-crm.org/cidoc-crm/";
    const config = JSON.stringify({ models: { place: "91ace000-0000-4000-8000-000000000001" } }).replace(/"/g, '""');
    const row = (parent: string, alias: string, datatype: string, cardinality: string, extra = "") =>
      `${parent},${alias},${alias},${datatype},${cardinality},${crm}E33_Linguistic_Object,${crm}P3_has_note,${extra}`;
    const { graph } = buildGraphFromModelCsvs(
      `name,ontology_class,author,description,is_resource\nLetter,${crm}E31_Document,,,true`,
      ["parent_alias,alias,name,datatype,cardinality,ontology_class,parent_property,config",
        row("", "body", "linked-text", "1", `"${config}"`),
        row("body", "year", "number", "1"),
        row("body", "gate", "string", "n")].join("\n"),
      null,
      "https://example.org/linked-text",
    );
    // Transient: a display artifact, never searched, exported or written.
    const rendered = graph.nodes.find((n: any) => n.alias === "@body");
    expect(rendered.datatype).toBe("string");
    expect([rendered.issearchable, rendered.exportable]).toEqual([false, false]);
    expect(graph.functions_x_graphs.filter((f: any) => f.function_id === COMPUTE_TILES)).toHaveLength(1);

    const tree = {
      resourceinstanceid: "1e77e400-0000-4000-8000-000000000002",
      body: { _: { en: "Walled in {{#.year}} around [[place/derry|Derry]] by [[The Irish Society]]; gates: {{#.gate}}" }, year: 1613, gate: ["Bishop's", "Ferryquay"] },
    };
    const { asset, graphId } = await documentResource(graph, tree);
    const display = await asset.forDisplayJson(true, "en");
    expect(display.root.body["@body"]).toBe("Walled in 1613 around Derry by The Irish Society; gates: Bishop's, Ferryquay");

    // Not in the data, not a field of the ORM's, and not written.
    expect((await asset.forJson(true)).root.body).not.toHaveProperty("@body");
    const body = graph.nodes.find((n: any) => n.alias === "body");
    expect(asset.$.model.getChildNodeAliases(body.nodeid)).toEqual(["gate", "year"]);
    const written = { ...tree, body: { ...tree.body, "@body": { en: "Written" } } };
    expect(() => treeToTiles(JSON.stringify(written), graphId, null, null, false, true))
      .toThrow(/@body is transient/);
    // Nor can a model CSV give an `@` alias of its own.
    expect(() => buildGraphFromModelCsvs(
      `name,ontology_class,author,description,is_resource\nLetter,${crm}E31_Document,,,true`,
      ["parent_alias,alias,name,datatype,cardinality,ontology_class,parent_property,config",
        row("", "@note", "string", "1")].join("\n"),
      null,
      "https://example.org/linked-text",
    )).toThrow(/only a generated node is/);
  });
});
