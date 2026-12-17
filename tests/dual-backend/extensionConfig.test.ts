/**
 * Dual-backend extension node configs: core models no `reference` config; CLM
 * supplies it at runtime (native handler on NAPI, its WASM build on WASM), and
 * the shared NodeConfigManager returns the same config on both.
 *
 * Runs under both backends via:
 *   npx vitest run tests/dual-backend/extensionConfig.test.ts (WASM)
 *   npx vitest run -c vitest.napi.config.js tests/dual-backend/extensionConfig.test.ts (NAPI)
 */
import { test, describe, expect, beforeAll } from "vitest";
import { createRequire } from "module";
import { getBackend, getNapiModule, registerExtensionHandler } from '../../js/backend';
import { Graph } from '../../js/static/handles';
import { NodeConfigManager, registerNodeConfigAdapter } from '../../js/nodeConfig';
import { Node } from '../../js/static/wrappers';
import * as HeritageItem from "../data/models/Heritage Item.json";

// Only what the manager reads.
const MULTI = new Node({ nodeid: '46cd4b7e-049d-11eb-ba3a-f875a44e0e11', datatype: 'reference' } as any);
const SINGLE = new Node({ nodeid: '46f25cdc-b6c7-11ea-a6f4-f875a44e0e11', datatype: 'reference' } as any);

beforeAll(async () => {
  if (getBackend() === 'napi') {
    // What importing @alizarin/clm-napi does, against this host.
    createRequire(import.meta.url)('../../ext/clm/napi/registration.js').register(getNapiModule());
  } else {
    // As @alizarin/clm does: register its WASM build's functions as the handler.
    const clm = await import('../../ext/clm/wasm/pkg/alizarin_clm_wasm');
    const bytes = (await import('../../ext/clm/wasm/pkg/alizarin_clm_wasm_bg.wasm')).default;
    clm.initSync(bytes);
    registerExtensionHandler('reference', {
      nodeConfig: (config: unknown) => clm.referenceNodeConfig(config),
      displayAsList: (config: unknown) => clm.referenceDisplayAsList(config),
    });
  }
  // The extension's adapter; identity here so the test sees the raw config.
  registerNodeConfigAdapter('reference', (config) => config);
});

function loadedManager(): NodeConfigManager {
  const manager = new NodeConfigManager();
  manager.loadFromGraph(Graph.fromJson(JSON.stringify(HeritageItem)));
  return manager;
}

describe(`Extension node configs [${getBackend()} backend]`, () => {
  test("the reference config comes from CLM's handler", () => {
    expect(loadedManager().retrieve(MULTI)).toEqual({
      controlledList: '1a161d2b-5887-4ad2-800e-ffa073f3b2bd',
      rdmCollection: null,
      multiValue: true,
      collectionId: '1a161d2b-5887-4ad2-800e-ffa073f3b2bd',
    });
    expect((loadedManager().retrieve(SINGLE) as any).multiValue).toBe(false);
  });

  test("a datatype with no adapter gives null", () => {
    expect(loadedManager().retrieve(new Node({ ...MULTI.toJSON(), datatype: 'some-other-extension' }))).toBeNull();
  });
});
