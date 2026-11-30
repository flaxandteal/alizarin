/**
 * The TypeScript ORM's surface: each class in js/ and its public members
 * (methods, accessors and fields; not private, protected, `#`, `_`-prefixed
 * or `@internal`), read from the source with the TypeScript compiler, as the
 * Python side's are (orm_surface.py).
 *
 * Used by tests/ormParity.test.ts and, through this file's output, by
 * orm_manifest.py:
 *   node scripts/guards/orm_surface.mjs > /tmp/orm-ts.json
 */
import * as fs from "fs";
import * as path from "path";
import { fileURLToPath } from "url";
import ts from "typescript";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");

function members(node, file) {
  const out = new Set();
  for (const member of node.members) {
    const kind =
      ts.isMethodDeclaration(member) ||
      ts.isGetAccessor(member) ||
      ts.isSetAccessor(member) ||
      ts.isPropertyDeclaration(member);
    if (!kind || !member.name || ts.isComputedPropertyName(member.name) || ts.isPrivateIdentifier(member.name)) {
      continue;
    }
    if (ts.getCombinedModifierFlags(member) & (ts.ModifierFlags.Private | ts.ModifierFlags.Protected)) continue;
    // Shared between the ORM's own classes, so not `private`, but not API.
    if (ts.getJSDocTags(member).some((tag) => tag.tagName.text === "internal")) continue;
    const name = member.name.getText(file).replace(/^["']|["']$/g, "");
    if (!name.startsWith("_")) out.add(name);
  }
  return [...out].sort();
}

/** {class name: sorted public members}, over every module in js/. */
export function tsOrmSurface(dir = path.join(ROOT, "js")) {
  const surface = {};
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      Object.assign(surface, tsOrmSurface(full));
    } else if (entry.name.endsWith(".ts") && !entry.name.endsWith(".d.ts")) {
      const file = ts.createSourceFile(full, fs.readFileSync(full, "utf8"), ts.ScriptTarget.Latest, true);
      file.forEachChild((node) => {
        if (ts.isClassDeclaration(node) && node.name) surface[node.name.text] = members(node, file);
      });
    }
  }
  return Object.fromEntries(Object.entries(surface).sort(([a], [b]) => a.localeCompare(b)));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  console.log(JSON.stringify(tsOrmSurface(), null, 2));
}
