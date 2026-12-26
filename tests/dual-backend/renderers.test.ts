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
import { MarkdownRenderer, FlatMarkdownRenderer, Cleanable } from '../../js/renderers';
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

describe(`Renderers [${getBackend()} backend]`, () => {
  const templates = { resource: { "*": "/resource/{id}" }, concept: "/concept/{id}" };
  const linkCallback = (requests: any[]) => requests.map((request) => `/${request.kind}`);

  test("markdown: core's, each value a Cleanable", async () => {
    const markdown = await new MarkdownRenderer({ templates, linkCallback }).render(resource);
    expect(markdown.string).toBeInstanceOf(Cleanable);
    expect(asJson(markdown)).toEqual(coreRendered.markdown);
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
    expect(() => new MarkdownRenderer({ conceptValueToUrl: () => "/c" } as any)).toThrow(/linkCallback/);
  });
});

describe(`Core's renderers [${getBackend()} backend]`, () => {
  test("the render tree, markdown, flat markdown and a value", async () => {
    // Templates for resources and concepts; the callback, asked once, for
    // the rest.
    const asked: any[][] = [];
    const linkCallback = (requests: any[]) => {
      asked.push(requests);
      return requests.map((request) => `/${request.kind}`);
    };
    const templates = { resource: { "*": "/resource/{id}" }, concept: "/concept/{id}" };
    const outputs = {
      tree: await resource.toRenderJson(),
      markdown: await resource.renderMarkdown({ templates }, linkCallback),
      requests: asked,
      flat: await resource.renderFlatMarkdown({ templates: { node: "/node/{alias}" }, maxDepth: 1 }),
      value: await resource.renderValue({ node: "string" }),
    };
    expect(outputs).toEqual(coreRendered);
  });
});
