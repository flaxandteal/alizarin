#!/usr/bin/env node

/**
 * Smoke test of the package as published: `npm pack` (or the tarball given
 * as the first argument), unpacked into a scratch consumer, then
 *   - imported from Node, each entry point, with the WASM initialised;
 *   - type-checked by tsc, strict and without skipLibCheck, so a shipped
 *     declaration that imports a missing file fails;
 *   - checked to have no `require` entry that points at a missing file.
 * Vitest imports js/ directly, so it can't catch any of these.
 */

import { execFileSync } from 'child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'fs';
import { tmpdir } from 'os';
import { dirname, join, resolve } from 'path';
import { fileURLToPath } from 'url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const work = mkdtempSync(join(tmpdir(), 'alizarin-pack-smoke-'));
const run = (cmd, args, opts = {}) =>
  execFileSync(cmd, args, { stdio: ['ignore', 'pipe', 'inherit'], encoding: 'utf8', ...opts });

let failed = false;
const fail = (message) => {
  console.error(`[pack-smoke] FAIL: ${message}`);
  failed = true;
};

try {
  let tarball = process.argv[2] && resolve(process.argv[2]);
  if (!tarball) {
    const name = run('npm', ['pack', '--silent', '--pack-destination', work], { cwd: root }).trim().split('\n').pop();
    tarball = join(work, name);
  }

  const consumer = join(work, 'consumer');
  const pkgDir = join(consumer, 'node_modules', 'alizarin');
  mkdirSync(pkgDir, { recursive: true });
  run('tar', ['-xzf', tarball, '-C', pkgDir, '--strip-components=1']);
  // The package's dependencies (and tsc) from the repo's install.
  for (const entry of readdirSync(join(root, 'node_modules'))) {
    if (entry !== 'alizarin' && !entry.startsWith('.')) {
      symlinkSync(join(root, 'node_modules', entry), join(consumer, 'node_modules', entry));
    }
  }
  writeFileSync(join(consumer, 'package.json'), JSON.stringify({ name: 'smoke', private: true, type: 'module' }));

  // Every file the manifest names exists.
  const manifest = JSON.parse(readFileSync(join(pkgDir, 'package.json'), 'utf8'));
  const targets = [manifest.main, manifest.module, manifest.types];
  const walk = (v) => (typeof v === 'string' ? targets.push(v) : v && Object.values(v).forEach(walk));
  walk(manifest.exports);
  for (const t of targets.filter(Boolean)) {
    if (!existsSync(join(pkgDir, t))) fail(`package.json names ${t}, which the tarball lacks`);
  }

  // Import each entry point and initialise the WASM.
  writeFileSync(
    join(consumer, 'import.mjs'),
    `import * as alizarin from 'alizarin';
import 'alizarin/full';
import 'alizarin/validation';
await alizarin.wasmReady;
for (const name of ['GraphManager', 'RDM', 'wasmReady', 'setBackend']) {
  if (!(name in alizarin)) throw new Error('alizarin lacks ' + name);
}
console.log('[pack-smoke] import: ok (' + Object.keys(alizarin).length + ' exports)');
`,
  );
  try {
    process.stdout.write(run(process.execPath, ['import.mjs'], { cwd: consumer }));
  } catch {
    fail('importing the packed package failed');
  }

  // Type-check a consumer against the shipped declarations.
  writeFileSync(
    join(consumer, 'consumer.ts'),
    `import { GraphManager, RDM, wasmReady } from 'alizarin';
import { validateGraphLoading } from 'alizarin/validation';
export async function smoke(): Promise<void> {
  await wasmReady;
  const managers: GraphManager[] = [];
  void managers;
  void RDM;
  void validateGraphLoading;
}
`,
  );
  writeFileSync(
    join(consumer, 'tsconfig.json'),
    JSON.stringify({
      compilerOptions: {
        strict: true,
        noEmit: true,
        skipLibCheck: false,
        // As a bundler (Vite, webpack) resolves. `nodenext` fails until the
        // declarations' relative imports carry `.js` extensions.
        module: 'esnext',
        moduleResolution: 'bundler',
        target: 'es2022',
        // wasm-bindgen's declarations use Symbol.dispose.
        lib: ['es2022', 'esnext.disposable', 'dom'],
        types: [],
      },
      files: ['consumer.ts'],
    }),
  );
  // Fails on a declaration that can't be resolved (a missing file or module)
  // and on any error in the consumer's own code. Other errors inside the
  // shipped declarations are counted, not failed: the strict-tsc work
  // (tsconfig.build.json's noCheck) is still open.
  let output = '';
  try {
    run(process.execPath, [join(root, 'node_modules', 'typescript', 'bin', 'tsc'), '-p', 'tsconfig.json'], {
      cwd: consumer,
    });
  } catch (e) {
    output = String(e.stdout ?? '');
  }
  const errors = output.split('\n').filter((line) => / error TS\d+/.test(line));
  const fatal = errors.filter((line) => /^consumer\.ts|error TS(2307|2834|2835|2306):/.test(line));
  if (fatal.length) {
    fatal.forEach((line) => console.error(line));
    fail("the shipped declarations don't resolve, or the consumer doesn't type-check");
  } else {
    const known = errors.length ? ` (${errors.length} known error(s) inside the declarations)` : '';
    console.log(`[pack-smoke] types: ok${known}`);
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}

if (failed) process.exit(1);
console.log('[pack-smoke] ok');
