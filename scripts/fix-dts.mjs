#!/usr/bin/env node

/**
 * Post-build script: the declarations tsc writes to dist/ import wasm-pack's
 * `../pkg/alizarin`, which the package doesn't ship (`files: ["dist"]`).
 * Copies pkg/alizarin.d.ts (self-contained) to dist/pkg/alizarin.d.ts and
 * points each import at that copy, so consumers get the real types.
 */

import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'fs';
import { dirname, join, relative, resolve } from 'path';
import { fileURLToPath } from 'url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const distDir = join(root, 'dist');
const source = join(root, 'pkg', 'alizarin.d.ts');
const target = join(distDir, 'pkg', 'alizarin.d.ts');

if (!existsSync(source)) {
  console.error(`[fix-dts] ${source} not found — build the WASM first`);
  process.exit(1);
}
mkdirSync(dirname(target), { recursive: true });
copyFileSync(source, target);

// `from "../pkg/alizarin"`, `from '../../pkg/alizarin'`, `import("../pkg/alizarin")`.
const pkgImport = /(["'])(?:\.\.\/)+pkg\/alizarin(?:\.js)?\1/g;

function* declarations(dir) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (path !== dirname(target)) yield* declarations(path);
    } else if (entry.name.endsWith('.d.ts')) {
      yield path;
    }
  }
}

let rewritten = 0;
for (const file of declarations(distDir)) {
  const text = readFileSync(file, 'utf8');
  let spec = relative(dirname(file), target).replace(/\\/g, '/').replace(/\.d\.ts$/, '');
  if (!spec.startsWith('.')) spec = `./${spec}`;
  const fixed = text.replace(pkgImport, (_, quote) => `${quote}${spec}${quote}`);
  if (fixed !== text) {
    writeFileSync(file, fixed);
    rewritten += 1;
  }
}
console.log(`[fix-dts] copied pkg/alizarin.d.ts to dist/pkg/, rewrote ${rewritten} declaration file(s)`);
