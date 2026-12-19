# Static types: data, handles and wrappers

Status: accepted (15 Dec 2026), to land before 2.0 stable rather than as a
3.0. Decided:

- Handles are `GraphHandle`, `ResourceHandle`, `TileHandle`,
  `RegistryHandle` (on every binding; they replace WASM's `StaticGraph` /
  `StaticResource` / `StaticTile` / `StaticResourceRegistry` classes and
  NAPI's `NapiStatic*`).
- Wrappers are camelCase only: no snake_case aliases. The names come from a
  word table, not mechanical case conversion, so Arches' `graph_id` and
  `graphid` both read `graphId` (`nodeId`, `tileId`, `nodegroupId`,
  `resourceInstanceId`, ...), as the tile handles' getters already do.
  `toJSON` is still core's snake_case JSON, byte for byte.
- Python's dataclasses are its public types (snake_case is Python's
  convention); its handles take the same names as JS's. The ORM manifest pairs
  `Node` with `StaticNode`.
- The `Static*` classes are removed now: the names survive only as the TS
  interfaces of core's JSON. Breaking; every rename is in the CHANGELOG.

The sections below are the proposal as reviewed; *placeholder* names in them
are settled by the list above.

## The problem

`js/static-types` exports each static type as a WASM class, and on NAPI swaps
it underneath:

- Seven (`StaticNode`, `StaticGraph`, `StaticTile`, …) are `Proxy`s over the
  WASM class: `new` goes to a factory that returns core's plain data on NAPI,
  and class-level methods are the WASM class's, which fail there because WASM
  isn't loaded.
- Nine (`StaticTranslatableString`, `StaticConstraint`,
  `StaticFunctionsXGraphs`, `StaticPublication`, `StaticResourceDescriptors`,
  `StaticResourceSummary`, `StaticResourceMetadata`, `StaticResourceReference`,
  `StaticResourceRegistry`) are the raw WASM classes, so any use on NAPI
  crashes. Library code reaches two of them: `buildResourceDescriptors`
  (`StaticResourceDescriptors.empty()`) and
  `ArchesClientRemoteStatic.getResourceSummaries`
  (`StaticResourceSummary.summariesFromBusinessDataJsonString`).
- So on NAPI `instanceof` is false, the WASM getters and methods
  (`mapPopup`, `getAuthor()`, `copy()`) are missing, and the types
  (`typeof WasmClass`) describe something that isn't there.

Found porting the five test files `vitest.napi.config.js` excludes (G-2): 49
of their 80 tests fail on NAPI. Patching more proxies fixes the crashes but
keeps the mismatch, so G-2 waits on this.

## Proposal: three layers

1. **`Static*`: core's JSON, as types only.** A TS `interface` per type, the
   shape core serialises (snake_case, absent values `null`). There is no
   runtime class: `constructStatic` (each binding) already fills defaults and
   checks input, and an interface gives the typing for nothing. Consumers don't
   receive these directly.
2. **Handles, `Proxy*` (*placeholder*; `GraphHandle` etc. may read better
   beside JS's own `Proxy` and the ORM's pseudo values).** The native objects,
   one class per backend, for the types too large or too hot to copy across
   the boundary: graph, resource, tile (whose `data` writes through). These are
   today's handle-backed `StaticGraph`/`StaticResource`/`StaticTile`
   (`NapiStaticGraph`/`NapiStaticResource`/`NapiStaticTile` on NAPI). Raw
   backend objects, no API promise.
3. **Wrappers: the public API.** camelCase, stateless classes, each over
   either core's plain JSON (small types) or a handle (large ones). All
   backend-specific logic lives here, so consumer code never sees the backend.
   Class-level operations are wrapper statics over a backend free function
   (`Node.compare` → `compareNodes`, `Descriptors.empty()`,
   `Summary.fromBusinessData(json)` → `summariesFromBusinessDataJson`).
   `instanceof` works on both backends. Serialisation (`toJSON`) is the
   underlying JSON or the handle's `toJSON`: core's, byte for byte, as now.

Why plain JSON for the small types and handles only for the large: a handle
costs a boundary crossing per field read (on NAPI each getter is a call), which
is worse than one copy for a node or a card; copying a graph or a resource with
its tiles is what made NAPI 2.7× slower before B-7.

### The types

| Wrapper (*placeholder*) | Over | Today |
|---|---|---|
| `Graph` | handle | `StaticGraph` (WASM class / `NapiStaticGraph`) |
| `Resource` | handle | `StaticResource` / `NapiStaticResource` |
| `Tile` | handle | `StaticTile` / `NapiStaticTile` |
| `ResourceRegistry` | handle | `StaticResourceRegistry` / `NapiStaticResourceRegistry` |
| `Node`, `Nodegroup`, `Edge`, `Card`, `CardsXNodesXWidgets`, `Constraint`, `FunctionsXGraphs`, `Publication`, `GraphMeta` | JSON | proxied class / plain data on NAPI |
| `Descriptors`, `Summary`, `Metadata`, `Reference` | JSON | WASM class / crash on NAPI |
| `TranslatableString` | JSON | WASM class (string-like) / hand-built object on NAPI |

`StaticCollection`, `StaticConcept`, `StaticValue` and `StaticDomainValue` are
already TS classes over core's JSON (no WASM): they become wrappers in place.

The ORM's own classes (`ResourceModelWrapper`, `ResourceInstanceWrapper`,
`ResourceInstanceViewModel`, the view models) already are wrappers of this
kind; they move onto the new ones (`graph.nodes` gives `Node`s), and
`ResourceInstanceWrapper.wasmWrapper` (it holds the NAPI wrapper too, C-3)
gets a backend-neutral name: `handle`, as the wrappers' (done after phase 5).

## Python

Python's dataclasses in `static_types.py` are layer 1 already (core's JSON,
read and written through `canonical_static`) and stay: dataclasses are how
Python types data. They are handed out directly today, so for ORM parity
Python gains the same wrappers over them (the ORM manifest,
`tests/orm-parity.json`, pairs them), or the dataclasses are declared the
wrappers there, with snake_case as Python's convention. To decide.

## Compatibility

Breaking for JS consumers that construct static types (`new StaticNode(...)`),
test `instanceof StaticX`, or read snake_case fields off what the ORM returns
(`graph.nodes[0].nodegroup_id`). Options, to decide:

- the wrappers keep the snake_case field names as deprecated getters for one
  release line, beside the camelCase ones;
- `Static*` names stay exported as deprecated aliases of the wrappers.

Every rename and removal goes in the CHANGELOG, as now.

## Measurement

Wrapping each element of a large list on every access isn't free. Before and
after, on both backends: the B-7 parse benchmark, `graph.nodes` iteration over
a large graph (arches-her Monument), ORM traversal (`notes/orm-traversal-performance.md`),
and the Quartz export read in place. Wrappers over lists are made lazily and
cached per handle if the numbers say so.

Before phase 2 (`benchmarks/backend.bench.ts`, "Static access"; mean per
operation, one machine, 2026-12-15):

| | WASM | NAPI |
|---|---|---|
| `graph.nodes`: read three fields of each (Monument, 433) | 0.43 ms | 3.33 ms |
| `graph.nodes.find` by alias (Monument) | 0.24 ms | 3.29 ms |
| `graph.edges` + `graph.cards`: read ids (Monument) | 0.28 ms | 1.29 ms |
| `resource.tiles`: read each (Monument, 3 resources) | 1.53 ms | 0.92 ms |
| ORM: 3 Monuments, `all()` and the root's `forJson` | 22.9 ms | 33.6 ms |

NAPI's `graph.nodes` copies every node across the boundary on each read
(about 3.3 ms for 433), so one `find` costs the whole list: the numbers say
to cache list wrappers per handle.

After phase 2 (the same benchmark, the old and new trees run interleaved,
2026-12-16). The handles' own reads are unchanged; through the wrappers a
graph's lists are read once per handle and kept:

| | WASM | NAPI |
|---|---|---|
| `graph.nodes`: read three fields of each, through `Graph` | 0.018 ms | 0.018 ms |
| `getNodeByAlias` (was `nodes.find`) | <0.001 ms | <0.001 ms |
| `edges` + `cards`: read ids, through `Graph` | 0.004 ms | 0.004 ms |
| `Graph`'s first `nodes` read on a new handle, less the copy | 6.1 ms | 3.9 ms |
| `resource.tiles` through `Resource` (read through, not kept) | 1.43 ms | 0.97 ms |
| ORM, as before (not on the wrappers until phase 3) | 23.0 ms | 34.6 ms |

The first read is the cost: WASM's `nodes` hands back its own objects, each
copied out to JSON and freed, where its old `graph.nodes` was 0.5 ms a read.
It is paid once per graph per process. A resource's tiles aren't kept: a
resource changes in place (its tiles are loaded and set), so a cache would go
stale, and reading them isn't the slow path.

After phase 3, with the ORM on the wrappers (the same benchmark, the median of
three runs' means, each run's within 5% of it; 2026-12-18). This was not run
interleaved with the old tree, so set it beside the tables above with care:

| | WASM | NAPI |
|---|---|---|
| `graph.nodes` on the handle: read three fields of each (Monument, 433) | 0.50 ms | 3.04 ms |
| `graph.nodes` wrapper: read three fields of each | 0.012 ms | 0.012 ms |
| `Graph`'s first `nodes` read on a new handle, less the copy | 5.8 ms | 3.7 ms |
| `resource.tiles` through `Resource` | 1.34 ms | 0.86 ms |
| ORM: 3 Monuments, `all()` and the root's `forJson` | 20.8 ms | 28.1 ms |

The ORM is no slower on the wrappers: 20.8 ms against 23.0 ms on WASM, and
28.1 ms against 34.6 ms on NAPI. NAPI's gain is consistent with the ORM's
node lookups no longer copying the graph's lists across the boundary. Lists
stay cached per handle and tiles are read through, as decided above.
`benchmarks/backend.bench.ts` had to be ported to run at all: its client and
model setup still handed the ORM raw handles.

## Order

Each phase lands green on all three backends, with its CHANGELOG entries.

0. The word table and the wrapper base (a JSON-backed wrapper: camelCase
   getters and setters over the JSON object it holds, `toJSON` returning it),
   with tests that every core field of every type has exactly one wrapper name.
1. Wrappers for the JSON types, over `Static*` interfaces; `js/static-types`
   exports them; the proxies go. `TranslatableString` keeps its string-like
   behaviour (`toString` in the current language).
2. Handles renamed on WASM and NAPI (`GraphHandle`, ...), and their wrappers
   (`Graph`, `Resource`, `Tile`, `ResourceRegistry`); `graph.nodes` gives
   `Node`s, `resource.tiles` `Tile`s.
3. The ORM (`graphManager`, view models, `semantic`, renderers, CSV loader,
   client, static store) and the extension JS packages moved onto the wrappers;
   tests ported; G-2's files off `NAPI_EXCLUDED`.
4. Python: handle names. The dataclasses are aligned already: the ORM
   manifest pairs each wrapper with its dataclass by the word table
   (`js/static/fields.json`), which found `StaticGraphMeta` and
   `StaticResourceSummary` behind the Rust structs; they now hold core's
   fields, read and write core's JSON (golden `graph_meta`,
   `resource.summary`, `resource.summary.metadata` on every backend), and
   `StaticTranslatableString` takes core's language order.
5. Manifests (`binding-parity.json` class names and reasons, the
   `ecosystem: core's JSON as plain objects` entries), the support matrix,
   measurements as above.

Already done on the way: resource summaries from business data are read by
core (`summaries_from_business_data_json`, 6ebf293), so the `Summary`
wrapper's static is one call on every backend.

Progress: phases 0 and 1's wrappers are in `js/static` (`fields.json` the
word table, `data.ts` the `Static*` interfaces, `wrappers.ts` the wrappers),
beside the old exports, which consumers still use: the proxies go once phase 3
has moved them. Core's field lists are `tests/data/static-fields.json`
(`crates/alizarin-core/tests/static_fields_test.rs`); WASM gained
`constructStatic` and `summariesFromBusinessDataJson`, as NAPI's. Names
settled on the way: `ResourceDescriptors`, `ResourceSummary`,
`ResourceMetadata`, `ResourceReference` (the table's bare `Descriptors`,
`Summary`, ... are too generic to export). `TranslatableString.toString()`
is the current language's text; WASM's class took whichever language its
`HashMap` held first.

Phase 2 is done: the handles are `GraphHandle`, `ResourceHandle`,
`TileHandle` and `RegistryHandle` on WASM and NAPI (b77a76f), and their
wrappers are `js/static/handles.ts`. Decided on the way:

- A graph is a snapshot. It changes by migration, its mutations giving a
  new graph; in place only by `overrideDescriptorTemplate` (was
  `setDescriptorTemplate`: the name says the change is this copy's,
  unrecorded, beside the `SetDescriptorTemplate` mutation). WASM's list
  setters went (03da22c). So `Graph` keeps what it reads, frozen: writing to
  `graph.nodes[0]` throws rather than change a copy the handle never sees.
- `Tile` and `Resource` read and write through. A resource's `tiles` and
  `resourceInstance` are copies: set them to write edits back. Every tile
  field is settable on both handles (NAPI lacked four), and the binding
  manifest now records setters (`settable`), so a setter on one binding only
  fails until matched (d563f15).
- `Graph` has Python's lookups (`getNode`, `getNodeByAlias`,
  `getNodegroup`, `getChildEdges`, `meta`); Python's `StaticGraph` holds the
  eight core fields it kept in `extra` by name, as `Graph` reads them.
- Field-by-field checks found both handles giving `ontology_id` as a list
  where core writes one id as a string: now core's form on both.

Phase 3 lands in parts. 3a (3df49e1): summaries, metadata and descriptors
are wrappers in the ORM, client and static store. 3b: a model's nodes,
nodegroups and edges are `Node`s, `Nodegroup`s and `Edge`s, read from the
backend once per model, frozen, and shared by every lookup, pseudo value and
view model; clm and filelist read them camelCase. The audit was tsc plus a
temporary throw on every snake_case read of a wrapper, run over both suites
and the extension tests: it found only tests. `js/static-types` exports the
wrappers beside the `Static*` names. 3c lands in three: graphs, then
resources and the registry, then tiles. 3c-i: the client, `GraphMutator`, a
model and the node config manager take and give a `Graph`, refusing a bare
handle by name; the WKRM is one TS class on both backends with a `GraphMeta`
(WASM's model wrapper gets its own WKRM, built from the same metadata).
Binding-level tests (output parity, a graph handle's own members, WASM's
model wrapper) keep the handle and hand the ORM `Graph.from(handle)`.
`staticTypes.createStaticGraph` gives a `Graph`; core has no new-graph
builder, so 3d decides whether it becomes `Graph.new` or goes. 3c-ii: the
store, the clients and the ORM hold a `ResourceRegistry` and pass
`Resource`s, refusing handles by name; the registry wrapper gained the
handle's remaining calls (business-data loading, the indexes, memory stats,
Aggregates). Native calls still get `.handle`, and tiles still cross as
handles (`loadTiles`, `getResourceTiles`, the tile loader) until 3c-iii.
3c-iii: a value's `tile` is a `Tile` over the pseudo's handle (a new wrapper
per read; WASM's getter copies the tile anyway, so writing to it never
reached the value, then or now), and its setter refuses
a handle; the view models, `assign`, permissions, the store's `loadTiles` and
the clients' `getResourceTiles` take and give `Tile`s. The tile loader the
backend calls still gets handles (`.handle`), as does `ensureId`, which
Python's tile lacks, so `Tile` doesn't gain it. `$commit()`'s tiles were
always core's JSON; only their type changed. 3d: `createStaticGraph` (a
graph built in TypeScript) became `Graph.new`, core's `CreateGraph` on every
binding (Python's `StaticGraph.new`); `Graph.create` was taken, as the
JSON constructor the other wrappers have. Then the proxies went:
`js/static-types` exports core's JSON under the `Static*` names as types only,
beside the wrappers, and `StaticResourceRegistry` went with no alias. That
closed G-2. `graphs`, `resources` and `static-types` had run on WASM only
because they built WASM's classes. Ported onto the wrappers, they run on NAPI
too, and only binding-level tests stay WASM-only. WASM's model-wrapper test
takes its classes from `pkg/`. `ensureId` stays the handle's (`tile.handle`).
The value cache's id-less-tile fix (fc1efe05) came out of this audit.

Phase 4: Python's one handle, the registry, is the native `RegistryHandle`,
as on WASM and NAPI, and the package exports it as `ResourceRegistry` too,
JS's wrapper's name, so Python code is unchanged. Its graphs, resources and
tiles are dataclasses, not handles, so they have no handle names to take.

Phase 5: the binding manifest's reasons name the handles (`ResourceHandle`,
`TileHandle`, `GraphHandle`), and NAPI's plain-JSON static types are explained
as read through the wrappers. The support matrix has a static-types row.
Measurements are above.
