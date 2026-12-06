# Realigning a schema: data rules, moving nodes, term lists as mutations

*Design note, 6 Dec 2026. For review before any code. Answers Rós Madair's
realign hand-off (`docs/alizarin-handoff-realign.md`, RM branch
`docs/alizarin-handoff-realign`), items 1, 2 and 5. Items 3, 4 and 6 are done
(`a5cd676`, `2ea004c`). The owner's decisions (6 Dec 2026) are written in
where they apply.*

## What is being asked

A review step generalises what an agent added to a model: it moves fields,
retires them, merges two into one, turns text into terms from a list, and
carries every resource's data across. Today alizarin changes the graph
(`GraphMutation`) and, separately, one resource's tiles (`ResourceEdit`,
`EditOp::{Set, Add, Remove}`), and term lists through a third API
(`rdm_editing`). Nothing joins them, so each consumer writes its own
migration, and two consumers won't agree on what the data became.

RM's priority: the **form** of the data rule, before it designs the journal
line that carries a realignment. It would rather wait than convert later.

## Principles

1. **A step is a pair:** a change to the graph (or a term list) and the rule
   for the data under it. The rule is **data** (serde JSON), not code, so it
   can be journalled, signed and replayed by another party, and gives the same
   tiles on every binding.
2. **One function applies a rule to one resource's tiles**, in core, as every
   other tile operation is. Streaming over resources, storage and layers stay
   the caller's (RM keeps its journal and layers; alizarin keeps none).
3. **No silent loss.** A step that could orphan values needs a rule; "drop"
   is a rule you state. What a rule couldn't place is reported, per resource.
4. **Ids survive.** A moved or retyped node keeps its id (item 6); a relabelled
   concept keeps its id and its value ids (item 5). Data that pointed at them
   still resolves.

## The shape

```rust
/// One step of a realignment: a graph or term-list change, and its data rule
pub enum RealignStep {
    Graph { mutation: GraphMutation, data: Option<DataRule> },
    Collection { mutation: CollectionMutation, data: Option<DataRule> },
}

/// Plan: check every step against the graph and collections as each leaves
/// them; refuse a step that may hold values and has no rule. Pure: nothing is
/// applied until the caller applies the result.
pub fn plan_realignment(
    graph: &StaticGraph,
    collections: &RdmCache,
    steps: &[RealignStep],
    options: &MutatorOptions,
) -> Result<Realignment, MutationError>;

pub struct Realignment {
    pub graph: StaticGraph,          // after every step
    pub collections: RdmCache,       // after every step
    pub transform: TileTransform,    // the data rules, resolved to node ids
}

/// Per node, the distinct values the transform's rules don't settle: what
/// the caller must decide before applying (see "Deciding first")
pub fn undecided_values(
    tiles: &[StaticTile],
    transform: &TileTransform,
) -> BTreeMap<String, Vec<Value>>;

/// Apply to one resource (one layer of it, `context` the other layers, read
/// only): its new tiles, and the report. Decides nothing: an undecided value
/// is an error
pub fn apply_tile_transform(
    tiles: &[StaticTile],
    transform: &TileTransform,
    context: Option<&[StaticTile]>,
) -> Result<(Vec<StaticTile>, TransformReport), String>;
```

`TileTransform` is what RM journals: plain JSON, every node named by id, so
it replays without the graph that made it. `plan_realignment` resolves aliases
and checks; `apply_tile_transform` only moves values.

### Data rules

| Rule | For | Says |
|---|---|---|
| `Keep` | most steps | nothing to move (the default where no value can be affected) |
| `Drop { node }` | delete, a retype that keeps nothing | values are discarded; counted in the report |
| `Map { node, table }` | categorical values: text → term, term → term, domain value → term | the table **is** the rule: old value → new value, for every value the field holds; a value not in it is an error |
| `Convert { node, via, exceptions }` | open types: numbers, dates, strings, geometries, links | `via`: a named, versioned conversion with its parameters (see "Conversions"); `exceptions`: values the caller decided where `via` can't (`"about forty"` → 40); a value that fails `via` and isn't an exception is an error |
| `Move { node, placement }` | `MoveNode` | where a value goes: see "Moving between groups" |
| `Merge { from, into, conflict }` | two fields that are one | `from`'s values join `into`'s; `conflict` (both set, `into` single-valued): `PreferInto`, `PreferFrom`, `Refuse` |
| `Collapse { node, keep }` | cardinality `n` → `1` | which tile survives: `First` (by sortorder), `Last`, `Refuse` if more than one |
| `Fill { node, value }` | a specific field becoming a general group | a fixed value for a new field on each moved entry (RM's "the kind of role") |
| `RefreshLabels { collection }` | relabelling a term | rewrite label copies embedded in tiles (clm's references carry their labels) |

`ChangeCardinality` `1` → `n` needs no rule; `n` → `1` must have `Collapse`.
`ChangeNodeType` on a node that may hold values must have `Map`, `Convert`
or `Drop`. `DeleteNode` must have `Drop`, or follow a `Merge` or `Move` that
carried its values elsewhere.

`Map` and `Convert` are kept apart so a journal line says which happened:
"these decisions were made" or "this function was applied". `Map` stays
strict (no pass-through); a partial conversion's leftovers go in `Convert`'s
`exceptions`, explicitly the caller's.

### Deciding first, then applying data

Nothing in `apply` decides a value by default, and the caller doesn't decide
value by value through a callback (a call across the binding per value costs
microseconds, and its logic can't be journalled: its answers would have to be
recorded as a table anyway). Instead:

1. `undecided_values(tiles, transform)` (pure, per resource or streamed):
   per node, the **distinct** values a `Map` table lacks, or that fail a
   `Convert` and aren't in its exceptions. Distinct values are few where it
   matters (text → term).
2. The caller decides them with whatever it likes: its own term matching, a
   person, an agent, or alizarin helpers that **propose** (a `Map` from two
   collections, a conversion's best effort). What it decides goes into the
   rule as data.
3. `apply_tile_transform` is pure; anything still undecided is an error.

## Conversions

### What may be a conversion

A conversion is admitted only if it is **determined**: given the value and its
stated parameters, an external standard fixes the one correct answer.

- In: a date string → EDTF (ISO 8601, EDTF); a number → text with a stated
  precision and decimal mark; localised text → plain text in a stated language
  (BCP 47); one link → a one-element list; a polygon → its centroid, with
  "centroid" as the stated method (GeoJSON).
- Out (each needs judgement, so it is a `Map` or exceptions, decided by the
  caller): text → term; `"about forty"` → 40; `"early 1850s"` → a date; which
  language to keep when none is stated.
- Anything that needs **outside state** (a collection, the RDM cache, the
  current language) is not a conversion: a helper may propose a `Map` from it,
  and the map is what's recorded.

A choice inside a conversion (which end of a range, which language, how many
decimal places) is a **parameter with no default**, least of all one taken
from the environment.

Conversions are not core's coercion: coercion is tolerant of input and
depends on the language, the RDM cache and the alizarin version. A conversion
may reuse coercion's code, but its behaviour is its spec, pinned by golden
tests on every binding, and a change of behaviour is a new version
(`string-to-number@2`). A transform names the version it used, and replays
with it.

### Canonical kinds, not pairs

Datatypes don't convert to each other pairwise (that grows as the square of
the datatypes). Each converts to and from a few **canonical kinds**:

| Kind | Datatypes that express it |
|---|---|
| Text (with language) | string, non-localised string; concept and reference labels, out only |
| Number | number |
| Time (instant or interval) | date, EDTF |
| Boolean | boolean |
| Link | resource-instance, resource-instance-list |
| Geometry | geojson-feature-collection, BNG centre point |
| List of one of these | the list datatypes |

A datatype supplies `to_kind` and `from_kind` for the kinds it can express. A
conversion is A's `to_kind`, a kind-to-kind step only if the kinds differ
(Number → Text, with its format parameters), then B's `from_kind`. Work grows
linearly with datatypes; the kind-to-kind steps are a fixed set over about
seven kinds, most of them absent (nothing converts Geometry to Number).

Categories (concept, domain value, clm reference) are deliberately not a kind
that converts: whether two terms are the same depends on how their
collections correspond, which is state. Between them, a helper proposes a
`Map`.

### Extension datatypes

An extension's datatype joins the same way: its handler declares the kinds it
can express, with `to_kind` and `from_kind`. In Rust, trait methods with
"none" as the default; across the C ABI, by-pointer functions (an ABI bump);
on WASM, functions given to `registerExtensionHandler`. clm's `reference` →
Text (out only) is determined, as a reference tile carries its labels.

An extension's conversions are named and versioned by it
(`clm/reference→text@1`). A replay needs an extension that still offers that
version; if none is loaded, it is an error naming the conversion, never a
fallback.

## Layers

### Graph layers

A realignment changes one version of a model, so a `TileTransform` carries
its `from` and `to` publication ids, and `apply` refuses a resource whose
`graph_publication_id` isn't `from` (reports it, lenient), and sets `to` on
those it applies to. A transform made for one version can't move the values of
data written against another. Which layers get which transforms, and when, is
the caller's (RM's journal).

Composing a resource whose layers are on different publications of its model
is an error under strict, and a warning otherwise, as composing under two
models already is (decided 6 Dec 2026): it catches a layer that wasn't
realigned.

### Data layers

A resource composed from layers (`compose_resource_across_layers`:
concatenate tiles, the topmost layer wins each single-valued group, parent
tiles re-pointed across layers) is transformed **per layer**, each writing
only its own tiles, so which layer a value came from is kept:

- per-tile rules (`Map`, `Convert`, `Drop`, `Fill`) need nothing else;
- rules that need the whole resource read the other layers as context only.
  A `Move` into a parent tile held by another layer writes a new tile in this
  layer whose parent is that tile (composition already resolves parents
  across layers: it concatenates before re-pointing). `Collapse` and `Merge`
  resolve within each layer by their rule; across layers, composition's
  precedence decides, as it does today for any single-valued group;
- the report is per layer.

## Item 2: move and merge

### `MoveNode { node, parent, property }`

Moves a node and its subtree under another parent by a stated property,
checked like `AddNode` (the link re-checked, item 3; targets, item 4). The
node keeps its id.

**Moving between groups** is where the data rule matters:

- *A value node moves within its group, or between nodes of one group:* no
  tile changes. `Keep`.
- *A value node moves into another group H:* each value leaves its tile in
  the old group and goes into an H tile of the same resource. `placement`:
  `ParentTile` (the H tile under the old tile's own parent tile, the usual
  case: `Monument.postcode` into `Monument.location.addresses`), `NewTile`
  (a new H tile per value), or `Refuse` if H has several candidate tiles. A
  value whose resource has no H tile gets one (as tree → tiles writes the
  parent tile, Arches' `get_blank_tile`).
- *A group's root moves (the whole group):* its nodegroup is re-parented
  (`parentnodegroup_id`), and each of its tiles gets the new parent tile:
  the resource's one tile of the new parent group, or `Refuse` if it has
  several and nothing says which.

A move that leaves its old group empty does nothing more to it (decided 6 Dec
2026): emptying a group and removing it are two steps, each stated.

### Remove or retire: the caller's decision (decided 6 Dec 2026)

Whether a field goes, or stays readable while taking no new data, is a
judgement about the data, so it is the caller's, per realignment. alizarin
offers both, and adds no "retired" state of its own: Arches has none, and a new
marked state is a departure from its format that every reader would have to
learn.

- **Remove:** `DeleteNode`. On a node that may hold values it needs a data rule
  saying where they go: `Drop`, or a `Merge` or `Move` that carried them
  elsewhere in an earlier step. A consumer that must explain old facts filed
  under a deleted node keeps its definition itself (`NodeDefinition` gives it
  a stable form).
- **Retire:** keep the node and hide it with Arches' own flags: the widget's
  `visible` (one field) or the card's `visible` (its group). Nothing sets those
  after creation today; phase 2 adds `UpdateWidget { node, visible }` and
  `UpdateCard { nodegroup, visible }`.

  What Arches (8.2) does with them, checked in its source: a hidden widget
  isn't rendered in the card form or the card report; a hidden card is left
  out of the editor's card tree and of reports. **UI only**: tile saves, the
  API and the importer don't check them, so a hidden field still takes values
  by any other path, and its old values are hidden from Arches' reports too
  (kept in the tiles and the API). Retiring this way is "archived", not
  "read-only". (The card's `active` is stored but nothing in 8.2 acts on it;
  `is_editable` is not a flag but a computed graph check, "no resources yet",
  that Arches strips from serialised cards. Neither is used.)

**Merge** is the `Merge` data rule, then removing or retiring `from`, as the
caller decides. No merge mutation of its own.

## Item 5: term lists as mutations

### `CollectionMutation`

In the same ordered list as graph mutations, applied to an `RdmCache`, so
"create the list, add its terms, point a field at it, map the values" is one
replayable sequence:

| Mutation | Does |
|---|---|
| `CreateCollection { id?, name }` | a collection; id from the name in the RDM namespace if not given (as today) |
| `AddConcept { collection, id?, labels, broader? }` | a concept, under `broader` if given; its id derived from the label if not given, as now |
| `MoveConcept { concept, broader }` | re-parent (or to the top with none) |
| `RelabelConcept { concept, labels }` | new labels, **same concept id and same value ids** |
| `DeleteConcept { concept }` | removed, with a data rule for tiles that hold it (`Map` to another term, or `Drop`); no retired state, as for nodes |

### Ids as Arches has them (decided 6 Dec 2026)

Today alizarin derives a concept's id from its label, uuid5(collection,
label), and its label's *value* id from the text, uuid5(concept id, text,
language). Arches' `concept` tiles store the value id; clm's `reference` tiles
store the concept id **and** a copy of its labels. If ids were re-derived from
labels, a relabel would break both kinds of tile.

Arches treats ids as identifiers, not functions of a label: a concept and each
of its values get an id when made, and editing a label edits that value in
place, keeping its id. alizarin does the same:

- an id is made once, when the concept or value is created. alizarin's
  derivation from the label stays the default way of making it (so **existing
  ids don't change**), and an explicit id is taken as now (`add_from_label`'s
  `id`);
- after that, nothing re-derives it: a relabel keeps the concept id and, for
  each language it relabels, the value id (value ids are stored on each label
  already); only a language that had no label gets a new value id;
- no key is stored or exposed. Two parties who make "the same" term
  independently may get different ids, as in Arches; reconciling them is a
  `Map` between the two, decided by whoever merges them.
- `RefreshLabels` rewrites the label copies in clm reference tiles.

## What RM can rely on once this lands

- The form: `RealignStep` and `TileTransform` as above, serialised JSON,
  stable once released (changes announced as breaking, as `grafted_id`).
  Conversions named and versioned; a transform replays with the versions it
  names.
- Existing concept ids don't change (item 5).
- A realignment either plans completely or is refused before anything
  applies; `apply_tile_transform` is per resource (per layer), decides
  nothing, and reports; it never drops silently.
- Every judgement is RM's, recorded as data (`Map` tables, `Convert`
  exceptions, conversion parameters); alizarin's helpers only propose.

## Phasing

1. `RealignStep`, `plan_realignment`, `TileTransform`, `undecided_values`,
   `apply_tile_transform` (per layer, with the publication guard); `Keep`,
   `Drop`, `Map`, `Collapse`; the rule requirement on `ChangeNodeType`,
   `ChangeCardinality`, `DeleteNode`. RM can journal from here.
2. `Convert` with the canonical kinds and a first catalogue: single ↔ list,
   localised ↔ plain text with a language, date ↔ EDTF, number ↔ text with a
   format. `MoveNode` and `Move` placement; `Merge` and `Fill`;
   `UpdateWidget` / `UpdateCard` for the visibility flags (retiring).
3. `CollectionMutation`, ids never re-derived after creation (value ids kept on relabel),
   `RefreshLabels`; the `Map` proposal helper between collections.
4. Extension conversions (the handler's kinds, an ABI bump).

Not planned: rules that combine or split fields (two dates into one range, a
name into given and family parts). Several values in, several out: a
different shape of rule, for later.

Each phase on every binding (a `planRealignment` / `applyTileTransform` pair
taking and giving JSON), with the parity tests and a scenario per rule.

## Corrections found on the way

- Item 6's contract reads "a node's identity is the alias it was **added**
  with": `RenameNode` changes the alias and keeps the id, so after a rename
  `added_node_id(graph, alias)` is not the node's id. `added_node_id`'s doc
  says so now.
