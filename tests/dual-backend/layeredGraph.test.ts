/**
 * A graph registered in layers (graphManager.registerLayeredGraph): a base
 * and an overlay under the base's id, read through one model with every
 * layer's nodes and node configs, and re-registered to toggle the overlay.
 * Python checks the same in crates/alizarin-python/tests/test_layered_graph.py,
 * and core in crates/alizarin-core/tests/layered_registration_test.rs.
 *
 * Runs under both:
 *   npx vitest run tests/dual-backend/layeredGraph.test.ts
 *   npx vitest run --config vitest.napi.config.js tests/dual-backend/layeredGraph.test.ts
 */
import { beforeAll, describe, expect, test } from "vitest";
import { applyGraphMutationsCreate, getBackend, getGraphMeta, layeredGraphWarnings, parseStaticResources, registeredModelCount } from "../../js/backend";
import { wasmReady } from "../../js/_wasm";
import { GraphManager, ResourceModelWrapper } from "../../js/graphManager";
import { Graph, Resource } from "../../js/static-types";
import { archesClient } from "../../js/client";
import { nodeConfigManager, StaticNodeConfigBoolean } from "../../js/nodeConfig";

const GRAPH_ID = "c0f10000-0000-4000-8000-0000000000aa";
const RESOURCE_ID = "c0f10000-0000-4000-8000-0000000000bb";
const backend = getBackend();

beforeAll(async () => {
  await wasmReady;
});

/** The model as core's mutations build it: `recipe` -> `title`, and with
 *  the layer, `timed` (a boolean) too. */
function model(withLayer: boolean): any {
  const mutations: any[] = [
    {"CreateGraph": {"name": "Layered Recipe", "is_resource": true, "root_alias": "recipe",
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
  return JSON.parse(JSON.stringify(applyGraphMutationsCreate(JSON.stringify({
    mutations, options: {autocreate_card: true, autocreate_widget: false},
  }))));
}

/** The base, and an overlay holding only what the layer adds (its root
 *  aside, which every graph has). */
function layers(): { base: Graph; overlay: Graph; timed: any; title: any } {
  const base = model(false);
  const full = model(true);
  const timed = full.nodes.find((n: any) => n.alias === "timed");
  const title = full.nodes.find((n: any) => n.alias === "title");
  const overlay = {
    ...full,
    nodes: full.nodes.filter((n: any) => n.nodeid === full.root.nodeid || n.nodeid === timed.nodeid),
    edges: full.edges.filter((e: any) => e.rangenode_id === timed.nodeid),
    nodegroups: full.nodegroups.filter((g: any) => g.nodegroupid === timed.nodegroup_id),
    cards: (full.cards ?? []).filter((c: any) => c.nodegroup_id === timed.nodegroup_id),
    cards_x_nodes_x_widgets: (full.cards_x_nodes_x_widgets ?? []).filter((c: any) => c.node_id === timed.nodeid),
  };
  return {
    base: Graph.fromJson(JSON.stringify({ graph: [base] })),
    overlay: Graph.fromJson(JSON.stringify({ graph: [overlay] })),
    timed,
    title,
  };
}

/** A resource with a value in each layer's nodegroup. */
function resource(title: any, timed: any): Resource {
  const tile = (tileid: string, node: any, value: unknown) => ({
    tileid, nodegroup_id: node.nodegroup_id, parenttile_id: null,
    resourceinstance_id: RESOURCE_ID, sortorder: 0, data: { [node.nodeid]: value },
  });
  const [parsed] = parseStaticResources(JSON.stringify({ business_data: { resources: [{
    resourceinstance: { resourceinstanceid: RESOURCE_ID, graph_id: GRAPH_ID, name: "Bread", descriptors: {} },
    tiles: [
      tile("c0f10000-0000-4000-8000-0000000000c1", title, { en: { value: "Bread", direction: "ltr" } }),
      tile("c0f10000-0000-4000-8000-0000000000c2", timed, true),
    ],
    tiles_loaded: true,
  }] } }));
  return new Resource(parsed);
}

describe(`layered graph registration [${backend} backend]`, () => {
  test("a model of the layers reads every layer's nodes and values", async () => {
    const { base, overlay, title, timed } = layers();
    const manager = new GraphManager(archesClient);
    expect(manager.registerLayeredGraph(base, [overlay], true)).toBe(GRAPH_ID);

    const wrapper = manager.graphs.get(GRAPH_ID)!;
    expect(wrapper.wkrm.modelClassName).toBe("LayeredRecipe");
    expect([...wrapper.getNodeObjectsByAlias().keys()].sort()).toEqual(["recipe", "timed", "title"]);
    expect(wrapper.getRootNode().nodeId).toBe(base.toJSON().root.nodeid);
    // The overlay's node configs loaded with the base's.
    expect(nodeConfigManager.retrieve({ nodeId: timed.nodeid, datatype: "boolean" } as any))
      .toBeInstanceOf(StaticNodeConfigBoolean);
    // Metadata is the base's, counting the merged nodes.
    expect(getGraphMeta(GRAPH_ID).nodes).toBe(3);

    const asset = await wrapper.fromStaticResource(resource(title, timed), false, false);
    const json = await asset.forJson(true);
    expect(json.root.title).toEqual({ en: { value: "Bread", direction: "ltr" } });
    expect(json.root.timed).toBe(true);
    const display = await asset.forDisplayJson(true, "en");
    expect(display.root).toEqual({ title: "Bread", timed: "timed" });
  });

  test("layers configuring a node differently need a merge, unless not strict", async () => {
    const { base, overlay, title, timed } = layers();
    // A second overlay labelling the boolean otherwise: a boolean has no merge.
    const relabelled = JSON.parse(JSON.stringify(overlay.toJSON()));
    relabelled.nodes.find((n: any) => n.nodeid === timed.nodeid).config =
      { trueLabel: { en: "quick" }, falseLabel: { en: "slow" } };
    const rival = Graph.fromJson(JSON.stringify({ graph: [relabelled] }));
    const manager = new GraphManager(archesClient);
    expect(() => manager.registerLayeredGraph(base, [overlay, rival], true))
      .toThrow(/node timed is configured differently.*has no merge/);

    // Not strict: the topmost layer's config, and a warning saying so.
    manager.registerLayeredGraph(base, [overlay, rival], true, false);
    expect(layeredGraphWarnings(GRAPH_ID)).toEqual([expect.stringMatching(/topmost layer's config is used/)]);
    const asset = await manager.graphs.get(GRAPH_ID)!.fromStaticResource(resource(title, timed), false, false);
    expect((await asset.forDisplayJson(true, "en")).root.timed).toBe("quick");
    // Re-registered with one overlay: nothing set aside.
    manager.registerLayeredGraph(base, [overlay], true);
    expect(layeredGraphWarnings(GRAPH_ID)).toEqual([]);
  });

  test("a layered model has no one graph", () => {
    const { base, overlay } = layers();
    new GraphManager(archesClient).registerLayeredGraph(base, [overlay], true);
    const wrapper = ResourceModelWrapper.fromGraphId(GRAPH_ID, true);
    expect(() => wrapper.graph).toThrow(/registered in layers/);
  });

  test("registering again toggles the layer and replaces the model", async () => {
    const { base, overlay } = layers();
    const manager = new GraphManager(archesClient);
    manager.registerLayeredGraph(base, [overlay], true);
    const layered = await manager.loadGraph(GRAPH_ID);
    const vmc = layered.viewModelClass;
    expect(layered.getNodeObjectsByAlias().has("timed")).toBe(true);

    manager.registerLayeredGraph(base, [], true);
    const plain = await manager.loadGraph(GRAPH_ID);
    expect(plain).not.toBe(layered);
    expect(plain.getNodeObjectsByAlias().has("timed")).toBe(false);
    // The model's view model class is kept, and now holds the new model.
    expect(plain.viewModelClass).toBe(vmc);
    expect(vmc!.prototype.__).toBe(plain);
    // By class name too.
    expect(await manager.loadGraph("Layered Recipe")).toBe(plain);
  });

  test("registering again releases the replaced model, so registrations hold no more memory", async () => {
    const { base, overlay, title, timed } = layers();
    const manager = new GraphManager(archesClient);
    manager.registerLayeredGraph(base, [overlay], true);
    const replaced = manager.graphs.get(GRAPH_ID)!;
    const count = registeredModelCount();
    // Layer switches: each registration replaces the last.
    for (let i = 0; i < 20; i++) {
      manager.registerLayeredGraph(base, i % 2 ? [overlay] : [], true);
    }
    expect(registeredModelCount()).toBe(count);
    // A replaced model's instances are refused, not served the new graph.
    let refused: string | null = null;
    try {
      await replaced.fromStaticResource(resource(title, timed), false, false);
    } catch (e: any) {
      // WASM throws its message bare; NAPI an Error.
      refused = String(e?.message ?? e);
    }
    expect(refused).toMatch(/model not found|no model registered/i);
    // And the backend still works.
    const current = manager.graphs.get(GRAPH_ID)!;
    const asset = await current.fromStaticResource(resource(title, timed), false, false);
    expect((await asset.forJson(true)).root.timed).toBe(true);
  });
});
