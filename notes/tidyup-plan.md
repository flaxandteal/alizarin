# Tidy-up plan (from 2026-11-30, after alpha.152)

Every known tidy-up across the bindings, in the order to do them. Tick items
off here as they land; finding ids are `PARITY-RESEARCH.md`'s.

## 1. Bookkeeping

- [x] Reclassify the `ecosystem:` reasons that don't hold (115 read; these 5
      didn't):
  - [x] Python `pseudoValue.toSnapshot`: bound (`to_snapshot`, core's
        snapshot with NAPI's runtime state; `test_pseudo_snapshot.py`).
  - [x] Python-only `pseudoValue.set_inner`, `pseudoList.add_value`: now
        `gap:` (Python's ORM builds its pseudo structures, `pseudos.py:273`,
        `:796`, where TS takes core's). Fix in 2.
  - [x] NAPI-only `mergeFromBusinessDataJson` and `NapiPrebuildExporter`:
        now `gap: … to deprecate and remove` (no callers found in `js/` or
        Rós Madair). The `deprecated` list takes free functions only, so
        their removal goes with 2's.
  - [x] `rscv` timings, `wasmSpan`: reworded as WASM-only diagnostics.
- [x] Mark findings fixed but not recorded: D-3, F-5, B-1..B-3 (by B-5,
      each checked on its cited fixture), C-1 (`_set_parent_pseudo`, tested).

## 2. API surface (before more consumers upgrade)

- [x] Signature guard for class methods: every method's parameters are in
      the manifest (`params`: 208 agree), and checked against each binding's
      declarations (153 WASM, 93 NAPI, 113 Python compared); the rest are
      properties.
- [x] The 53 methods whose parameters differed: 49 agree. Ids are required
      on every binding, the registry's graph methods take a registered
      graph's id, and Python takes JS's names. 4 remain gaps, all waiting on
      WASM taking an optional object (item 4): instanceWrapper's three display
      methods, and NAPI's extra `rdm_cache` on `getValueToResourcesIndex`.
- [x] The 42 method gaps: 32 bound, 5 reclassified as ecosystem (StaticGraph's
      `graphId` pair, `display` as `str()`, `to_dict` as `toJSON`, Python's
      `from_graph` with no graph object). WASM's 5 `push*` graph builders are
      deprecated instead, to remove (below).
- [x] The Python-only classes: `OntologyValidator` on every binding (JS's
      validated build is `buildGraphFromCsvWithOntology`); the semantic-child
      result removed, Python returning the child itself as JS does.
- [x] A-1, A-2 (Python ORM: wrap or give a reason): wrapped, `asTree` moved
      into core, the rest recorded in PARITY-RESEARCH. Found: TS's
      `keys`/`values`/`entries` can't work (fix or remove, with the removals).
- [x] A-5 (guard the ORM classes): `tests/orm-parity.json`, every ORM class
      and member on both sides, 51 gaps recorded with reasons.
- [x] The ORM manifest's 51 gaps, by the rule: anything kept is on both
      ORMs; anything no consumer or ORM uses is removed (to restore if
      needed); alizarin-only plumbing is `@internal`. 10 remain:
- [x] Card traversal on both ORMs: core's card structure and slugs, widget
      values the node view models on each instance's tile, editable;
      scenario `card-traversal.json`. Found and fixed on the way: card
      serialisation lost edited nodegroups' tiles.
- [x] TS's renderers (used by starches, coral-hav) to Python, through core:
      core's `markdown` makes the markup, each ORM walks its view models;
      shared expectations in `tests/data/view-models/rendered.json`. Found
      on the way: TS's `toObject` threw on NAPI.
- [x] Python's ORM to take core's pseudo lists and inners, as TS does
      (`set_inner`, `add_value` gaps from 1): it already read them; the
      Python-only build paths are removed. `addPseudo` / `add_pseudo` are
      removed by the rule: nothing called them, and TS's nested a
      collector's list inside the cached array.
- [x] Scheduled removals, done now by the rule (unused by any consumer or
      binding: remove, and restore if needed): NAPI `buildGraphFromCsvs`,
      `buildBusinessDataFromCsv`, `mergeFromBusinessDataJson`,
      `NapiPrebuildExporter`; Python `matches_semantic_child`; Rust's
      `#[deprecated]` aliases in `graph/computed_tiles.rs`; WASM's graph
      `push*` builders.

## 3. Decisions needed

Decided 1 Dec 2026:

- [x] G-7: list view models' string form: core's display join, `, `, on
      every binding, base and extension lists alike.
- [x] A-4: `getChildren(direct)` is a stub on both sides: remove the
      parameter (nothing passes it). Done further: `getChildren` and
      `getLength` could only give `[]` and 0, so both went.
- [x] One child-matching rule (`matches_semantic_child` vs `entry_matches`):
      measured (B-13): they differ only on empty children, and visibly only
      where a group has no tiles (the tree's blank `[{}]`/`{}`, which Arches
      never writes). The blanks also carry orphaned child tiles, which the
      CSV loader and permission filtering make. Decided 2 Dec 2026, in order:
  - [x] The CSV business-data loader makes the ancestor tiles.
  - [x] A tile dropped for permissions takes its subtree with it
        (tree→tiles, loads and merges, `prune_to_permitted`). A merge looks
        for parents among the tiles already loaded; one not loaded yet
        counts as permitted. `ensure_nodegroup`'s own per-tile filter
        (`instance_wrapper_core.rs:619`) is still per tile, over tiles the
        load already filtered.
  - [x] Reads: an empty group is absent from every tree (its placeholder
        left out); orphans with no `parenttile_id` stay nested under a
        tile-less group, which the ORM now reaches too (revised: they are
        real Arches data, B-13); a missing parent tile fails strict
        tiles→tree. Golden `nested:*`, scenario `nested-groups.json`.
  - [x] A load warning for orphans. Decided (13 Dec 2026): a check, not a
        warning. `orphanedTiles` / `orphaned_tiles` on every binding (core's
        `orphaned_tiles`); reads stay silent, with no diagnostics channel.
        Golden `orphans`.
  - [x] Python's `SemanticViewModel.for_json` doesn't cascade, and its
        `__str__` returns a coroutine (found on the way). TS had both too;
        fixed on both ORMs, the string form an identity (`[alias]`).
  - [x] The merge (13 Dec 2026): `matches_semantic_child` is the tree's
        rule (`matches_tile_filter`) plus a value check; no difference over
        3.4M measured comparisons, the old rule's extra cases in no data.
- [x] Which release the removals land in: they shipped in alpha.152/153.
- [x] J-1: `latest` stays as it is until 2.0 is stable; 2.0 installs with
      `@alpha`, as the docs say. (Reconsidered: moving `latest` to alphas
      would mean publishing as `latest`, since Trusted Publishing can't run
      `npm dist-tag`, and would call the alphas stable.)

## 4. Correctness gaps

- [x] The domain-value CSV cell lookup (kept its old lookup in the concept
      rework; flawed). Now from the node's own options, id or text.
- [x] An un-awaited attribute chain used as a string fails loudly on both
      ORMs (it gave `[object Promise]` / `<coroutine …>`).
- [x] G-15: clm's bare-UUID reference displays differently across the C ABI
      (no resolver passed). One renderer; marker resolution by pointer with
      the node config (ABI 9), measured.
- [x] A JS helper to load the collections a tree needs (`RDM.resolveLabels`'
      lazy loading went). `RDM.loadCollectionsForTree` (TS and Python), over
      core's `collections_for_tree_json` (`collectionsForTree` on each
      binding), into the global cache tree to tiles reads.
- [x] WASM's cache methods can't take the global cache (no `Option<&T>` in
      wasm-bindgen): document, or design around it. That would close the
      last 4 signature gaps from 2 (`serializeCardDisplay`,
      `serializeRootCardsDisplay`, `toDisplayJson`, `getValueToResourcesIndex`).
      Decided (13 Dec 2026): documented, as ecosystem (still no `Option<&T>`
      at wasm-bindgen 0.2.104; the ORM passes the global caches). The
      support matrix says so; the manifest's reasons are `ecosystem:`.
- [x] B-7: NAPI `parseStaticResources` ~10× `JSON.parse`. Now 2.7×, level
      with WASM (14 Dec 2026): native builds at opt-level 3 (WASM keeps
      `"s"` through `release-wasm`), 2-33% across the NAPI benchmarks; and
      NAPI's resources are `NapiStaticResource` handles, as WASM's, not
      plain objects (breaking, in the CHANGELOG). mimalloc tried and dropped
      (slower on small calls). Found on the way: B-17 (WASM's
      `mergeFromResources` consumed its arguments), fixed 15 Dec 2026.

## 5. Tests and guards

- [x] D-2 (assert presence first; done), D-5 (geo Python tests; done), G-2
      (7 test files the NAPI config excludes; done, on the static wrappers,
      phase 3d), G-3 (geo validation and folding; done, `geo.test.ts` and
      `test_geo.py`).
- [x] C-5: tsc and mypy in CI against baselines (done); with C-2 (`.pyi`
      stubs; done, generated from the build), C-3/C-4 (duplicate TS
      interfaces; done, tsc 68 → 48), C-6 (done, mypy 48 → 43), and mypy
      to zero with `py.typed` (done, 43 → 0; baseline empty).
- [ ] B-6: more real fixtures. Done: arches-her's graphs (Monument kept),
      resources made against Monument, three fixes; checked in place against
      a client's real Arches export (not in the repo): B-14 and the outer
      node fix. Left: a publishable real export.
- [x] Lint: 27 clippy errors in test code (`--tests` only), 46 allowed eslint
      warnings, `scripts/` unlinted. Clippy runs with `--all-targets` in CI,
      pre-commit and `check-ext-rust.sh` (33 fixed; NAPI's `#[napi]`
      functions allowed dead in test builds only); eslint has no warnings left
      and covers `scripts/` (Node globals); ruff already covered them.

## 6. Docs

- [x] H-1, H-2 (stale comments). Fixed 14 Dec 2026.
- [x] G-5 (extension rows in the support matrix; generated, checked in CI).

## 7. Release and infrastructure

- [x] J-2 (Python extension sdists), J-3 (docs' pins checked in CI,
      rewritten by `sync-version.sh`). Done 20 Dec 2026.
- [ ] Dependabot: open alerts on `main`. Fixed on `release/2.0` (npm, and
      pyo3 0.29 in d1b6630e); they close when 2.0 merges to `main`.
- [x] Delete the `CARGO_REGISTRY_TOKEN` secret (gone; crates.io publishes
      by OIDC). Revoking the old token on crates.io is the owner's.
- [ ] Local: `target/` (37G), the untracked handoffs. F-8's venv is gone.

## 8. Rós Madair

- [x] Take tiles by value in `hydrate_tiles_with_labels` (~10%). Core has
      taken them since alpha.152 (`4e75b1f`); the change left is RM's own
      signature, given in `notes/rm-handoff-alpha155.md` section 6.
- [x] A handoff for alpha.152. Overtaken: the alpha.155 one (`a935e40`).
- [x] RM's branch-graft hand-off (`docs/alizarin-handoff-branch-graft.md`
      in RM), decided 3-4 Dec 2026:
  - [x] Validation (1, 3, 8, 11): the validator reaches grafts and edges;
        `strict_ontology`; core's `apply_mutations_from_json_validated` (no
        binding wraps it yet: a follow-up); CRM primitives as literal
        classes.
  - [x] Graft identity, one breaking commit: branches get their own id
        namespace, `"branch"` (4); grafted ids salted by the attach node and
        `alias_suffix`, the same branch at the same node refused (2);
        `MutatorOptions.alias_clash: Rename | Refuse`, the root included (5);
        content-hash publication marks for branches, the branch graph id on
        the graft root's nodegroup (`sourcebranch_graph_id`) (6); a public,
        stable `grafted_id` (7); `alias_suffix` documented (9). Not bound:
        `grafted_id` and `apply_mutations_from_json_validated` are core-only
        (RM calls Rust); binding them is a follow-up.
  - [x] `AddNode` sets `grouping_node_id` (Arches 8.0's
        `NodeGroup.grouping_node`, `nodegroupid` by construction); it is
        `None` today outside grafts. Changes every built graph's output.
  - [x] A warning when one resource id composes under two models (10); an
        error when strict.
  - [x] The reply in RM's hand-off (its "Reply from alizarin (4 Dec
        2026)", uncommitted in RM).
- [x] RM's realign hand-off (`docs/alizarin-handoff-realign.md`, RM branch
      `docs/alizarin-handoff-realign`, 5 Dec 2026):
  - [x] 3: `UpdateNode` / `ChangeNodeType` re-check the node's links (and
        set a property on the edge too).
  - [x] 6: alias is identity (`added_node_id`), `NodeDefinition` and its
        fingerprint. Core only; binding them is with `grafted_id`'s.
  - [x] 4: check what link and term fields point at: core's stores (graph
        registry, `ConceptSources`) with the caller's ahead of them; unknown
        refused under strict; clm through its `collection_id`.
  - [x] Found on the way: validated builds copied the ontology validator
        per call (≈29 ms with the CRM); now shared (`Arc`).
  - [x] 1, 2, 5: data rules for mutations; move and retire; term-list edits
        as mutations, relabel-stable concept ids. A design note first.
        Built: phase 1 (`d8e3615`, `8f826bd`), moving (`da28345`,
        `3b0ed8c`), `Convert` (`14d1cf3`), term lists (`c51f648`,
        `4ee2c71`, `fa5fbd9`).
  - [x] The reply in RM's hand-off ("Reply from alizarin (6 Dec 2026)",
        and "Update from alizarin (13 Dec 2026)" once built; uncommitted in
        RM).
- [x] Card trees as the primary addressing, over the flat alias namespace
      (from the hand-off discussion: a clash in aliases is a storage
      artefact authors shouldn't manage). Decided (13 Dec 2026): a 2.x
      direction, no code now. Aliases stay the storage key and the address
      every binding takes; card-tree paths come later as a layer over them,
      starting from `cards_to_tree`, whose positions are unique where
      aliases need not be. Meanwhile a clash is renamed (`_n1`) or refused
      (`alias_clash: Refuse`).

Not here: spans bindings and rollups (`notes/spans-scope.md`), feature work.
