/**
 * ORM parity: the TypeScript ORM (js/) has exactly the classes and public
 * members tests/orm-parity.json lists for it, and everything one side lacks
 * is explained there (ecosystem or gap), so a member added on one side only
 * fails here until it is paired or given a reason. Python checks the same
 * manifest in crates/alizarin-python/tests/test_orm_parity.py.
 * scripts/guards/orm_manifest.py rebuilds it.
 */
import { describe, expect, test } from "vitest";
import { tsOrmSurface } from "../scripts/guards/orm_surface.mjs";
import manifest from "./orm-parity.json";

const classes = Object.entries((manifest as any).classes) as [string, any][];
const surface = tsOrmSurface();

describe("ORM parity [TypeScript]", () => {
  test("exactly the listed classes", () => {
    const listed = classes.map(([, spec]) => spec.ts).filter((name) => name !== null).sort();
    expect(Object.keys(surface).sort()).toEqual(listed);
  });

  // A class one side lacks is explained once, as a whole: its members aren't listed.
  test("each class both sides have has exactly the listed members", () => {
    const wrong = classes.flatMap(([key, spec]) => {
      if (spec.ts === null || spec.python === null) return [];
      const listed = spec.members.map((m: any) => m.ts).filter((name: string | null) => name !== null).sort();
      return JSON.stringify(surface[spec.ts]) === JSON.stringify(listed)
        ? []
        : [`${key}: ${JSON.stringify(surface[spec.ts])}, not ${JSON.stringify(listed)}`];
    });
    expect(wrong).toEqual([]);
  });

  test("everything one side lacks is explained", () => {
    const unexplained = classes.flatMap(([key, spec]) => {
      const missing = (["ts", "python"] as const).filter((side) => spec[side] === null);
      if (missing.length) return missing.filter((side) => !spec.why?.[side]).map((side) => `${key}: ${side}`);
      return spec.members.flatMap((m: any) =>
        (["ts", "python"] as const)
          .filter((side) => m[side] === null && !/^(ecosystem|gap): ./.test(m.why?.[side] ?? ""))
          .map((side) => `${key}.${m.ts ?? m.python}: ${side}`),
      );
    });
    expect(unexplained).toEqual([]);
  });
});
