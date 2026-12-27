// Full build: alizarin core + all extension datatypes in a single bundle.
// Extensions import from 'alizarin' which is aliased (via vite.config.js)
// to ./main.ts, ensuring a single shared module instance.

export * from './main';

// Side-effect imports: these register custom datatypes and display serializers.
// Their inline entries, so the extensions' WASM is in this bundle (core's
// externalize-wasm plugin would otherwise point their glue at core's file).
import '../ext/filelist/js/src/inline';
import '../ext/clm/js/src/inline';
