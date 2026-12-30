// initWasm() called again while an initialisation is under way (the package's
// auto-init racing a consumer's explicit call, as the docs harness does) must
// share it, not fetch and compile the module a second time.

import { afterEach, describe, expect, it, vi } from 'vitest';

describe('initWasm', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('initialises once when called concurrently', async () => {
    vi.resetModules();
    const debug = vi.spyOn(console, 'debug').mockImplementation(() => {});
    // The entry point starts its own init on a microtask; these calls race it.
    const { initWasm } = await import('../js/main');

    await Promise.all([initWasm(), initWasm(), initWasm()]);
    await initWasm();

    const starts = debug.mock.calls.filter(([message]) =>
      String(message).startsWith('[alizarin] Initializing WASM'),
    );
    expect(starts).toHaveLength(1);
  });
});
