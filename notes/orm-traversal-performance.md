# ORM traversal: child-node maps and where the rest of the time goes

Status: **steps 1, 2, 3, 4, 7, 9 and 10 done**: a full traversal ~4.5×
faster on one tile per nodegroup (~1 ms → 0.21–0.24 ms per resource), and
linear rather than quadratic in tiles per nodegroup (1,540 tiles: 90 ms →
10.6 ms). Step 5 done too, and step 11's match, then the rationalisation
(2026-11-29), and step 12 with 8 (2026-11-30): tiles to tree ~24–33 → 11–15
µs a tile. Nothing planned.

## What was measured

`crates/alizarin-core/tests/child_nodes_bench.rs` (ignored by default):

    cargo test --release -p alizarin-core --test child_nodes_bench -- --ignored --nocapture

A full ORM traversal, as every binding's ORM does it (from the root, each
node's semantic children through `get_all_semantic_child_values`, recursing
into semantic nodes), over the largest model in `tests/data` (Heritage Item:
439 nodes, 39 nodegroups), one resource with a tile in every nodegroup.
Two runs, 2026-11-25:

| | per resource / per call |
|---|---|
| full traversal | 1.05–1.08 ms (292 values, 381 child-map builds) |
| child map, `HashMap` build (today) | 237–241 ns |
| child map, `BTreeMap` build | 183–185 ns |
| child map, cached `Arc` | 21–22 ns |
| child-map builds' share of a traversal | ~91 µs (8–9%) |

Per-call figures are over the 218 nodes with children, the ones a traversal
builds maps for. At a million resources of this model: a traversal of ~18
minutes, ~90 s of it child maps.

## Findings

1. **`ModelAccess::get_child_nodes` builds a fresh map on every call**
   (`instance_wrapper_core.rs:190`): walks the node's edges, clones each alias
   `String`, inserts. It runs whenever a pseudo node is made.
2. **It's called quadratically.** `get_all_semantic_child_values` builds the
   map, then calls `get_semantic_child_value` per child, each of which builds
   it again, and then finds the child with a linear `.values().find(…)` rather
   than a lookup (`instance_wrapper_core.rs:1803`). 381 builds for 292 values.
3. **A `BTreeMap` costs about the same as the `HashMap` here.** The first
   run's "23% cheaper" was wrong: it timed core's `get_child_nodes` (which
   also cloned the edge list, a `Vec<String>`, on every call) against the
   benchmark's own build into a `BTreeMap`. Like for like, the same build into
   each, three runs: `HashMap` 170 ns, `BTreeMap` 180–183 ns (~6% more,
   ~4 µs of a ~950 µs traversal). The maps are small (one node's children;
   mean 2, max 22 in Heritage Item). It makes every key list sorted by
   construction. The edge-list clone was ~40 ns a call, more than the map
   type; it is gone (step 1).
4. **Key lists reach users unsorted today**, against the output-parity rule:
   `childNodeAliases` on WASM, NAPI and Python, and NAPI's
   `getChildNodeAliases` (all from these `HashMap`s), and WASM's
   `getRegisteredExtensionHandlers` (a `HashMap` in a thread-local). Nothing
   lints for it: `tests/sourceParity.test.ts` rule 5 covers serialised
   `HashMap` fields only.
5. **~91% of the traversal is elsewhere**: ~3.3 µs per value. Profiled (step
   4, below): it is mostly copying.

## What stays a `HashMap`

Large maps: the graph registry, per-graph node indexes (by id, by alias), the
resource registry. At a million UUID keys a `BTreeMap` lookup is ~20
comparisons over 6–8 tree nodes, likely cache misses each, against one hash
and one or two misses: an estimated 2–4× slower on the hottest maps. Sort
those only when listing (`sorted_serde::sorted_keys`), and paginate large
listings.

Tile `data` is already a `BTreeMap` (for deterministic serialisation). A
`BTreeMap` with any entry allocates a full 11-slot leaf (~630 bytes for
`String` → `Value`), against ~250 for a 3-entry `HashMap`. Fine while tiles
load lazily per resource; if resident tile memory ever matters, a sorted
`Vec<(String, Value)>` gives the same order at ~56 bytes an entry. Measure
first.

## Steps

1. **Done: `BTreeMap` for child-node maps**, as core's `ChildNodes` alias
   (`PseudoNodeCore.child_nodes`, `ModelAccess::get_child_nodes`,
   `GraphModelAccess::get_child_nodes`, NAPI's `getChildNodes`), and
   `get_child_nodes` borrows the edge list rather than cloning it. The
   bindings' `childNodeAliases` and `getChildNodeAliases` are sorted on all
   three; `resourceModelWrapper.test.ts` (WASM, NAPI) and
   `test_node_view_model.py` check the order. Measured after, three runs:
   `get_child_nodes` 184–202 ns, the same as the plain `BTreeMap` build;
   traversal 0.92–1.04 ms (noise between runs here is ~10%).
2. **Done: look the child up, don't scan**: `get_semantic_child_value` uses
   `child_nodes.get(alias)`.
3. **Done: child maps computed once per graph node and shared.**
   `ModelAccess::get_child_nodes` returns `Arc<ChildNodes>` (the default
   still builds one per call); `GraphModelAccess` builds every node's in
   `build_indices`, from the same nodes and edges indices the default reads,
   and `invalidate_caches` drops them with those. Every way its graph
   changes (`set_graph`, `set_graph_nodes`/`_edges`/`_nodegroups`,
   `prune_graph`) goes through `invalidate_caches`, so the maps are exactly
   as fresh as the indices they were derived from per call before;
   `get_child_nodes_follows_a_changed_graph` checks it. A map already handed
   out keeps the graph it was taken from, as any `Arc` of the old indices
   does. `LayeredGraph` is not involved: it implements `GraphLookup`, not
   `ModelAccess`, has its own `OnceLock` indices, and a layer is added or
   removed by making a new one (`with_overlay`, `without_overlay`), never by
   changing one. WASM's `ResourceModelWrapperCore` delegates to its
   `GraphModelAccess`. `PseudoNodeCore.child_nodes` is the shared `Arc`.
   Measured after, three runs: `get_child_nodes` 24–25 ns (from ~200);
   traversal **0.25–0.26 ms** per resource (from 0.45–0.51).
4. **Done: profile.** `BENCH_RESOURCES=3000`, built with
   `RUSTFLAGS="-C force-frame-pointers=yes"` (DWARF unwinding lost most
   callers), `perf record -e cycles:u --call-graph fp`, 31,640 samples;
   callees aggregated from `perf script` (frame below the function). Shares
   of all samples:

   | | |
   |---|---|
   | `get_all_semantic_child_values` (inclusive) | 71% |
   | → `get_semantic_child_value` (inclusive) | 56% |
   | → → **deep copy of each matching tile** (`Arc::new(tile.clone())`, its `data` `BTreeMap` cloned) | **~23%** |
   | → → `get_child_nodes` | 12% (16% with its other caller) |
   | → → `semantic_child_tile_ids` | 6% |
   | → → dropping the copies | 4% |
   | the benchmark's own walk (outside core) | ~20% |
   | flat: `malloc`/`free` and friends | ~40% |

   `get_semantic_child_value` (`instance_wrapper_core.rs:1834-1839`) hands
   each pseudo value `Arc::new(tile.clone())`: the store holds tiles by value
   (`TileStore = IndexMap<String, StaticTile>`), so every read of a child
   copies every matching tile, all its nodes' values with it, and a tile in
   a nodegroup of k nodes is copied k times per traversal. Beside it, the
   child's edge list is cloned per call (`:1849`) and again per value
   (`:1864`).
7. **Done: tiles shared, not copied.** `TileStore = IndexMap<String,
   Arc<StaticTile>>`: a pseudo value takes `Arc::clone`, as do
   `values_from_resource_nodegroup` and `make_pseudo_value`, and a
   `ResourceEdit`'s all-or-nothing snapshot is now a copy of `Arc`s. An edit
   can't write through an `Arc`, so the one in-place write (`ResourceEdit::set_value`)
   copies the tile, changes it, and stores the new one, as before; the
   compiler found every site (about 20, in `instance_wrapper_core.rs`,
   `resource_edit.rs` and WASM's `getTile`). APIs returning owned tiles
   (`resolve_and_filter_tiles`, descriptors, `derive_on_load`'s provider
   input) copy out, as they did. Measured after, three runs: traversal
   **0.45–0.51 ms** per resource, from 0.92–1.08 ms: about 2×, more than the
   copy's 23% share, since the allocation churn of making and freeing the
   copies went with it. All suites unchanged.
8. **Done (2026-11-30, step 12): no per-value edge-list copies**:
   `PseudoValueCore`'s child node ids are a shared `Arc<[String]>`.

   Order by measured size: 7, then 3 (with 2), then 8. Re-run the benchmark,
   and the profile, after each.
9. **Done: a child read takes its tiles, not their ids.** Re-profiled at
   0.25 ms: `semantic_child_tile_ids` was ~20% (an intermediate `Vec` of
   candidate ids, then each match's id `String` cloned, then each looked up
   again by the caller). `semantic_child_tiles` returns the matching
   `(id, &Arc<StaticTile>)`s, sorted as before; the id version wraps it for
   `find_semantic_children`. Traversal **0.21–0.24 ms** (from 0.25–0.26).
   The other ~20% at that profile is building the pseudo values, mostly
   their child-id list copies: step 8.
10. **Done: a child read no longer scans its whole nodegroup.** It filtered
    every tile of the child's nodegroup for the given parent, so reading the
    children of each of N parent tiles was O(N²).
    `child_reads_scale_with_tiles_per_nodegroup` (k tiles in each
    cardinality-n nodegroup, round-robin over their parents) measured it:

    | k | tiles | values | before | after |
    |---|---|---|---|---|
    | 10 | 210 | 2,002 | 2.38 ms (1.19 µs/value) | — |
    | 20 | 400 | 3,902 | 7.18 ms (1.84) | 2.78 ms (0.71) |
    | 40 | 780 | 7,702 | 24.3 ms (3.15) | 5.36 ms (0.70) |
    | 80 | 1,540 | 15,302 | 90.0 ms (5.88) | 10.6 ms (0.69) |
    | 160 | 3,060 | 30,502 | 363 ms (11.9) | 21.2 ms (0.70) |

    The wrapper keeps a child tile index (nodegroup → parent tile →
    positions in its `nodegroup_index` list), built on the first read and
    dropped by `tiles_changed`, which every writer of the tiles calls
    (`load_tiles`, `merge_tiles` and so `apply_tile_delta`,
    `derive_on_load`, `prune_to_permitted`, `release`, `set_lazy`). Reads
    take as candidates the parent's own tile (same nodegroup), or the tiles
    under the parent tile or under none (or, for a collector read with no
    parent tile, the nodegroup's all), merged in load order;
    `matches_semantic_child` still decides, unchanged. Debug builds also run
    the old scan and assert the two agree: core's tests, and the scaling
    benchmark in debug at every k, pass with it. The bindings' own "empty
    store for a lazy wrapper" moved into core's `set_lazy` (Python's never
    had it), so no binding writes the store directly.
11. **Next: the tiles-to-tree path has the same quadratic read** (and Rós
    Madair hydrates through it, not the ORM wrapper). `resource_tiles_to_tree`
    builds one pseudo list per alias from all the resource's tiles
    (`build_pseudo_cache_from_tiles`), then for each parent tile
    `semantic_to_json` filters the child alias's whole list with
    `matching_entries`. `tiles_to_tree_scales_with_tiles_per_nodegroup`:

    | k | tiles | per resource | per tile |
    |---|---|---|---|
    | 10 | 210 | 5.0 ms | 24 µs |
    | 20 | 400 | 10.3 ms | 26 µs |
    | 40 | 780 | 24.5 ms | 31 µs |
    | 80 | 1,540 | 62.8 ms | 41 µs |
    | 160 | 3,060 | 157 ms | 51 µs |

    Two parts: the per-tile cost grows with k (the quadratic match), and it
    starts high (~24 µs a tile, against ~0.7 µs a value read through the
    wrapper).

    **Done: the match.** `VisitorContext.matches` (`ChildMatchIndex`) holds
    each long list's entries by parent tile, own tile id, and "no tile or
    tile id", built on first use and shared with child contexts; lists up to
    32 entries are scanned as before. `PseudoListLike::matching_entries_at`
    applies each list type's own rule and order to the candidates (core's,
    and WASM's, which also sorts by sortorder), and each type's
    `matching_entries` is now that over every position, so they can't
    differ. Tiles under no tile are candidates only where
    `matches_tile_filter`'s fallback can accept them (a parent in another
    nodegroup): the first version took them always, which kept a top-level
    multi-valued nodegroup's reads quadratic. Debug builds run the scan too
    and assert the same entries in the same order: core's tests and the
    benchmark at every k pass with it. Measured, two runs each:

    | tiles | before | after |
    |---|---|---|
    | 210 | 24 µs/tile | 27–29 |
    | 400 | 26 | 30–31 |
    | 780 | 31 | 34–35 |
    | 1,540 | 41 | 35–38 |
    | 3,060 | 51 | 39–41 |

    Near-flat now, but the gain is modest (15–25% from ~1,000 tiles; a few
    hundred tiles are ~15% slower, the index's own cost, which the scan
    threshold didn't recover): **the constant is the cost here, not the
    match.** Profile after (k = 80): `to_json_generic`'s walk 55%, of which
    the matching ~15%; `build_pseudo_cache_from_tiles` 28.5% (a deep copy of
    every tile into an `Arc`, a child-id list per value, `PseudoListCore::merge`
    per value); dropping the cache's tables 7.7%; hash-key comparisons
    (`memcmp`) ~13% inline in the walk. Next: the cache build (share the
    caller's tiles rather than copy them; one child-id list per node), then
    re-profile the walk. **Parked (2026-11-27)**: rationalise first (below).
    Rós Madair picks both up by moving its alizarin pin (`=2.0.0-alpha.146`
    in its workspace `Cargo.toml`, before any of this); it needs no layout
    change (see its notes below).

12. **Done (2026-11-30): the constant was a scan, not the cache build.** A
    frame-pointer profile of `tiles_to_tree_scales_with_tiles_per_nodegroup`
    (`--call-graph fp`; DWARF unwinding gave too few samples to read) put
    68.5% in the walk, 20.7% in `build_pseudo_cache_from_tiles` and 9–10% in
    dropping the tables; the leaves were `semantic_to_json`'s own code
    (21.7%) and `memcmp` (17.6%): a hash-table iteration with id compares.
    `semantic_to_json` found each child with
    `nodes_by_alias.values().find(|n| n.nodeid == id)`, every node of the
    model per child. Now `VisitorContext::nodes_by_id` (`NodesById`, built
    from `nodes_by_alias` on first use and shared with child contexts, as
    `ChildMatchIndex` is), and the same in `TileBuilderContext` and tree to
    tiles (`json_conversion::node_by_id`, through the graph's id index):

    | tiles | before | after |
    |---|---|---|
    | 210 | 23.6–25.7 µs/tile | 13.6–13.7 |
    | 780 | 27.9–30.0 | 16.6–17.1 |
    | 3,060 | 32.6–35.4 | 18.0–18.4 |

    The cache build's own fixes (one sort per alias rather than per value
    added, the parents walked once per nodegroup, the collector found by id)
    measured as noise on their own and are kept as simpler code.

    **Then (2026-11-30) the two copies.** Profiled after the fix, the cache
    build was 31.7% of a conversion: copying each tile (its data's
    `BTreeMap`, its ids) ~20% of that, copying each node's child ids into
    every value 9%, and freeing those lists part of the 14% spent dropping
    the tables. Now `PseudoValueCore::child_node_ids` is an `Arc<[String]>`
    (one per node, made from the edge slice: going through a `Vec` cost the
    wrapper's single-value reads a few percent), and `resource_tiles_to_tree*`
    take `IntoSharedTile` tiles, so an owner moves them in. Benchmark
    (`shared` is the same tiles as `Arc`s, what a caller that owns them gets):

    | tiles | borrowed | shared |
    |---|---|---|
    | 210 | 12.3–12.5 µs/tile | 11.2–11.7 |
    | 780 | 14.7–15.1 | 13.3–13.7 |
    | 3,060 | 16.2–18.3 | 14.7–14.8 |

    Rós Madair's `hydrate_tiles_with_labels` takes `&[StaticTile]`, so it
    copies; passing the tiles by value from its caller (it uses them only
    before the conversion) would take the shared column.

## Rationalisation needed before more of this (2026-11-27)

**Done (2026-11-29)**, except one matching rule (below):
- One index: `tile_positions::TilePositions` (positions by parent tile, by
  own id, and without an id), which the wrapper builds per nodegroup and
  `ChildMatchIndex` per pseudo list. The two reads still apply their own
  rules (`matches_semantic_child`; `entry_matches`) to its candidates:
  unifying those changes which values a read returns, so is a behaviour
  change of its own, not a refactor.
- The debug cross-checks are gone; `matching_entries_test` runs every case
  through both the scan and `ChildMatchIndex::indexed` and asserts the same
  entries in the same order.
- `SCAN_BELOW` **stays**: interleaved runs against HEAD (a separate
  worktree, to rule out drift) put the k = 10 conversion ~10% slower without
  it (27.5–29.1 against 24.6–25.7 µs a tile), within noise with it; larger
  k and the wrapper's reads were within noise either way.
- One `PseudoListLike::matching_entries(positions: Option<&[usize]>, …)`,
  a default method over `values()`, so no list type implements matching;
  WASM's re-sort went (its lists come from core's, already in order).
- `tiles` and `nodegroup_index` are private, behind `tiles()`,
  `nodegroup_index()` and `remove_tiles`, so `tiles_changed` is private too.

Original candidates:

- **Two indices for one question.** The wrapper's `child_tile_index`
  (`ResourceInstanceWrapperCore`, step 10) and the visitor's
  `ChildMatchIndex` (step 11) both answer "this parent's child tiles", over
  different containers (the tile store; the pseudo lists), with different
  rules (`matches_semantic_child`; `matches_tile_filter`). One tile index in
  core, built with the tiles, that both paths read, and ideally one
  matching rule, would remove a whole mechanism and the reasons the two can
  disagree.
- **The debug cross-checks** (each index re-runs the scan and asserts the
  same answer) were a safety net for introducing the indices; once there is
  one index and a direct test of it, they should go.
- **The short-list threshold** (`ChildMatchIndex::SCAN_BELOW`) is a tuning
  constant that measured as within noise; drop it unless a benchmark
  justifies it.
- **`matching_entries` / `matching_entries_at`** on `PseudoListLike`: two
  methods per list type where one taking an optional candidate set would do;
  and WASM's list still sorts its matches where core relies on list order.
- **`tiles_changed`** must be called by every writer of public fields
  (`tiles`, `nodegroup_index`): making those fields private behind methods
  would turn a convention into a guarantee.
- **`sorted_keys` on already-sorted maps** (step 5) exists only because the
  lint can't see types; fine as is, but revisit if the lint is reworked.
- **Shared-`Arc` signatures** (`Arc<ChildNodes>`, `Arc<StaticTile>` in the
  store) are worth keeping; they are simpler than the copies they replaced.

## Rós Madair (checked 2026-11-26, `release/alpha.31`, 0.1.0-alpha.34)

- **Layout:** tile rows are sorted `cluster_key, resource_id, nodegroup_id,
  sortorder` (`ros-madair-emit/src/parquet.rs`), or with
  `nodegroup_hierarchical_order`, `ng_order, cluster_key, resource_id,
  sortorder`, where `ng_order` is the nodegroup's DFS `pre` (a nodegroup and
  its sub-nodegroups are one `pre` range). There is no tile-instance (parent
  tile) order; `parenttile_id` is a plain column.
- **Read:** `resource_tiles(uuid)` (`ros-madair-duck/src/lib.rs`) reads one
  resource's whole block (its `cluster_key`, bound as a literal so row groups
  prune, then `resource_id`), and `hydrate` hands the `Vec<StaticTile>` to
  alizarin's `resource_tiles_to_tree_with_context`. Nothing reads a subtree
  of a resource; no lazy per-nodegroup fetch is wired.
- **So a parent-tile ordering buys no I/O today:** a hydrate reads a
  resource's every row, which the cluster sort already keeps together, and a
  resource's tiles (hundreds to thousands) sit inside one 8,192-row row
  group, so reordering within it changes no bytes read. It would matter for
  partial reads (one tile's subtree, a lazily fetched nodegroup) of resources
  spanning several row groups; the tile-level analogue of `ng_order` (each
  tile's descendants a contiguous range within its resource) would give
  those one range read. Not needed for the in-memory index, which builds
  from `parenttile_id` in one pass whatever the input order, and shouldn't
  depend on it: tiles also come from Arches exports, CSV and edits.
5. **Done: sorted key lists, and a guard.** WASM's
   `getRegisteredExtensionHandlers` is sorted (it listed a `HashMap`'s keys).
   `tests/sourceParity.test.ts` rule 6: an exported binding function (WASM,
   NAPI, and now Python's crates) that lists a map's keys does so through
   `sorted_serde::sorted_keys`, with no exceptions, since the rule can't see
   types; so the `BTreeMap` sites (`ChildNodes`, NAPI's tile data) go
   through it too. On those it is a no-op: they clone the keys to return
   them anyway, and the stable sort finishes already-sorted input in one
   pass. Exempting them would need a list of "known sorted" receivers,
   which would keep passing if one became a `HashMap` again. Checked that
   the old `getRegisteredExtensionHandlers` trips the rule.
6. **Re-run the benchmark** after each of 1–3, and record the numbers here.
