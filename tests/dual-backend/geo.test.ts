/**
 * Geo's validate and fold hooks, through the binding (G-3): geo registered as
 * its JS package does (its native handler over the C ABI on NAPI, its WASM
 * build's functions on WASM), tree to tiles in strict mode runs its validation,
 * and foldMayMatch asks its fold whether a summary may match a bbox. Python
 * checks the same in ext/geo/python/tests/test_geo.py.
 *
 * Runs under both:
 *   npx vitest run tests/dual-backend/geo.test.ts
 *   npx vitest run --config vitest.napi.config.js tests/dual-backend/geo.test.ts
 */
import { beforeAll, describe, expect, test } from "vitest";
import { createRequire } from "module";
import * as wasm from "../../pkg/alizarin";
import { foldMayMatch, getBackend, getNapiModule, registerExtensionHandler, treeToTiles } from "../../js/backend";
import { GraphMutator } from "../../js/graphManager";
import { Graph } from "../../js/static-types";

const CRM = "http://www.cidoc-crm.org/cidoc-crm/";
const DATATYPE = "geojson-feature-collection";
const RESOURCE_ID = "eeeeeeee-1111-2222-3333-444444444444";
const backend = getBackend();
const native: any = backend === "napi" ? getNapiModule() : wasm;
let geo: any = null;

const point = (lon: number, lat: number, properties: object = {}) => ({
  type: "FeatureCollection",
  features: [{ type: "Feature", properties, geometry: { type: "Point", coordinates: [lon, lat] } }],
});
const line = (n: number) => ({
  type: "FeatureCollection",
  features: [{
    type: "Feature",
    properties: {},
    geometry: { type: "LineString", coordinates: Array.from({ length: n }, (_, i) => [i / n, i / n]) },
  }],
});

beforeAll(async () => {
  if (backend === "napi") {
    // What importing @alizarin/geo-napi does, against this host.
    createRequire(import.meta.url)("../../ext/geo/napi/registration.js").register(getNapiModule());
  } else {
    // As @alizarin/geo does on import, for the WASM backend.
    geo = await import("../../ext/geo/wasm/pkg/alizarin_geo_wasm");
    geo.initSync((await import("../../ext/geo/wasm/pkg/alizarin_geo_wasm_bg.wasm")).default);
    registerExtensionHandler(DATATYPE, {
      validate: (value: unknown) => geo.validateGeojson(value),
      foldIdentity: () => geo.geoFoldIdentity(),
      fold: (acc: unknown, values: unknown[]) => geo.geoFold(acc, values),
      foldMerge: (a: unknown, b: unknown) => geo.geoFoldMerge(a, b),
      foldRemove: (acc: unknown, values: unknown[]) => geo.geoFoldRemove(acc, values),
      foldMayMatch: (summary: unknown, predicate: unknown) => geo.geoFoldMayMatch(summary, predicate),
    });
  }
});

/** A registered graph with one geometry node, `location`. */
function placeGraph(): string {
  const mutator = new GraphMutator(Graph.new({ name: "Place", rootAlias: "place", isResource: true, author: "Test" }));
  (mutator as any)._addGenericNode(
    null, "location", "Location", "1", DATATYPE, `${CRM}E53_Place`, `${CRM}P168_place_is_defined_by`,
  );
  return native.registerGraph(JSON.stringify(mutator.apply()));
}

const strict = (graphId: string, location: unknown) =>
  treeToTiles(JSON.stringify({ resourceinstanceid: RESOURCE_ID, location }), graphId, null, null, false, true);

describe(`geo validation through tree to tiles [${backend} backend]`, () => {
  test("a valid FeatureCollection converts", () => {
    const tiles = strict(placeGraph(), point(-0.1278, 51.5074));
    expect(tiles.business_data.resources).toHaveLength(1);
  });

  test("an out-of-range coordinate fails strict conversion", () => {
    expect(() => strict(placeGraph(), point(200, 51.5))).toThrow(/location/);
  });

  test("a bare Feature is the wrong shape for the tile value", () => {
    const feature = point(-0.1278, 51.5074).features[0];
    expect(() => strict(placeGraph(), feature)).toThrow(/FeatureCollection/);
  });

  test("more coordinates than the limit (Arches' 1500) fail", () => {
    const graphId = placeGraph();
    expect(() => strict(graphId, line(1500))).not.toThrow();
    expect(() => strict(graphId, line(1501))).toThrow(/limit is 1500/);
  });

  test("non-strict conversion doesn't validate", () => {
    const tree = JSON.stringify({ resourceinstanceid: RESOURCE_ID, location: point(200, 51.5) });
    expect(() => treeToTiles(tree, placeGraph(), null, null, false, false)).not.toThrow();
  });
});

describe(`geo fold through foldMayMatch [${backend} backend]`, () => {
  // A summary as geo folds one: London and Paris.
  const summary = { count: 2, bbox: [-0.1278, 48.8566, 2.3522, 51.5074], geometry_types: ["Point"] };

  test("a bbox overlapping the summary's may match", () => {
    expect(foldMayMatch(DATATYPE, summary, { bbox: [0, 50, 1, 52] })).toBe(true);
  });

  test("a bbox clear of the summary's can't", () => {
    expect(foldMayMatch(DATATYPE, summary, { bbox: [10, 10, 11, 11] })).toBe(false);
  });

  test("a summary with no geometry (geo's identity) matches no bbox", () => {
    expect(foldMayMatch(DATATYPE, { count: 0 }, { bbox: [0, 0, 1, 1] })).toBe(false);
  });

  test("a summary geo can't read may match (it rules nothing out)", () => {
    expect(foldMayMatch(DATATYPE, { count: 0, bbox: null }, { bbox: [0, 0, 1, 1] })).toBe(true);
  });

  test("a predicate without a bbox constrains nothing", () => {
    expect(foldMayMatch(DATATYPE, summary, { other: 1 })).toBe(true);
  });
});
