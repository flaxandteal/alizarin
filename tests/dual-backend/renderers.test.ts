/**
 * The markdown renderers on the view-models fixture, against core's outputs
 * in tests/data/view-models/core-rendered.json, which Python's
 * tests/test_renderers.py checks too: the same on every backend.
 *
 * Runs under both:
 *   npx vitest run
 *   npx vitest run --config vitest.napi.config.js
 */
import { beforeAll, describe, expect, test } from "vitest";
import {
  parseStaticResources,
  createWKRM,
  getBackend,
} from '../../js/backend';
import { ResourceModelWrapper } from '../../js/graphManager';
import { staticStore } from '../../js/staticStore';
import { ResourceInstanceViewModel } from '../../js/viewModels/ResourceInstanceViewModel';
import { Graph, GraphMeta, Resource, StaticCollection } from '../../js/static-types';
import { RDM } from '../../js/rdm';
import { nodeConfigManager } from '../../js/nodeConfig';
import { MarkdownRenderer, FlatMarkdownRenderer, ElementsRenderer, Cleanable, renderResource } from '../../js/renderers';
import * as GraphJSON from "../data/view-models/graph.json";
import * as ResourceJSON from "../data/view-models/resource.json";
import * as CollectionJSON from "../data/view-models/collection.json";
import * as CoreRenderedJSON from "../data/view-models/core-rendered.json";

const plain = (json: any) => JSON.parse(JSON.stringify((json as any).default ?? json));
// Core's renderers' outputs, which Python's test_renderers.py checks too.
const coreRendered = plain(CoreRenderedJSON);

/** A rendering as JSON: each Cleanable as its text and plain text. */
const asJson = (value: any): any =>
  value instanceof String
    ? { text: `${value}`, clean: (value as any).__clean }
    : Array.isArray(value)
      ? value.map(asJson)
      : value && typeof value === "object"
        ? Object.fromEntries(Object.entries(value).map(([key, item]) => [key, asJson(item)]))
        : value;

let resource: any;

beforeAll(async () => {
  RDM.clear();
  RDM.addCollection(new StaticCollection(plain(CollectionJSON)));

  const graph = Graph.fromJson(JSON.stringify({ graph: [plain(GraphJSON)] }));
  nodeConfigManager.loadFromGraph(graph);
  const wkrm = createWKRM(GraphMeta.create({
    graphid: graph.graphId,
    name: "Probe",
    slug: "probe",
    relatable_resource_model_ids: [],
    resource_2_resource_constraints: [],
  }));
  class Probe extends ResourceInstanceViewModel<any> {
    static _: any;
    static __: ResourceModelWrapper<any> | null;
  }
  const wrapper = new ResourceModelWrapper(wkrm, graph, Probe, true);
  Probe.prototype.__ = wrapper;
  const [statics] = parseStaticResources(JSON.stringify({
    business_data: { resources: [{ ...plain(ResourceJSON), tiles_loaded: true }] },
  }));
  // In the store, as Python's fixture registers it (see viewModels.test.ts).
  staticStore.registry.mergeFromResources([statics], true, true);
  resource = await wrapper.fromStaticResource(new Resource(statics), false, false);
});

// Every link kind the fixture has a template for.
const templates = {
  resource: { "*": "/resource/{id}" }, concept: "/concept/{id}",
  domainValue: "/domain_value", geojson: "/geojson",
};

describe(`Renderers [${getBackend()} backend]`, () => {
  test("markdown: core's, each value a Cleanable", async () => {
    const markdown = await new MarkdownRenderer({ templates }).render(resource);
    expect(markdown.string).toBeInstanceOf(Cleanable);
    expect(asJson(markdown)).toEqual(coreRendered.markdown);
  });

  test("the tree is the consumer's to edit before rendering", async () => {
    // A slug looked up asynchronously, and a value's own markup.
    const editTree = async (tree: any) => {
      tree.domain = { ...tree.domain, url: await Promise.resolve("/accepted") };
      tree.string = { "@kind": "markup", text: "<b>edited</b>", clean: "edited" };
      return tree;
    };
    const markdown = asJson(await new MarkdownRenderer({ templates, editTree }).render(resource));
    expect(markdown.string).toEqual({ text: "<b>edited</b>", clean: "edited" });
    expect(markdown.domain.text).toContain("[Accepted](/accepted)");
    expect(markdown.boolean).toEqual(coreRendered.markdown.boolean);
    const flat = await new FlatMarkdownRenderer({ editTree }).render(resource);
    expect(flat).toContain("<b>edited</b>");
  });

  test("elements: the tree as custom elements, edited or not", async () => {
    const elements = await new ElementsRenderer({ templates }).render(resource);
    expect(elements.startsWith('<az-resource lang="en"')).toBe(true);
    expect(elements).toContain('<az-node alias="string" name="string"><az-text>Ráth</az-text></az-node>');
    expect(elements).toContain('href="/concept/');
    // An unchanged tree renders as with no edit; a markup edit as given, a
    // text one escaped.
    const same = await new ElementsRenderer({ templates, editTree: (tree: any) => tree }).render(resource);
    expect(same).toBe(elements);
    const editTree = (tree: any) => {
      tree.string = { "@kind": "markup", text: "<b>edited</b>" };
      tree.nonlocalized = { "@kind": "text", text: "<b>escaped</b>" };
      return tree;
    };
    const edited = await new ElementsRenderer({ editTree, elementPrefix: "her" }).render(resource);
    expect(edited).toContain("<her-markup><b>edited</b></her-markup>");
    expect(edited).toContain("<her-text>&lt;b&gt;escaped&lt;/b&gt;</her-text>");
    // On the view model too, and refusing a prefix no element can have.
    expect(await resource.renderElements({ templates })).toBe(elements);
    await expect(resource.renderElements({ elementPrefix: "Her" })).rejects.toThrow(/prefix/);
  });

  test("flat markdown: core's", async () => {
    const renderer = new FlatMarkdownRenderer({ templates: { node: "/node/{alias}" }, maxDepth: 1 });
    expect(await renderer.render(resource)).toBe(coreRendered.flat);
  });

  test("a view model renders its own subtree", async () => {
    const value = await resource.string;
    expect(asJson(await new MarkdownRenderer().renderValue(value, 0))).toEqual(coreRendered.value);
  });

  test("the view-model callbacks are refused", () => {
    expect(() => new MarkdownRenderer({ conceptValueToUrl: () => "/c" } as any)).toThrow(/editTree/);
  });
});

describe(`Core's renderers [${getBackend()} backend]`, () => {
  test("the render tree, markdown, flat markdown and a value", async () => {
    const outputs = {
      tree: await resource.toRenderJson(),
      markdown: await resource.renderMarkdown({ templates }),
      flat: await resource.renderFlatMarkdown({ templates: { node: "/node/{alias}" }, maxDepth: 1 }),
      value: await resource.renderValue({ node: "string" }),
    };
    expect(outputs).toEqual(coreRendered);
  });

  test("a resource's JSON renders with no view model", async () => {
    const json = { ...plain(ResourceJSON), tiles_loaded: true };
    const graphId = json.resourceinstance.graph_id;
    expect(await renderResource(json, graphId)).toEqual(coreRendered.tree);
    expect(await renderResource(json, graphId, { format: "markdown", templates }))
      .toEqual(coreRendered.markdown);
    expect(await renderResource(json, graphId, {
      format: "flat_markdown", templates: { node: "/node/{alias}" }, maxDepth: 1,
    })).toBe(coreRendered.flat);
  });
});
