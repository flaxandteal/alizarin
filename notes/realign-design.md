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

/// Apply to one resource (or one layer of it): the resource after, naming the
/// new model version, and the report. Decides nothing: an undecided value is
/// an error. Refuses a resource written against another model version; one
/// that names none is taken to be on the transform's, and reported
pub fn apply_tile_transform(
    resource: &StaticResource,
    transform: &TileTransform,
) -> Result<(StaticResource, TransformReport), String>;
```

(As built in phase 1, `crates/alizarin-core/src/realign.rs`. Phase 2's `Move`
adds the other layers' tiles as read-only context:
`apply_tile_transform_in_context`.)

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
| `Move { node, placement, fill }` | `MoveNode` | where a value goes: see "Moving between groups"; `fill`: fixed values for fields of each entry it moves |
| `Merge { from, into, conflict }` | `DeleteNode` of `from`, two fields that are one | `from`'s values join `into`'s; `conflict` (both set): `PreferInto`, `PreferFrom`, `Refuse` |
| `Collapse { node, keep }` | cardinality `n` → `1` | which tile survives: `First` (by sortorder), `Last`, `Refuse` if more than one |
| `RefreshLabels { collection }` | relabelling a term | rewrite label copies embedded in tiles (clm's references carry their labels) |

`ChangeCardinality` `1` → `n` needs no rule; `n` → `1` must have `Collapse`.
`ChangeNodeType` on a node that may hold values must have `Map`, `Convert`
or `Drop`; `Convert` goes only with its node's `ChangeNodeType`.
`DeleteNode` of a node that may hold values must have `Drop` or `Merge`.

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

### As built: the first catalogue (decided 12 Dec 2026)

`Convert { node, via: {name, params}, exceptions }` goes with the
`ChangeNodeType` of its node, and its conversion must go from the node's
datatype to the step's. Conversions are **named for the datatype pair**
(`string-to-number@1`), so a journal line says what ran on the node; inside,
they're built from the kind steps below. Core's catalogue
(`crates/alizarin-core/src/conversion.rs`, `CATALOGUE`):

| Conversions | Parameters (all required) |
|---|---|
| `concept`, `domain-value`, `resource-instance` to their `-list` and back | none |
| `string-to-non-localized-string@1` | `language` |
| `non-localized-string-to-string@1` | `language`, `direction` |
| `date-to-edtf@1`, `edtf-to-date@1` | none |
| `number-to-string@1` | `decimals`, `decimal_mark`, `language`, `direction` |
| `number-to-non-localized-string@1` | `decimals`, `decimal_mark` |
| `string-to-number@1` | `language`, `decimal_mark` |
| `non-localized-string-to-number@1` | `decimal_mark` |

A value a conversion has no answer for is **undecided** (listed by
`undecided_values`, an error on apply) unless an exception settles it:

- a list of more than one entry into its single datatype (no `keep`: which
  entry survives is judgement);
- localised text without the stated language (no fallback list);
- a date or EDTF value that isn't a calendar date `YYYY-MM-DD` (the form the
  two share: EDTF level 0's day precision);
- text that isn't a number written plainly (an optional `-`, digits, the
  stated decimal mark and digits; no grouping, exponent or spaces).

Number to text writes `decimals` places, rounding the number's exact binary
value, with the stated decimal mark and no grouping. The report counts
`values_converted` apart from `values_mapped` (exceptions count as mapped,
being the caller's decisions).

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
its `from` and `to` publication ids (a model's publication id derives from its
content, so it changes whenever the model does; decided 7 Dec 2026, it had
derived from the graph id alone), and `apply` refuses a resource whose
`graph_publication_id` names a version other than `from`, and sets `to` on
those it applies to. A resource that names no version (Arches' exports carry
null) is taken to be on `from`, the caller having chosen the transform for it,
and reported as unversioned (decided 8 Dec 2026). A transform made for one
version can't move the values of data written against another.

alizarin stamps a resource when it writes one (tree to tiles, the business
data CSV loader) with its graph's publication id, as Arches stamps on save;
never when it reads one, which would label old-shape data as current (decided
8 Dec 2026). Which layers get which transforms, and when, is
the caller's (RM's journal).

Layers aren't compared with each other by publication (a guard that did so
was withdrawn on 8 Dec 2026): a layer's version comes from the layer, and
overlay graphs have their own publications, so layers on different ids can be
correct. A layer is checked against its own graph instead (2.1, below).

### Data layers

A resource composed from layers (`compose_resource_across_layers`:
concatenate tiles, the topmost layer wins each single-valued group, parent
tiles re-pointed across layers) is transformed **per layer**, each writing
only its own tiles, so which layer a value came from is kept:

- per-tile rules (`Map`, `Convert`, `Drop`) need nothing else;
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
  the old group and goes into an H tile of the same resource, under the tile
  of H's parent group that the old tile is under (or is), else the
  resource's one tile of that group (`Monument.postcode` into
  `Monument.location.addresses`). `placement`: `ParentTile` (the one H tile
  there; an error if there are several, so there is no separate `Refuse`),
  or `NewTile` (a new H tile per old tile; not for a single-valued H). Moving
  up, into a group the old tile is under, the value goes into that tile. A
  value with no H tile to go to gets one (as tree → tiles writes the parent
  tile, Arches' `get_blank_tile`).
- *A group's root moves (the whole group):* its nodegroup is re-parented
  (`parentnodegroup_id`), and each of its tiles gets the new parent tile,
  found the same way, by the same `placement`.

Tiles a move makes are numbered as every writer numbers tiles
(`new_tile_id`: a single-valued group's canonical id, a multi-valued one's
first free slot), so a replay makes the same ones. A single-valued tile's id
is keyed on its parent, so a tile that moves to a new parent is renumbered,
with the single-valued tiles under it, as tree → tiles numbers them
(`assign_canonical_tile_ids`; decided 12 Dec 2026). Multi-valued tiles keep
their ids. The report lists every rename (`tiles_renamed`, old to new), for a
consumer holding tile ids to follow.

Applied to one layer, the resource's other layers' tiles are context
(`apply_tile_transform_in_context`, and the bindings' optional context
argument): read to find where a value goes, never written. A value whose
tile is in another layer, or a renumbered tile with a tile under it in
another layer, is an error: realign those layers together.

A move that leaves its old group empty does nothing more to it (decided 6 Dec
2026): emptying a group and removing it are two steps, each stated.

### Removal, not retiring (decided 6 Dec 2026)

A field that a realignment takes out of use is **removed**: `DeleteNode`, with
a data rule saying where its values go (`Drop`, or `Merge`; a `Move` takes
the node with its values, so leaves nothing to delete). alizarin offers no retired state
and no hiding as a stand-in for one.

Why: Arches has no retired state, and its nearest thing, the widget's or
card's `visible` flag, is UI only (checked in Arches 8.2's source: a hidden
field isn't rendered in the editor or reports, but tile saves, the API and the
importer don't check the flag). A field hidden after a `Merge` or `Move` would
keep its old values, submerged, beside the copies the realignment made: the
API, alizarin and possibly search would still return both, and later edits to
the visible copy would let them diverge. Removal leaves one copy, and any loss
is stated in a `Drop` rule.

A consumer that must explain old facts filed under a removed node keeps its
definition itself, as RM's journal does (`NodeDefinition` gives it a stable
form).

**Merge** is `DeleteNode` on `from` with the `Merge` data rule: one step that
carries `from`'s values to `into` and then removes `from` (decided 12 Dec
2026). No merge mutation of its own. The two are value nodes of one datatype
(else `Map` or `Convert` one first), and `from`'s subtree holds no other
values (`Move`, `Merge` or `Drop` them first). Where the two share a group the
value moves within each tile; otherwise it goes as a `Move`'s does, into
`into`'s one tile (single-valued) or an entry of its own (multi-valued).
`conflict` decides where `into` already holds another value; an equal one is
no conflict. Tiles of groups deleted with `from` go, their values moved.

**Fill** is part of `Move` (decided 12 Dec 2026): `fill: [{node, value}]`
sets fields of each entry the move writes, a value's new tile or each tile of
a moved group, as tile data holds them. Each is a value node of that group
the move doesn't itself carry; one already holding another value is an
error. A specific field becoming a general group (RM's "the kind of role"):
`AddNode` the kind, then `MoveNode` with `fill`.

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
| `DeleteConcept { concept }` | removed, with a data rule for tiles that hold it (`Map` to another term, or `Drop`); no retired state, as for nodes (removal, for the same reason) |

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

### As built: collection steps (decided 13 Dec 2026)

- **The planner takes the collections as JSON** (`collections_json`, an
  array of `{id, name, concepts}` as `RdmCollection` gives and takes them,
  value ids included), optional on every binding's `planRealignment`, and
  gives them back after the steps as `collections` (null without). The SKOS
  shape `buildGraphFromModelCsvs` returns was the pattern, but it doesn't
  survive the RDM cache (alt label value ids, the collection's other-language
  names), so it isn't used. Graph steps check a term field against the
  collections as the steps so far leave them, so a step can point a field at
  a list an earlier step made. Applying a transform needs no collections:
  the planner resolves every concept rule to value ids.
- **`AddConcept`'s labels name their languages** (`{language: text}`), so a
  step replays the same anywhere; with one language the id derives from the
  text alone, as a plain label's (and the CSV loader's) does.
- **`RelabelConcept`** sets the languages given and keeps the rest.
  **`MoveConcept`** gives the concept one broader concept, or none.
  **`DeleteConcept`** of a concept with narrower ones is refused.
- **`DeleteConcept`'s rule is per collection** (`Map {to}` or `Drop {}`, on
  the step), not per node: the planner finds every node drawing from the
  collection and gives a `ConceptValues` rule of value ids, `Map` to `to`'s
  label in the same language (else its English one, else its first). In a
  list each entry is replaced, one of each kept; a list left empty is null.
- **Extension fields go through their handler** (ABI 10). A node of an
  extension datatype drawing from the collection (clm's `reference`) gets a
  `RewriteConcepts` rule: its node, datatype and config, and `{replace,
  concepts}` (concept id to concept id or null; the concepts' JSON after the
  step), which the handler's `rewrite_concepts` applies. A reference keeps a
  copy of its item's labels and URI, so `RelabelConcept` needs
  `RefreshLabels {}` when such a field draws from the collection; concept
  fields need nothing (a relabel keeps value ids). A datatype whose handler
  can't rewrite is refused at planning; applying needs the handler
  registered. Across the ABI and in JS the handler returns the value as it
  was when nothing applies, since `null` is a dropped value.
- **`propose_concept_map` proposes, by label only.** Given the undecided
  values and the target collection (and optionally the source, whose value
  ids match by their labels), each term matches the target's concepts with
  that label (pref or alt, case and surrounding space ignored) and maps to
  the match's label value id in the term's language. No fuzzy matching, no
  hierarchy, no tie-breaking: a term with no match or several is listed for
  the caller. Concept rules (`Map {to}` on `DeleteConcept`) need no helper.

## Realigning in place: a layer with steps (deferred to 2.1)

Phase 1 migrates a store in one pass: each resource is loaded whole,
transformed, and written out. This section is for reading an old store through
the new model without migrating it first. It is a bigger change in how layers
behave than an alpha should carry, so it waits for a minor version (decided 8
Dec 2026).

### The shape

A layer declares its graphs, one per graph id, so the version of every
resource in it is implied by the layer and not read from the resource (Arches
exports carry `graph_publication_id` as null, and Arches restamps it on save).
A layer can then gain realign steps:

- its graph in memory is the declared graph with the steps applied
  (`plan_realignment`, one transform per step, so a step added later only
  transforms tiles already loaded by that step);
- tiles are transformed as they enter a resource, before anything reads them.
  This happens where core takes tiles into a resource, which every binding
  goes through, not in a `TileSource` wrapper (JS sources fetch through their
  own callbacks and would miss it);
- edits are made in the new shape, in the same layer, and stay in memory;
- how the stack is built is the caller's.

Neither the tile schema nor `trees_to_tiles` changes.

### Writing out and compacting

A layer with steps can't be written back to its own store: its data would no
longer match its declared graph, and a commit's delta is per tile, so one
resource would mix shapes. Leaving the layer goes one way only:

1. **Writeout** (the caller's, RM's): every resource through the layer, out
   whole to a new store, strictly.
2. **Compaction** (`compact(new_source)`): one call that points the layer at
   the new store and makes the mutated graph its declared graph, clearing the
   steps. Taking the source as an argument means compaction can't happen
   before the swap, which would read old-shape tiles without the steps.

A model's publication id is its content hash, so a transformed resource is
stamped with the mutated graph's id before compaction: the id compaction will
declare. Nothing is restamped.

### Guards against misuse

1. **A resource taken out of the layer and written to the old store** (through
   the ORM, then `trees_to_tiles` or an export) bypasses the layer. The stamp
   survives every JSON boundary, so the guard goes on writes: core gives a
   check that a resource is on a graph's publication, and a store's writer
   refuses mismatches. alizarin's write paths already stamp (above); a
   resource created through the ORM in the layer must be too, and an edit
   never clears a stamp. A null stamp is refused when strict.
2. **Exports from the layer**, and its row sinks, are refused while it has
   steps, as is a commit's delta. The writeout is the one way out.
3. **Strict by default** for a layer with steps; the writeout is always
   strict. A value dropped at fetch is still in the old store, but one dropped
   in the writeout is lost.
4. **Edits lost to a reload.** The layer keeps the ids of resources with
   unwritten edits. Reloading one from the source is an error, not an
   overwrite, and compaction refuses while any are unwritten.
5. **Stale view models.** Each step bumps the layer's generation. Access
   through a wrapper made before that throws, as an un-awaited AttrPromise
   does.
6. **The layer rule** (one graph per graph id) is checked when the layer is
   built. Steps are only accepted through the layer, so they are always
   planned against its declared graph.

The caller still owns two things alizarin can't see: a writeout that stopped
partway (alizarin doesn't know every id a lazy store holds), and other writers
to the old store during the window.

### Lazy loading

`Map` and `Drop` act tile by tile. `Collapse` needs a group's sibling tiles,
which a per-nodegroup fetch returns together. `Move` and `Merge` (phase 2) span
groups, so a layer with either loads each resource whole.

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
   format. `MoveNode` and `Move` placement, `Merge` and `Fill`. (Done; the
   kinds are inside the pair-named conversions, not yet exposed.)
3. `CollectionMutation`, ids never re-derived after creation (value ids kept on relabel),
   `RefreshLabels`; the `Map` proposal helper between collections.
   (Done: `CollectionMutation`, `DeleteConcept`'s rule, `RefreshLabels`
   with the `rewrite_concepts` handler hook at ABI 10, and
   `propose_concept_map`.)
4. Extension conversions (the handler's kinds, an ABI bump).
5. (2.1) A layer with steps, the writeout and compaction, and the guards
   above.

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
