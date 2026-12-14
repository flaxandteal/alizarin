# Hand-off: alizarin alpha.155 in RM

**From:** alizarin `release/2.0` at `v2.0.0-alpha.155` (`1c1ed5c`), plus
`205498d` (unreleased).
**Audience:** RM maintainers, checked against RosMadair-wt-onto at `d7201da`.
**Read with:** the reply in RM's `docs/alizarin-handoff-realign.md`, "What
changes for RM at the next pin", which lists the Rust breaks. This note covers
the two output changes in alpha.155 and what they mean for RM's data.

**Short version:** the a155 crates are on crates.io (`alizarin-core`,
`alizarin-clm-core`, `alizarin-extension-api`), so the pins can move from
`=2.0.0-alpha.154` to `=2.0.0-alpha.155`. Four call sites need an `Arc`
(section 3). The point that needs a decision is section 1: RM skips
publication when it extends or grafts, so its extended models keep the old
publication id, and the realignment version check can't see the change.
Not verified by building RM against a155 here.

## 1. Publication ids are content hashes, but RM's extensions skip them

A resource model's `publication.publicationid` now derives from its content, as
a branch's already did. The same model gives the same id; any change gives a
new one. It derived from the graph id alone before, so a changed model kept its
id. Every built model's id changes once at this pin, so snapshots that pin one
are re-taken.

**RM's exposure:**

- `extend.rs:377` and `branch.rs:1132` set `skip_publication: true`. With that
  set, the mutator doesn't stamp a publication at all, so the graph keeps the
  one it had: **a model RM extends or grafts into keeps its pre-change
  publication id.** Checked against the a155 Python binding: an `AddNode`
  with `skip_publication: true` leaves the id unchanged; without it, the id
  changes.
- That id is what a `TileTransform`'s `from` and `to` are, and what
  `apply_tile_transform` checks a resource's `graph_publication_id` against.
  With the id unchanged, the check can't tell data written before an
  extension from data written after it.
- `graft.rs:655` ("alizarin tells the versions apart") and
  `branch_graft.rs:368-369` hold for **branches**, which RM builds without the
  flag. They say nothing about the host model after an extension.

**Recommendation:** drop `skip_publication` from `extend.rs` and `branch.rs`, or
stamp the result afterwards. Leave `published_time` as `None`: the mutator
then uses a fixed sentinel time, and the id is derived from content anyway, so a
replay gives byte-identical graphs. If RM skips it on purpose (a host should
keep its id across a graft?), that is the question to answer, because the
realignment design assumes a changed model has a new id.

## 2. Resources alizarin writes carry `graph_publication_id`

`tree_to_tiles` (and its batch forms) and the business data CSV loader set
`resourceinstance.graph_publication_id` to the graph's publication id, as
Arches stamps a resource on save. Reading is unchanged: a resource keeps the
stamp it has, null included. Arches' importer ignores the field.

**RM's exposure:** none directly. RM doesn't call these paths (no use in
`crates/`). It builds its own resource instances with
`graph_publication_id: None` (`ros-madair-duck/src/hydrate.rs:93`,
`ros-madair-duck/src/lib.rs:4117`).

**What a null means for realignment:** `apply_tile_transform` takes a resource
that names no version as being on the transform's `from` version, and reports
it. That is lenient on purpose, for Arches' exports, but it means the check that
catches data written against another version doesn't fire. When RM knows which
model version a resource was written against, set the field to that model's
publication id. Once section 1 is settled, the check then works for RM's data
too.

## 3. Code changes at the pin

From the realign reply; the call sites in RM:

| Change | RM call sites | Fix |
|---|---|---|
| `MutatorOptions::ontology_validator` is `Option<Arc<OntologyValidator>>` | `extend.rs:374` (`ontology.validator().clone()`), `branch.rs:1129` (`ontology.validator.clone()`), `tests/realign_asks.rs:44`, `tests/branch_graft.rs:150-151` | Hold the validator in an `Arc` once (`branch.rs:434`'s `validator()` can return `&Arc<..>`) and clone the `Arc`; in tests, `Arc::new(..)` / `validator.map(Arc::new)`. The copy this avoids was ~29 ms per validated build with the CRM. |
| A `MutatorOptions` literal needs `..Default::default()` | Already there at every site checked | None |
| `build_descriptors`: a node in a tile with no value gives `""`; an all-blank descriptor is `"Undefined"` | `hydrate.rs` | Re-take snapshots that pin descriptors |
| `resource_tiles_to_tree_with_context` leaves out an empty semantic node (was `{}`) | Wherever RM pins trees | Re-take snapshots |
| `UpdateNode` / `ChangeNodeType` re-check links; strict builds refuse unknown targets | `tests/realign_asks.rs` | The tests that recorded the old acceptance now see refusals, as asked |

## 4. New since alpha.155 (`205498d`, released in alpha.156)

On WASM, NAPI and Python, for `ros-madair-wasm` and `ros-madair-python` if they
want them; RM's Rust code already has them from core:

- `added_node_id`, `grafted_id`, `node_definition` and
  `node_definition_fingerprint`.
- Validated mutation and realignment: JS's `applyMutationsWithOntology` and
  `planRealignmentWithOntology`; Python's `ontology_validator` keyword on
  `apply_mutations_with_extensions` and `plan_realignment`.

## 5. Not yet available

- Realignment phases 2 and 3 (`Convert`, `Move`, `Merge`, `Fill`,
  `RefreshLabels`, term-list edits as steps) are no longer on this list: they
  are in alpha.156, as RM's realign hand-off reply lists.
- A realignment of a layer whose steps change it is deferred to 2.1.

## 6. Available since alpha.152, not yet used: tiles by value

`resource_tiles_to_tree_with_context` (and `resource_tiles_to_tree`) take any
`IntoIterator` of `IntoSharedTile`: `StaticTile` moved, `Arc<StaticTile>`
shared, or `&StaticTile` cloned (`4e75b1f`). `ros-madair-read`'s
`hydrate_tiles_with_labels` passes `&[StaticTile]`, so core clones every tile;
about 10% of a hydrate when measured. To take them by value, build the
metadata first (`build_descriptors` borrows the tiles), then pass the tiles
themselves:

```rust
pub fn hydrate_tiles_with_labels(
    tiles: Vec<StaticTile>,
    ...
) -> Result<serde_json::Value, ReadError> {
    let metadata = build_metadata(uuid, graph, &tiles);
    ...
    resource_tiles_to_tree_with_context(tiles, &metadata, graph, &options, &ctx)
```

Callers that keep their tiles can pass `Arc<StaticTile>`s instead.
