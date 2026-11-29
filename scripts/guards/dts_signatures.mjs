/**
 * Each exported function's parameters, from a binding's TS declarations
 * (`pkg/alizarin.d.ts`, `crates/alizarin-napi/index.d.ts`): `[name, optional]`
 * pairs, the name snake_case, optional only when TS marks it `?` (a required
 * `T | null` takes null but is still positional). Used by binding_surface.mjs
 * (for scripts/guards/binding_manifest.py) and
 * tests/dual-backend/bindingParity.test.ts, which checks them.
 *
 * @param {string} dts - the declarations' text
 * @param {string} prefix - `export function` (WASM) or `export declare function` (NAPI)
 * @returns {Record<string, [string, boolean][]>}
 */
export function signatures(dts, prefix) {
  const out = {};
  const pattern = new RegExp(`^${prefix} (\\w+)\\(([^;]*?)\\)\\s*:`, 'gm');
  for (const [, name, params] of dts.matchAll(pattern)) {
    const args = [];
    let depth = 0;
    let current = '';
    for (const ch of params) {
      if ('<({['.includes(ch)) depth += 1;
      if ('>)}]'.includes(ch)) depth -= 1;
      if (ch === ',' && depth === 0) {
        args.push(current);
        current = '';
      } else {
        current += ch;
      }
    }
    if (current.trim()) args.push(current);
    out[name] = args.map((arg) => {
      const label = arg.split(':')[0].trim();
      const snake = label.replace(/\?$/, '').replace(/(?<=[a-z0-9])(?=[A-Z])/g, '_').toLowerCase();
      return [snake, label.endsWith('?')];
    });
  }
  return out;
}
