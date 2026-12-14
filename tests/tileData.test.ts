/**
 * tile.data is one write-through Map per tile, on WASM and NAPI alike
 * (js/backend.ts): writes persist to the native tile, and the tile's own
 * serialisation shows them. WASM's native `data` returned a fresh copy, so a
 * `tile.data.set` there used to vanish.
 */
import { describe, it, expect, beforeAll } from "vitest";
import { initWasmForTests } from "./wasm-init";
import { createStaticTile } from "../js/backend";

beforeAll(async () => {
  await initWasmForTests();
});

function newTile(data: Record<string, any> = {}) {
  return createStaticTile({
    nodegroup_id: "ng-1",
    tileid: "tile-1",
    sortorder: 0,
    resourceinstance_id: "res-1",
    parenttile_id: null,
    data,
  });
}

/** The tile's data as core serialises it. */
function serialised(tile: any): Record<string, any> {
  return JSON.parse(JSON.stringify(tile)).data;
}

describe("tile.data", () => {
  it("is one Map per tile", () => {
    const tile = newTile({ b: 1 });
    expect(tile.data).toBeInstanceOf(Map);
    expect(tile.data).toBe(tile.data);
    expect(tile.data.get("b")).toBe(1);
  });

  it("persists set, delete and clear to the tile", () => {
    const tile = newTile({ a: "x" });
    tile.data.set("n", { en: { value: "v", direction: "ltr" } });
    expect(serialised(tile)).toEqual({ a: "x", n: { en: { value: "v", direction: "ltr" } } });
    expect(tile.data.delete("a")).toBe(true);
    expect(serialised(tile)).toEqual({ n: { en: { value: "v", direction: "ltr" } } });
    tile.data.clear();
    expect(serialised(tile)).toEqual({});
    expect(tile.data.size).toBe(0);
  });

  it("keeps core's key order when a key is added", () => {
    const tile = newTile({ b: 1, d: 2 });
    tile.data.set("c", 3);
    tile.data.set("a", 0);
    tile.data.set("b", 9);
    expect([...tile.data.keys()]).toEqual(["a", "b", "c", "d"]);
    expect(Object.keys(serialised(tile))).toEqual(["a", "b", "c", "d"]);
  });

  it("is replaced whole by assignment, from a Map or an object", () => {
    const tile = newTile({ a: 1 });
    const before = tile.data;
    tile.data = new Map([["z", true]]);
    expect(tile.data).not.toBe(before);
    expect(serialised(tile)).toEqual({ z: true });
    tile.data = { y: null };
    expect(serialised(tile)).toEqual({ y: null });
    expect(tile.data.get("y")).toBe(null);
  });

  it("stores each value as JSON.stringify gives it", () => {
    const values: Record<string, any> = {
      int: 42,
      negZero: -0,
      neg: -7,
      frac: 0.1,
      // Integers past 2^53 are left out: no route returns them yet (WASM's
      // serialiser refuses them, NAPI's gives a BigInt).
      maxSafe: Number.MAX_SAFE_INTEGER,
      minSafe: Number.MIN_SAFE_INTEGER,
      e21: 1e21,
      huge: 1e300,
      nan: NaN,
      inf: -Infinity,
      str: "ü€😀",
      empty: "",
      yes: true,
      nil: null,
      obj: { k: [1, "two", null] },
    };
    const tile = newTile();
    for (const [k, v] of Object.entries(values)) tile.data.set(k, v);
    const expected = Object.fromEntries(
      Object.keys(values).sort().map((k) => [k, JSON.parse(JSON.stringify(values[k]))]),
    );
    expect(JSON.stringify(serialised(tile))).toBe(JSON.stringify(expected));
  });
});
