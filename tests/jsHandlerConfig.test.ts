/**
 * The node config a JS extension handler gets (the WASM backend's
 * registerExtensionHandler): converted once per node and shared by every
 * call, so frozen, and never a stale copy when the config changes.
 * WASM-only: on NAPI and Python a handler gets core's config by pointer.
 */
import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { registerExtensionHandler } from '../js/backend';
import { extensionCoerce, unregisterExtensionHandler } from '../pkg/alizarin';

/** Each config `coerce` was handed, in order. */
const seen: any[] = [];

beforeAll(() => {
  registerExtensionHandler("test-configured", {
    coerce(value: unknown, config: any) {
      seen.push(config);
      return { tileData: value, displayValue: config?.unit ?? null };
    },
  });
});

afterAll(() => unregisterExtensionHandler("test-configured"));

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
