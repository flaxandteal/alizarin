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
    out[name] = parameters(params);
  }
  return out;
}

/**
 * Each exported class's methods' parameters, instance and static, as
 * {@link signatures} gives a function's: constructors, getters and setters
 * left out, as the manifest's operations leave them out.
 *
 * @param {string} dts - the declarations' text
 * @returns {Record<string, Record<string, [string, boolean][]>>}
 */
export function methodSignatures(dts) {
  const out = {};
  // A class's body runs to the first `}` at the start of a line.
  const classes = /^export (?:declare )?class (\w+)[^{\n]*\{\n([\s\S]*?)^\}/gm;
  for (const [, cls, body] of dts.matchAll(classes)) {
    const methods = {};
    // One line each: NAPI's have no `;`, and a constructor no return type,
    // so a match must not run on into the next declaration.
    const method = /^[ \t]+(?:static[ \t]+)?(\w+)\(([^;\n]*?)\)[ \t]*:/gm;
    for (const [, name, params] of body.matchAll(method)) {
      if (name === 'constructor') continue;
      methods[name] = parameters(params);
    }
    out[cls] = methods;
  }
  return out;
}

/** A parameter list's `[snake_name, optional]` pairs, split at top-level commas. */
function parameters(params) {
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
  return args.map((arg) => {
    const label = arg.split(':')[0].trim();
    const snake = label.replace(/\?$/, '').replace(/(?<=[a-z0-9])(?=[A-Z])/g, '_').toLowerCase();
    return [snake, label.endsWith('?')];
  });
}
