import { defineConfig } from 'vite';
import { extensionConfig } from '../../vite.extension';

// dist/geo.js with its WASM beside it, and dist/geo.inline.js.
export default defineConfig(extensionConfig({
  dir: __dirname,
  name: 'geo',
  globalName: 'AlizarinGeo',
  wasm: 'alizarin_geo_wasm',
  napiPeer: '@alizarin/geo-napi',
}));
