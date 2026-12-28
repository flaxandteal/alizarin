/**
 * One RDM cache per backend: a collection StaticCollection puts into the Rust
 * cache is in the cache the package root hands out (getRdmCache, and on WASM
 * ensureWasmRdmCache), which forDisplayJson reads too. Before, WASM had two:
 * StaticCollection filled one, ensureWasmRdmCache and forDisplayJson read the
 * other (Rós Madair's bilingual hand-off, item 5).
 *
 * Runs under both backends via:
 *   npx vitest run tests/dual-backend/rdmCacheShared.test.ts (WASM)
 *   npx vitest run -c vitest.napi.config.js tests/dual-backend/rdmCacheShared.test.ts (NAPI)
 */
import { describe, expect, test, vi } from "vitest";
import * as path from "path";
import { client, ensureWasmRdmCache, getRdmCache } from "../../js/main";
import { getBackend } from "../../js/backend";
import { StaticCollection } from "../../js/rdm";

const FIXTURE = path.join(__dirname, "../data/output-parity/skos-collection.json");
const MATERIALS = "c1c1c1c1-0000-4000-8000-000000000001";
const SAND = "c1c1c1c1-0000-4000-8000-000000000003";

const loadMaterials = async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {});
  const json = await new client.ArchesClientLocal({ collectionIdToFile: () => FIXTURE }).getCollection(MATERIALS);
  const collection = new StaticCollection(json);
  // A hierarchy lookup puts the collection into the Rust cache.
  collection.getParentId!(SAND);
  return collection;
};

describe(`one RDM cache [${getBackend()} backend]`, () => {
  test("a collection StaticCollection loads is in the exported cache", async () => {
    await loadMaterials();
    expect(getRdmCache().hasCollection(MATERIALS)).toBe(true);
  });

  test.runIf(getBackend() === "wasm")("on WASM, ensureWasmRdmCache is that cache", async () => {
    await loadMaterials();
    const cache = await ensureWasmRdmCache();
    expect(cache).toBe(getRdmCache());
    expect(cache.hasCollection(MATERIALS)).toBe(true);
    expect(cache.lookupLabel(MATERIALS, SAND, "en")).toBe("Sand");
  });
});
