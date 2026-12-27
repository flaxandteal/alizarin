import { defineConfig } from 'vite';
import { extensionConfig } from '../../vite.extension';

// dist/datetime.js with its WASM beside it, and dist/datetime.inline.js.
export default defineConfig(extensionConfig({
  dir: __dirname,
  name: 'datetime',
  globalName: 'AlizarinDatetime',
  wasm: 'alizarin_datetime_wasm',
  napiPeer: '@alizarin/datetime-napi',
}));
