/**
 * Dual-backend RDM collection editing: core's errors, on a cache and the
 * global cache (the outputs are golden routes rdm:editing and
 * rdm:globalEditing). Python: crates/alizarin-python/tests/test_rdm_editing.py.
 *
 * Runs under both backends via:
 *   npx vitest run tests/dual-backend/rdmEditing.test.ts (WASM)
 *   npx vitest run -c vitest.napi.config.js tests/dual-backend/rdmEditing.test.ts (NAPI)
 */
import { afterEach, describe, expect, test } from "vitest";
import { getBackend, getNapiModule } from '../../js/backend';
import * as wasm from '../../pkg/alizarin';

const module: any = getBackend() === 'napi' ? getNapiModule() : wasm;
const COLOURS = "c0c0c0c0-0000-4000-8000-000000000001";

const newCache = () => (getBackend() === 'napi' ? new module.NapiRdmCache() : new module.WasmRdmCache());

describe(`RDM collection editing [${getBackend()} backend]`, () => {
  afterEach(() => module.clearGlobalRdmCache());

  test("an edit fails, changing nothing, without its collection, a UUID id or a label", () => {
    const cache = newCache();
    expect(() => cache.updateCollection("nope", ["Red"])).toThrow("Collection 'nope' not found in cache");

    cache.addCollection({ id: "not-a-uuid", concepts: [] });
    expect(() => cache.updateCollection("not-a-uuid", ["Red"])).toThrow(/must be a valid UUID/);
    expect(cache.getCollection("not-a-uuid").concepts).toEqual([]);

    cache.addCollection({ id: COLOURS, concepts: [] });
    expect(() => cache.updateCollection(COLOURS, [7])).toThrow(/labels must be strings or objects/);
    expect(() => cache.updateCollectionNested(COLOURS, ["Red"])).toThrow(/Invalid nested labels/);
    expect(cache.getCollection(COLOURS).concepts).toEqual([]);
  });

  test("a collection is added to the global cache as to a cache", () => {
    module.addCollectionToGlobalRdmCache({ id: COLOURS, name: "Colours", concepts: [] });
    expect(module.globalRdmHasCollection(COLOURS)).toBe(true);
    expect(module.getGlobalRdmCache().getCollection(COLOURS).name).toBe("Colours");
  });

  test("the global cache's edits need it to hold the collection", () => {
    expect(() => module.updateCollectionInGlobalRdmCache(COLOURS, ["Red"])).toThrow(
      `Collection '${COLOURS}' not found in global cache`,
    );
    expect(module.getGlobalRdmCache()).toBeNull();
    expect(module.globalRdmLookupValue(COLOURS, "nope")).toBeNull();
  });
});
