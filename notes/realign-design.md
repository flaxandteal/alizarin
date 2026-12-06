# Realigning a schema: data rules, move and retire, term lists as mutations

*Design note, 6 Dec 2026. For review before any code. Answers Rós Madair's
realign hand-off (`docs/alizarin-handoff-realign.md`, RM branch
`docs/alizarin-handoff-realign`), items 1, 2 and 5. Items 3, 4 and 6 are done
(`a5cd676`, `2ea004c`). Decisions that are the owner's are marked **DECIDE**.*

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

/// Apply to one resource: its new tiles, and what couldn't be placed
pub fn apply_tile_transform(
    tiles: &[StaticTile],
    transform: &TileTransform,
) -> Result<(Vec<StaticTile>, TransformReport), String>;
```

`TileTransform` is what RM journals: plain JSON, every node named by id, so
it replays without the graph that made it. `plan_realignment` resolves aliases
and checks; `apply_tile_transform` only moves values.

### Data rules

| Rule | For | Says |
|---|---|---|
| `Keep` | most steps | nothing to move (the default where no value can be affected) |
| `Drop { node }` | delete, a retype with nothing to map | values are discarded; counted in the report |
| `Move { node, placement }` | `MoveNode` | where a value goes: see "Moving between groups" |
| `MapValues { node, map, unmapped }` | text → term, term → term, retype | `map`: old value → new (a string to a concept value id, an old id to a new one); `unmapped`: `Keep`, `Drop` or `Refuse` |
| `Merge { from, into, conflict }` | two fields that are one | `from`'s values join `into`'s; `conflict` (both set, `into` single-valued): `PreferInto`, `PreferFrom`, `Refuse` |
| `Collapse { node, keep }` | cardinality `n` → `1` | which tile survives: `First` (by sortorder), `Last`, `Refuse` if more than one |
| `Fill { node, value }` | a specific field becoming a general group | a fixed value for a new field on each moved entry (RM's "the kind of role") |
| `RefreshLabels { collection }` | relabelling a term | rewrite label copies embedded in tiles (clm's references carry their labels) |

`ChangeCardinality` `1` → `n` needs no rule; `n` → `1` must have `Collapse`.
`ChangeNodeType` on a node that may hold values must have `MapValues` or
`Drop`. `DeleteNode` must have `Drop` (or be a `RetireNode`).

**DECIDE:** whether `MapValues` coerces what it doesn't map (e.g. a number
field to a string), or only maps. I'd only map and make coercion a separate,
explicit `Coerce` rule, so a journal line says exactly what happened.

## Item 2: move, retire, merge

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

**DECIDE:** whether a move that would leave the old group empty also retires
it. I'd say no: say so as a second step.

### `RetireNode { node, replaced_by }`

The node stays in the graph, marked, so data filed under it can still be
read and attributed; nothing offers it for new data. Proposal:

- a `retired: Option<Retired>` field on `StaticNode` (`{ since, replaced_by }`,
  `since` the graph's publication id at retirement). Arches' importer ignores
  keys it doesn't know (checked for nodes and nodegroups on 8.0.3), so a
  retired node round-trips through Arches as an ordinary node.
- **Effects:** tree → tiles and `ResourceEdit` refuse a new value for it; the
  tree and the ORM still read it, marked retired (the tree: under its alias as
  now; **DECIDE** whether also flagged, e.g. `_retired: [aliases]` on the
  resource); cards hide its widget; `DeleteNode` on it is allowed later.
- `replaced_by` names where its data went, if anywhere (a merge).

**Merge** is `Merge` data rule + `RetireNode { replaced_by: into }`. No
merge mutation of its own.

**DECIDE:** retire on the node (above), or a separate list on the graph
(`retired_nodes`). The node field travels with the node through grafts and
copies; the list keeps `StaticNode` unchanged.

## Item 5: term lists as mutations

### `CollectionMutation`

In the same ordered list as graph mutations, applied to an `RdmCache`, so
"create the list, add its terms, point a field at it, map the values" is one
replayable sequence:

| Mutation | Does |
|---|---|
| `CreateCollection { id?, name }` | a collection; id from the name in the RDM namespace if not given (as today) |
| `AddConcept { collection, key?, labels, broader? }` | a concept, under `broader` if given |
| `MoveConcept { concept, broader }` | re-parent (or to the top with none) |
| `RelabelConcept { concept, labels }` | new labels, **same concept id and same value ids** |
| `RetireConcept { concept, replaced_by? }` | kept, marked, not offered (as `RetireNode`) |

### Ids that survive a relabel

Today a concept's id is uuid5(collection, label), and its label's *value* id
is uuid5(concept id, text, language). Arches' `concept` tiles store the value
id; clm's `reference` tiles store the concept id **and** a copy of its labels.
So a relabel today breaks both kinds of tile.

Proposal:

- A concept's id is uuid5(collection, **key**), the key given at creation,
  defaulting to the first label's text (so **existing ids don't change**).
  After that the label is free to change.
- A relabel keeps the existing value id for each language it relabels, and
  derives a new one only for a language that had no label. Value ids are
  stored on the label already; they stop being re-derived from text.
- `RefreshLabels` rewrites the label copies in clm reference tiles.

**DECIDE:** whether a concept's key is visible (stored on the concept, so a
later party can derive the same id), or only used at creation. Visible is
what lets two parties make the same term independently and agree; I'd store
it.

## What RM can rely on once this lands

- The form: `RealignStep` and `TileTransform` as above, serialised JSON,
  stable once released (changes announced as breaking, as `grafted_id`).
- Existing concept ids don't change (item 5).
- A realignment either plans completely or is refused before anything
  applies; `apply_tile_transform` is per resource and reports, never drops
  silently.

## Phasing

1. `RealignStep`, `plan_realignment`, `TileTransform` with `Keep`, `Drop`,
   `MapValues`, `Collapse`; the rule requirement on `ChangeNodeType`,
   `ChangeCardinality`, `DeleteNode`. RM can journal from here.
2. `MoveNode` and `Move` placement; `RetireNode`; `Merge` and `Fill`.
3. `CollectionMutation`, key-derived concept ids, value ids kept on relabel,
   `RefreshLabels`.

Each phase on every binding (a `planRealignment` / `applyTileTransform` pair
taking and giving JSON), with the parity tests and a scenario per rule.

## Corrections found on the way

- Item 6's contract reads "a node's identity is the alias it was **added**
  with": `RenameNode` changes the alias and keeps the id, so after a rename
  `added_node_id(graph, alias)` is not the node's id. `added_node_id`'s doc
  says so now.
