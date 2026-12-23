/**
 * The node config a JS extension handler gets (the WASM backend's
 * registerExtensionHandler): converted once per node and shared by every
 * call, so frozen, and never a stale copy when the config changes. And the
 * callbacks over JSON text (coerceJson, renderDisplayJson) that a handler
 * whose logic is WASM gives in place of the object ones.
 * WASM-only: on NAPI and Python a handler gets core's config by pointer.
 */
import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { registerExtensionHandler } from '../js/backend';
import { extensionCoerce, extensionRenderDisplay, unregisterExtensionHandler } from '../pkg/alizarin';

/** Each config `coerce` was handed, in order. */
const seen: any[] = [];
/** Each `[name, ...arguments]` the JSON-text handler's callbacks were handed. */
const calls: unknown[][] = [];

beforeAll(() => {
  registerExtensionHandler("test-configured", {
    coerce(value: unknown, config: any) {
      seen.push(config);
      return { tileData: value, displayValue: config?.unit ?? null };
    },
  });
  // Both forms: the host must use the JSON-text ones.
  registerExtensionHandler("test-json-text", {
    coerce: () => { throw new Error("coerce called: coerceJson is given"); },
    renderDisplay: () => { throw new Error("renderDisplay called: renderDisplayJson is given"); },
    coerceJson(value: string, config: string | null) {
      calls.push(["coerceJson", value, config]);
      const parsed = JSON.parse(value);
      return JSON.stringify({ tileData: { kept: parsed }, displayValue: config });
    },
    renderDisplayJson(tileData: string | null, language: string, config: string | null) {
      calls.push(["renderDisplayJson", tileData, language, config]);
      return tileData === null ? null : `${language}:${tileData}`;
    },
  });
});

afterAll(() => {
  unregisterExtensionHandler("test-configured");
  unregisterExtensionHandler("test-json-text");
});

describe("A JS handler over JSON text [wasm backend]", () => {
  test("coerceJson takes the value and config as text, and returns its result as text", () => {
    const result = extensionCoerce("test-json-text", { a: [1, "two"] }, { unit: "day" });
    expect(calls.at(-1)).toEqual(["coerceJson", '{"a":[1,"two"]}', '{"unit":"day"}']);
    expect(result).toEqual({
      tileData: { kept: { a: [1, "two"] } }, displayValue: '{"unit":"day"}', warnings: [],
    });
  });

  test("no config is null, not text", () => {
    extensionCoerce("test-json-text", "x", undefined);
    expect(calls.at(-1)).toEqual(["coerceJson", '"x"', null]);
  });

  test("renderDisplayJson takes the tile data as text, and null as null", () => {
    expect(extensionRenderDisplay("test-json-text", [1, 2], "en")).toBe("en:[1,2]");
    expect(calls.at(-1)).toEqual(["renderDisplayJson", "[1,2]", "en", null]);
    expect(extensionRenderDisplay("test-json-text", null, "en")).toBeNull();
  });

  test("a result that is not JSON text is an error", () => {
    registerExtensionHandler("test-json-text-bad", { coerceJson: () => ({ tileData: 1, displayValue: 1 }) });
    try {
      expect(() => extensionCoerce("test-json-text-bad", 1, undefined)).toThrow(/coerceJson must return JSON text/);
    } finally {
      unregisterExtensionHandler("test-json-text-bad");
    }
  });
});

describe("A JS handler's node config [wasm backend]", () => {
  test("is frozen, all the way down", () => {
    extensionCoerce("test-configured", 1, { unit: "day", scale: { precision: 2 } });
    const config = seen.at(-1);
    expect(config).toEqual({ unit: "day", scale: { precision: 2 } });
    expect(Object.isFrozen(config)).toBe(true);
    expect(Object.isFrozen(config.scale)).toBe(true);
    expect(() => { "use strict"; config.unit = "hour"; }).toThrow(TypeError);
  });

  test("a changed config is the one the handler gets", () => {
    const shown = ["day", "hour", "day"].map(
      (unit) => extensionCoerce("test-configured", 1, { unit })?.displayValue,
    );
    expect(shown).toEqual(["day", "hour", "day"]);
  });

  test("no config is null", () => {
    extensionCoerce("test-configured", 1, undefined);
    expect(seen.at(-1)).toBeNull();
  });
});
