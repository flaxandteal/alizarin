import { defineConfig } from 'vite';
import { extensionConfig } from '../../vite.extension';

// dist/linked-text.js with its WASM beside it, and dist/linked-text.inline.js.
export default defineConfig(extensionConfig({
  dir: __dirname,
  name: 'linked-text',
  globalName: 'AlizarinLinkedText',
  wasm: 'alizarin_linked_text_wasm',
  napiPeer: '@alizarin/linked-text-napi',
}));
