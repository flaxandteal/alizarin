/**
 * Dual-backend tile handle: every field can be set, and core's JSON has what
 * was set, the same on WASM and NAPI (the manifest's `settable` says which
 * properties have setters; this checks what they do).
 *
 * Runs under both backends via:
 *   npx vitest run tests/dual-backend/tileHandle.test.ts (WASM)
 *   npx vitest run -c vitest.napi.config.js tests/dual-backend/tileHandle.test.ts (NAPI)
 */
import { describe, expect, test } from "vitest";
import { createStaticTile, getBackend } from '../../js/backend';

const TILE = {
  nodegroup_id: "ng-1",
  resourceinstance_id: "ri-1",
  tileid: "t-1",
  parenttile_id: null,
  sortorder: 0,
  data: { n1: "a" },
};

describe(`tile handle [${getBackend()} backend]`, () => {
  test("every field can be set, as core's JSON gives it back", () => {
    const tile = createStaticTile(TILE);
    tile.nodegroup_id = "ng-2";
    tile.resourceinstance_id = "ri-2";
    tile.tileid = "t-2";
    tile.parenttile_id = "t-0";
    tile.sortorder = 3;
    tile.provisionaledits = [{ user: 1 }];
    tile.data = { n2: "b" };
    expect(tile.toJSON()).toEqual({
      nodegroup_id: "ng-2",
      resourceinstance_id: "ri-2",
      tileid: "t-2",
      parenttile_id: "t-0",
      sortorder: 3,
      provisionaledits: [{ user: 1 }],
      data: { n2: "b" },
    });
  });

  test("null clears the optional fields", () => {
    const tile = createStaticTile({ ...TILE, provisionaledits: [{ user: 1 }] });
    tile.sortorder = null;
    tile.provisionaledits = null;
    tile.parenttile_id = null;
    const json = tile.toJSON();
    expect(json.sortorder).toBeNull();
    expect(json.parenttile_id).toBeNull();
    expect("provisionaledits" in json).toBe(false);
  });
});
