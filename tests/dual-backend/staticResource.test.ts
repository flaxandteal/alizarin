/**
 * Dual-backend: a parsed resource is held in Rust on both JS backends
 * (WASM's StaticResource, NAPI's NapiStaticResource, B-7), and reads,
 * writes and returns to core the same way. Python's resources are
 * dataclasses (python/alizarin/static_types.py), tested there.
 *
 * Runs under both:
 *   npx vitest run tests/dual-backend/staticResource.test.ts
 *   npx vitest run -c vitest.napi.config.js tests/dual-backend/staticResource.test.ts
 */
import { describe, expect, test } from "vitest";
import * as fs from "fs";
import * as path from "path";
import * as wasm from "../../pkg/alizarin";
import {
  createResourceRegistry,
  createStaticResource,
  getBackend,
  getNapiModule,
  parseStaticResources,
} from "../../js/backend";

const DIR = path.join(__dirname, "../data/output-parity");
const backend = getBackend();
const ResourceClass: any = backend === "napi" ? getNapiModule().NapiStaticResource : wasm.StaticResource;
const fixture = JSON.parse(fs.readFileSync(path.join(DIR, "resource.json"), "utf8"));
const plain = (value: any) => JSON.parse(JSON.stringify(value));
const parseOne = () => parseStaticResources(JSON.stringify({ business_data: { resources: [fixture] } }))[0];

describe(`static resource [${backend} backend]`, () => {
  test("a parsed resource is the backend's resource class, and stringifies as core's", () => {
    const resource = parseOne();
    expect(resource).toBeInstanceOf(ResourceClass);
    expect(plain(resource)).toEqual(plain(createStaticResource(fixture)));
    expect(resource.resourceinstance.resourceinstanceid).toBe(fixture.resourceinstance.resourceinstanceid);
    expect(resource.tilesLoaded).toBe(true);
    expect(resource.tiles.map((t: any) => t.tileid)).toEqual(fixture.tiles.map((t: any) => t.tileid));
  });

  test("a resource takes extra JS properties, as the clients' __source", () => {
    const resource = parseOne();
    resource.__source = "file.json";
    expect(resource.__source).toBe("file.json");
  });

  test("tiles are replaced whole, and null unloads them", () => {
    const resource = parseOne();
    resource.tiles = [fixture.tiles[0]];
    expect(resource.tiles.map((t: any) => t.tileid)).toEqual([fixture.tiles[0].tileid]);
    expect(resource.tilesLoaded).toBe(true);
    resource.tiles = null;
    expect(resource.tiles).toBeNull();
    expect(resource.tilesLoaded).toBe(false);
  });

  test("a copy is independent of its original", () => {
    const resource = parseOne();
    const copy = resource.copy();
    copy.tiles = null;
    expect(resource.tiles).toHaveLength(fixture.tiles.length);
  });

  test("an integer past 2^53 comes back as JSON.parse reads it, on every route (B-16)", () => {
    // 2^53 + 1 has no exact JS form: JSON.parse gives 2^53.
    const nodeId = Object.keys(fixture.tiles[0].data)[0];
    const text = JSON.stringify({ business_data: { resources: [fixture] } })
      .replace(`"${nodeId}":`, `"${nodeId}":9007199254740993,"_was":`);
    const expected = JSON.parse(text).business_data.resources[0].tiles[0].data[nodeId];
    expect(expected).toBe(2 ** 53);
    const [resource] = parseStaticResources(text);
    const tile = resource.tiles[0];
    expect(plain(resource).tiles[0].data[nodeId]).toBe(expected);
    expect(plain(tile).data[nodeId]).toBe(expected);
    expect(tile.data.get(nodeId)).toBe(expected);
  });

  test("the registry takes resources as they are parsed and gives back the same", () => {
    const expected = plain(parseOne());
    const registry = createResourceRegistry();
    const merged = parseOne();
    registry.mergeFromResources([merged], true, true);
    // The registry copies it: the caller's resource is still usable (B-17).
    expect(plain(merged)).toEqual(expected);
    const full = registry.getFull(fixture.resourceinstance.resourceinstanceid);
    expect(full).toBeInstanceOf(ResourceClass);
    expect(plain(full)).toEqual(expected);
    expect(registry.getAllFull().map(plain)).toEqual([expected]);
  });
});
