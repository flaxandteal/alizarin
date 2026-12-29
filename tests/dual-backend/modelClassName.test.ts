/**
 * A model's class name is core's model_class_name on every backend, and the
 * WKRM's. Cases in tests/data/model-class-name.json, shared with Python's
 * test_model_class_name.py.
 */
import { beforeAll, describe, expect, test } from "vitest";
import * as fs from "fs";
import * as path from "path";
import { createWKRM, getBackend, modelClassName } from "../../js/backend";
import { wasmReady } from "../../js/_wasm";
import { GraphMeta } from "../../js/static-types";
import { getCurrentLanguage, setCurrentLanguage } from "../../js/utils";

const { cases } = JSON.parse(
  fs.readFileSync(path.join(__dirname, "../data/model-class-name.json"), "utf8"),
) as { cases: [string | null, string, string][] };

beforeAll(async () => {
  await wasmReady;
});

describe(`model class names [${getBackend()} backend]`, () => {
  test.each(cases)("slug %j, name %j: %s", (slug, name, expected) => {
    expect(modelClassName(slug, name)).toBe(expected);
  });

  test("the WKRM's is the slug's, in studly case", () => {
    const wkrm = createWKRM(GraphMeta.create({
      graphid: "4a4a4a4a-0000-4000-8000-000000000001", name: { en: "Monument" }, slug: "heritage_asset",
      relatable_resource_model_ids: [], resource_2_resource_constraints: [],
    } as any));
    expect(wkrm.modelClassName).toBe("HeritageAsset");
  });

  test("without a slug, the English name's, whatever the current language", () => {
    const before = getCurrentLanguage();
    setCurrentLanguage("ga");
    try {
      const wkrm = createWKRM(GraphMeta.create({
        graphid: "4a4a4a4a-0000-4000-8000-000000000002", name: { en: "Heritage asset", ga: "Sócmhainn oidhreachta" },
        relatable_resource_model_ids: [], resource_2_resource_constraints: [],
      } as any));
      expect([wkrm.modelName, wkrm.modelClassName]).toEqual(["Heritage asset", "HeritageAsset"]);
    } finally {
      setCurrentLanguage(before);
    }
  });
});
