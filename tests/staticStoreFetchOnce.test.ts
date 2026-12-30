import { describe, test, expect, beforeAll, afterAll, vi } from 'vitest';
import { readFileSync } from 'fs';
import { ArchesClientRemoteStatic } from "../js/client";
import { StaticStore } from "../js/staticStore";
import { ResourceRegistry } from "../js/static/handles";
import { initWasmForTests } from './wasm-init';

const GROUP = "07883c9e-b25c-11e9-975a-a4d18cec433a";

/** Static files over HTTP, as the docs site serves them, counting each fetch
 *  of a graph's resources. */
class CountingClient extends ArchesClientRemoteStatic {
  fetches = 0;
  constructor() {
    super("http://static.test", {
      graphIdToResourcesFiles: (graphId: string) => [`resources/_${graphId}.json`],
    });
  }
  override async getResources(graphId: string, limit: number, reloadIfSeen: boolean) {
    this.fetches++;
    return super.getResources(graphId, limit, reloadIfSeen);
  }
}

/** A client whose data may change: always asked again. */
class LiveClient extends CountingClient {
  override readonly unchanging = false;
}

async function ids(store: StaticStore, limit?: number, useCache?: boolean): Promise<string[]> {
  const found: string[] = [];
  for await (const resource of store.loadAll(GROUP, limit, useCache)) {
    found.push(resource.resourceInstance.resourceInstanceId);
  }
  return found.sort();
}

function storeWith(client: CountingClient): StaticStore {
  const store = new StaticStore(new ResourceRegistry());
  store.archesClient = client;
  return store;
}

describe("an unchanging client's graph is fetched in full once", () => {
  beforeAll(async () => {
    await initWasmForTests();
    vi.stubGlobal("fetch", async (url: string) => {
      const path = url.replace("http://static.test/", "tests/definitions/");
      return new Response(readFileSync(path));
    });
  });

  afterAll(() => {
    vi.unstubAllGlobals();
  });

  test("a second loadAll is answered from the registry", async () => {
    const client = new CountingClient();
    const store = storeWith(client);
    const first = await ids(store);
    expect(first).toHaveLength(1);
    expect(await ids(store)).toEqual(first);
    expect(client.fetches).toBe(1);
  });

  test("a loadAll stopped early, or limited, leaves the graph to be fetched again", async () => {
    const client = new CountingClient();
    const store = storeWith(client);
    for await (const _ of store.loadAll(GROUP)) break;
    expect(client.fetches).toBe(1);
    await ids(store, 1);
    const all = await ids(store);
    expect(all).toHaveLength(1);
    expect(client.fetches).toBe(2);
    expect(await ids(store)).toEqual(all);
    expect(client.fetches).toBe(2);
  });

  test("useCache false fetches again", async () => {
    const client = new CountingClient();
    const store = storeWith(client);
    await ids(store);
    await ids(store, undefined, false);
    expect(client.fetches).toBe(2);
  });

  test("a new registry or client is fetched for again", async () => {
    const client = new CountingClient();
    const store = storeWith(client);
    await ids(store);
    store.registry = new ResourceRegistry();
    expect(await ids(store)).toHaveLength(1);
    expect(client.fetches).toBe(2);
    const other = new CountingClient();
    store.archesClient = other;
    await ids(store);
    expect(other.fetches).toBe(1);
  });

  test("a client whose data may change is asked every time", async () => {
    const client = new LiveClient();
    const store = storeWith(client);
    await ids(store);
    await ids(store);
    expect(client.fetches).toBe(2);
  });
});
