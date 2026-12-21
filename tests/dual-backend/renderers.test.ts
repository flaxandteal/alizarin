/**
 * The markdown renderers on the view-models fixture, against the shared
 * expectations in tests/data/view-models/rendered.json, which Python's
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
import { MarkdownRenderer, FlatMarkdownRenderer } from '../../js/renderers';
import * as GraphJSON from "../data/view-models/graph.json";
import * as ResourceJSON from "../data/view-models/resource.json";
import * as CollectionJSON from "../data/view-models/collection.json";
import * as RenderedJSON from "../data/view-models/rendered.json";

const plain = (json: any) => JSON.parse(JSON.stringify((json as any).default ?? json));
const rendered = plain(RenderedJSON);

/** A rendering as JSON: each Cleanable as its text and plain text. */
const asJson = (value: any): any =>
  value instanceof String
    ? { text: `${value}`, clean: (value as any).__clean }
    : Array.isArray(value)
      ? value.map(asJson)
      : value && typeof value === "object"
        ? Object.fromEntries(Object.entries(value).map(([key, item]) => [key, asJson(item)]))
        : value;

const none = {
  conceptValueToUrl: undefined, dateToText: undefined, domainValueToUrl: undefined,
  resourceReferenceToUrl: undefined, nodeToUrl: undefined, extensionToMarkdown: undefined,
};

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
  test("markdown, without links", async () => {
    expect(asJson(await new MarkdownRenderer(none).render(resource))).toEqual(rendered.bare);
  });

  test("markdown, with each callback's link", async () => {
    const renderer = new MarkdownRenderer({
      ...none,
      conceptValueToUrl: (value: any) => ` /concept/${value} `,
      dateToText: (date: any) => `on ${date.toISOString().slice(0, 10)}`,
      domainValueToUrl: (value: any) => `/domain/${value}`,
      resourceReferenceToUrl: (reference: any) => `/resource/${reference.id}`,
      geojsonToUrl: () => "/map",
    });
    expect(asJson(await renderer.render(resource))).toEqual(rendered.linked);
  });

  test("flat markdown", async () => {
    const renderer = new FlatMarkdownRenderer({ ...none, nodeToUrl: ((node: any) => `/node/${node.alias}`) as any });
    expect(await renderer.render(resource)).toBe(rendered.flat);
  });
});
