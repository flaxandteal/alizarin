import { defineConfig } from 'vite';
import { extensionConfig } from '../../vite.extension';

// dist/filelist.js with its WASM beside it, and dist/filelist.inline.js.
export default defineConfig(extensionConfig({
  dir: __dirname,
  name: 'filelist',
  globalName: 'AlizarinFilelist',
  wasm: 'alizarin_filelist_wasm',
  napiPeer: '@alizarin/filelist-napi',
}));
