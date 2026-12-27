// An extension's WASM loader (js/extensionWasm.ts): where it takes the WASM
// from, and its one load. A stand-in glue `init` records what it is given.
import { describe, expect, test } from "vitest";
import { mkdtempSync, writeFileSync } from "fs";
import { tmpdir } from "os";
import { join } from "path";
import { pathToFileURL } from "url";
import { extensionWasmLoader, loadExtensionWasm } from "../js/extensionWasm";

function fakeInit() {
  const calls: unknown[] = [];
  const init = async (options?: { module_or_path: unknown }) => {
    calls.push(options === undefined ? undefined : options.module_or_path);
  };
  return { init, calls };
}

/** A directory holding `name` (bytes 1, 2, 3), and its URL as a module's base. */
function dirWith(name: string): string {
  const dir = mkdtempSync(join(tmpdir(), "ext-wasm-"));
  writeFileSync(join(dir, name), Uint8Array.from([1, 2, 3]));
  return pathToFileURL(join(dir, "main.js")).href;
}

describe("loadExtensionWasm", () => {
  test("bytes are given to the glue as they are", async () => {
    const { init, calls } = fakeInit();
    const bytes = Uint8Array.from([9]);
    await loadExtensionWasm(init, bytes, "file:///nowhere/main.js", ["x_bg.wasm"]);
    expect(calls).toEqual([bytes]);
  });

  test("in Node, the first of its files that exists is read", async () => {
    const { init, calls } = fakeInit();
    const base = dirWith("second_bg.wasm");
    await loadExtensionWasm(init, undefined, base, ["first_bg.wasm", "second_bg.wasm"]);
    expect([...(calls[0] as Uint8Array)]).toEqual([1, 2, 3]);
  });

  test("in Node, a file URL it is given is read", async () => {
    const { init, calls } = fakeInit();
    const base = dirWith("chosen_bg.wasm");
    await loadExtensionWasm(init, new URL("chosen_bg.wasm", base), "file:///nowhere/main.js", ["x_bg.wasm"]);
    expect([...(calls[0] as Uint8Array)]).toEqual([1, 2, 3]);
  });

  test("a WASM in none of its files is an error naming them", async () => {
    const { init } = fakeInit();
    await expect(
      loadExtensionWasm(init, undefined, "file:///nowhere/main.js", ["x_bg.wasm"]),
    ).rejects.toThrow(/Extension WASM not found[\s\S]*x_bg\.wasm/);
  });

  test("a URL that is not a file's is the glue's to fetch", async () => {
    const { init, calls } = fakeInit();
    await loadExtensionWasm(init, "https://cdn.example.org/x_bg.wasm", "file:///nowhere/main.js", []);
    expect(calls).toEqual(["https://cdn.example.org/x_bg.wasm"]);
  });
});

describe("extensionWasmLoader", () => {
  test("loads once, from the source set before", async () => {
    const { init, calls } = fakeInit();
    const loader = extensionWasmLoader("@alizarin/x", init, "file:///nowhere/main.js", []);
    const bytes = Uint8Array.from([7]);
    loader.setWasmURL(bytes);
    expect(loader.loaded).toBe(false);
    await Promise.all([loader.load(), loader.load()]);
    expect(loader.loaded).toBe(true);
    expect(calls).toEqual([bytes]);
  });

  test("its source can't change once loading has started", async () => {
    const { init } = fakeInit();
    const loader = extensionWasmLoader("@alizarin/x", init, "file:///nowhere/main.js", []);
    loader.setWasmURL(Uint8Array.from([7]));
    const loading = loader.load();
    expect(() => loader.setWasmURL(Uint8Array.from([8]))).toThrow(
      "Cannot set @alizarin/x's WASM URL after it has started loading",
    );
    await loading;
  });
});
