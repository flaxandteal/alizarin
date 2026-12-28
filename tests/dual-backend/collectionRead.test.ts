/**
 * A collection file read by a client goes through core, as Python's do: each
 * label and note `{id, value}` however the file wrote it, and a field core
 * could not read dropped with a warning, the rest of the collection loading.
 * The fixture is the output-parity one (route skos:read).
 *
 * Runs under both backends via:
 *   npx vitest run tests/dual-backend/collectionRead.test.ts (WASM)
 *   npx vitest run -c vitest.napi.config.js tests/dual-backend/collectionRead.test.ts (NAPI)
 */
import { afterEach, describe, expect, test, vi } from "vitest";
import * as fs from "fs";
import * as os from "os";
import * as path from "path";
import { client } from "../../js/main";
import { getBackend } from "../../js/backend";
import { StaticCollection } from "../../js/rdm";

const FIXTURE = path.join(__dirname, "../data/output-parity/skos-collection.json");
const MATERIALS = "c1c1c1c1-0000-4000-8000-000000000001";
const SAND = "c1c1c1c1-0000-4000-8000-000000000003";
const CLAY = "c1c1c1c1-0000-4000-8000-000000000004";

const localClient = (file: string) =>
  new client.ArchesClientLocal({ collectionIdToFile: () => file });

describe(`collection files read by core [${getBackend()} backend]`, () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  test("labels and notes in any shape come back as {id, value}", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => {});
    const json = await localClient(FIXTURE).getCollection(MATERIALS);
    const sand = new StaticCollection(json).concepts[SAND];
    // Written as a bare string, Arches' string and {lang: string}.
    expect(sand.altLabels?.en.map((v) => v.value)).toEqual(["Grit"]);
    expect(sand.altLabels?.en[0].id).toMatch(/^[0-9a-f-]{36}$/);
    expect(sand.scopeNotes?.en.map((v) => v.value)).toEqual(["Loose granular matter."]);
    expect(sand.definitions?.en.map((v) => v.value)).toEqual(["Fine particles of rock."]);
  });

  test("a field core cannot read is dropped with a warning naming it", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const json = await localClient(FIXTURE).getCollection(MATERIALS);
    expect(json.concepts[CLAY].prefLabels.en.value).toBe("Clay");
    expect(json.concepts[CLAY].hiddenLabels).toBeUndefined();
    expect(warn).toHaveBeenCalledWith(
      `Collection ${MATERIALS}: dropped what could not be read: concept ${CLAY}: hiddenLabels`,
    );
  });

  test("a JSON file core cannot read is reported, not taken for a missing one", async () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "alizarin-collection-"));
    const file = path.join(dir, "broken.json");
    fs.writeFileSync(file, JSON.stringify({ id: MATERIALS }));
    try {
      await expect(localClient(file).getCollection(MATERIALS)).rejects.toThrow(/SkosCollection/);
    } finally {
      fs.rmSync(dir, { recursive: true, force: true });
    }
  });
});
