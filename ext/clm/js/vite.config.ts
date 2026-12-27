import { defineConfig } from 'vite';
import { extensionConfig } from '../../vite.extension';

// dist/clm.js with its WASM beside it, and dist/clm.inline.js.
export default defineConfig(extensionConfig({
  dir: __dirname,
  name: 'clm',
  globalName: 'AlizarinClm',
  wasm: 'alizarin_clm_wasm',
  napiPeer: '@alizarin/clm-napi',
}));
