/**
 * Scenarios: sequences of ORM steps (read, assign, commit), as data in
 * tests/data/scenarios/*.json, each checked as it runs. Python plays the
 * same files in crates/alizarin-python/tests/test_scenarios.py, so the ORMs
 * agree step by step. The vocabulary is in tests/data/scenarios/README.md.
 *
 * Runs under both:
 *   npx vitest run tests/dual-backend/scenarios.test.ts
 *   npx vitest run --config vitest.napi.config.js tests/dual-backend/scenarios.test.ts
 */
import { describe, expect, test } from "vitest";
import * as fs from "fs";
import * as path from "path";
import {
  parseStaticGraph,
  parseStaticResources,
  createStaticGraphMeta,
  createWKRM,
  getBackend,
} from "../../js/backend";
import { ResourceModelWrapper } from "../../js/graphManager";
import { ResourceInstanceViewModel } from "../../js/viewModels/ResourceInstanceViewModel";
import { StaticCollection } from "../../js/static-types";
import { RDM } from "../../js/rdm";
import { nodeConfigManager } from "../../js/nodeConfig";

const DATA = path.join(__dirname, "../data");
const SCENARIOS = path.join(DATA, "scenarios");
const load = (...parts: string[]) => JSON.parse(fs.readFileSync(path.join(DATA, ...parts), "utf8"));
const plain = (value: any) => JSON.parse(JSON.stringify(value));

/** A fixture's resource, opened through the ORM, and its graph's nodes by alias. */
async function open(fixture: string): Promise<{ resource: any; nodeIds: Record<string, string> }> {
  RDM.clear();
  const collectionFile = path.join(DATA, fixture, "collection.json");
  if (fs.existsSync(collectionFile)) {
    RDM.addCollection(new StaticCollection(load(fixture, "collection.json")));
  }
  // One graph, or a `{"graph": [graph]}` file.
  const graphFile = load(fixture, "graph.json");
  const graphJson = graphFile.graph ? graphFile.graph[0] : graphFile;
  const graph = parseStaticGraph(JSON.stringify({ graph: [graphJson] }));
  nodeConfigManager.loadFromGraph(graph);
  // The model named as the graph, as Python's GraphManager names it.
  const wkrm = createWKRM(createStaticGraphMeta({
    graphid: graph.graphid,
    name: graphJson.name,
    slug: "scenario",
    relatable_resource_model_ids: [],
    resource_2_resource_constraints: [],
    extra_fields: {},
  }));
  class Scenario extends ResourceInstanceViewModel<any> {
    static _: any;
    static __: ResourceModelWrapper<any> | null;
  }
  const wrapper = new ResourceModelWrapper(wkrm, graph, Scenario, true);
  Scenario.prototype.__ = wrapper;
  const [statics] = parseStaticResources(JSON.stringify({
    business_data: { resources: [{ ...load(fixture, "resource.json"), tiles_loaded: true }] },
  }));
  const resource = await wrapper.fromStaticResource(statics, false, false);
  const nodeIds = Object.fromEntries(graphJson.nodes.map((n: any) => [n.alias, n.nodeid]));
  return { resource, nodeIds };
}

/** Each upserted tile's value for an alias, as JSON. */
function upsertedByAlias(upserted: any[], nodeIds: Record<string, string>, aliases: string[]): Record<string, any> {
  const out: Record<string, any> = {};
  for (const alias of aliases) {
    const tile = upserted.map(plain).find((t: any) => t.data && nodeIds[alias] in t.data);
    out[alias] = tile ? tile.data[nodeIds[alias]] : "(no upserted tile)";
  }
  return out;
}

/** A read's checks, by the key a step names them with. */
const READS: Record<string, (value: any) => Promise<any> | any> = {
  forJson: async (value) => plain(await value.forJson()),
  str: (value) => String(value),
};

type Context = { resource: any; nodeIds: Record<string, string>; at: string };

/** The resource's root card view model (card traversal), the wrapper's mode left as it was. */
async function cardRoot(resource: any): Promise<any> {
  const wrapper = resource.$;
  const mode = wrapper.traversalMode;
  wrapper.traversalMode = "card";
  try {
    return await wrapper.getRootViewModel();
  } finally {
    wrapper.traversalMode = mode;
  }
}

/** What a card path (`part.0.part_label`) names but its last part, and its last part. */
async function cardPath(resource: any, path: string): Promise<[any, string]> {
  const segments = path.split(".");
  let at = await cardRoot(resource);
  for (const segment of segments.slice(0, -1)) {
    at = /^\d+$/.test(segment) ? at[Number(segment)] : at[segment];
  }
  return [at, segments[segments.length - 1]];
}

/** The view model a read path (`location.address.0.full_address`) names: each
 * part an attribute, or a number for one item of a list. */
async function viewModelAt(resource: any, path: string): Promise<any> {
  let at = resource;
  for (const segment of path.split(".")) {
    at = await (/^\d+$/.test(segment) ? at[Number(segment)] : at[segment]);
  }
  return at;
}

/** One handler per step, keyed by the step's kind (its first key). */
const STEPS: Record<string, (step: any, ctx: Context) => Promise<void> | void> = {
  async read(step, { resource, at }) {
    const value = await viewModelAt(resource, step.read);
    expect(typeof value?.forJson, `${at}: a view model (got ${value})`).toBe("function");
    const checks = Object.keys(READS).filter((key) => key in step);
    const actual = Object.fromEntries(await Promise.all(checks.map(async (key) => [key, await READS[key](value)])));
    expect(actual, at).toEqual(Object.fromEntries(checks.map((key) => [key, step[key]])));
  },
  async unawaited(step, { resource, at }) {
    // The path's chain, not awaited: used as a string, it fails
    let chain = resource;
    for (const segment of step.unawaited.split(".")) {
      chain = /^\d+$/.test(segment) ? chain[Number(segment)] : chain[segment];
    }
    expect(() => `${chain}`, at).toThrow(step.error);
    await chain;
  },
  async pending(step, { resource, at }) {
    // Assigned and not yet committed: the value as given.
    expect(plain(await resource[step.pending]), at).toEqual(step.value);
  },
  assign(step, { resource }) {
    resource[step.assign] = step.value;
  },
  assign_fails(step, { resource, at }) {
    expect(() => {
      resource[step.assign_fails] = step.value;
    }, at).toThrow(step.error);
  },
  commit(step, { resource, nodeIds, at }) {
    const { upserted, removed } = resource.$commit();
    const aliases = Object.keys(step.commit.upserted);
    expect(upsertedByAlias(upserted, nodeIds, aliases), at).toEqual(step.commit.upserted);
    expect(upserted.length, `${at} (upserted tiles)`).toBe(aliases.length);
    expect(removed, at).toEqual(step.commit.removed);
  },
  commit_fails(step, { resource, at }) {
    expect(() => resource.$commit(), at).toThrow(step.commit_fails);
  },
  async describe(step, { resource, at }) {
    const value = await resource[step.describe];
    expect({ field: value.describeField(), group: value.describeFieldGroup() }, at).toEqual({
      field: step.field,
      group: step.group,
    });
  },
  async card_read(step, { resource, at }) {
    const [card, widget] = await cardPath(resource, step.card_read);
    const value = await card[widget];
    const checks = Object.keys(READS).filter((key) => key in step);
    const actual = Object.fromEntries(await Promise.all(checks.map(async (key) => [key, await READS[key](value)])));
    expect(actual, at).toEqual(Object.fromEntries(checks.map((key) => [key, step[key]])));
  },
  async card_count(step, { resource, at }) {
    const [card, last] = await cardPath(resource, step.card_count);
    expect(card[last].length, at).toBe(step.count);
  },
  async card_pending(step, { resource, at }) {
    const [card, widget] = await cardPath(resource, step.card_pending);
    expect(plain(await card[widget]), at).toEqual(step.value);
  },
  async card_assign(step, { resource }) {
    const [card, widget] = await cardPath(resource, step.card_assign);
    card[widget] = step.value;
  },
};

const files = fs.readdirSync(SCENARIOS).filter((f) => f.endsWith(".json")).sort();

describe(`Scenarios [${getBackend()} backend]`, () => {
  test.each(files)("%s", async (file) => {
    const scenario = JSON.parse(fs.readFileSync(path.join(SCENARIOS, file), "utf8"));
    const { resource, nodeIds } = await open(scenario.fixture);
    for (const [i, step] of scenario.steps.entries()) {
      const at = `${file} step ${i}: ${JSON.stringify(step)}`;
      const kind = Object.keys(step)[0];
      expect(Object.keys(STEPS), `${at}: a known step`).toContain(kind);
      await STEPS[kind](step, { resource, nodeIds, at });
    }
  });
});
