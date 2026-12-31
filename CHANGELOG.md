# Changelog

Changes that consumers can notice: new API, behaviour changes, removals and
renames. Breaking changes are marked **Breaking**, with what to do instead.
Renames get no aliases; they are listed here. The parity work behind most
entries is tracked in `PARITY-RESEARCH.md`.

## Unreleased

### Changed
- `buildResourcesFromBusinessCsv` (Python `build_resources_from_business_csv`)
  returns a successful load's warnings, which it used to drop: an unmatched
  column, an unresolved concept with `strictConcepts` off, an extension
  handler's warning. The result is
  `{business_data: {resources}, warnings: [{level, file, line, message}]}`,
  with `warnings` empty when there are none. A load with an error still
  throws, with every diagnostic. Code that writes the whole result out as an
  Arches business-data file now writes `warnings` too; write
  `{business_data}` to leave it out. In Rust,
  `build_resources_from_business_csv_with_warnings` returns the warnings,
  and `business_data_from_csv_json` returns `BusinessDataCsvResult`.

### Fixed
- Composing layers whose tiles use their own ids (not `canonical_tile_id`)
  now leaves one tile in a cardinality-1 group nested under another. It
  could leave one per layer, all under the surviving parent, and the result
  depended on which layers were composed together. The topmost layer's tile
  survives at each level. This also applies to the business-data merge.

## 2.0.0-alpha.169

### Added
- A model class can name its model, which survives minification where its
  class name may not (a minifier renamed `Site` to `l`, so `graphManager.get`
  couldn't find its model): `class Site extends AlizarinModel.of('Site') {}`,
  or `static modelName = 'Site'`. `get` and `loadGraph` read `modelName`
  before the class name; a subclass of a named class is of the same model.
  Without one, the unknown-model error now says how to name it. TypeScript
  only: Python's class names survive.
- `AlizarinModel` needs no type argument: `$` and `__` are typed by the
  subclass (`this`), so `class Site extends AlizarinModel {}` gives `Site`
  instances. `extends AlizarinModel<Site>` still compiles.

### Fixed
- `alizarin`'s `package.json` named a CommonJS build (`main` and the
  `require` export, `dist/alizarin.umd.cjs`) that hasn't been built since
  0.2.1-alpha.113, so `require('alizarin')` failed. The package is ES only (the
  bundle uses top-level await): `main` is `dist/alizarin.js`, and there is no
  `require` export, as for the extension packages.
- Four of the shipped declaration files (`backend`, `nodeConfig`, `pseudos`,
  `_wasm`) imported `../pkg/alizarin`, which the package doesn't contain, so
  those types came through as `any`, or as errors without `skipLibCheck`. The
  WASM bindings' declarations now ship as `dist/pkg/alizarin.d.ts`, and the
  imports point there.
- Licence metadata: every package is `AGPL-3.0-or-later`. The Python wheels
  declared none (`alizarin`'s crate said MIT), several crates had no licence,
  the extension JS packages used the deprecated `AGPL-3.0`, and
  `alizarin-explorer` said `MIT OR Apache-2.0`. Building the Python packages
  from source now needs maturin 1.9 or later.
- `initWasm()` called while an initialisation was under way started another,
  so a consumer awaiting `initWasm()` beside the package's own auto-init
  fetched and compiled the WASM twice or more (four times in the test). Calls
  now share the one under way.
- Extension WASM (`@alizarin/clm`, `@alizarin/filelist`, …) began downloading
  only once core's had loaded, one after the other. It now starts on a timer
  after the import, beside core's; the extension still registers once core's
  is ready, `setWasmURL` can still be called straight after the import (also
  after `await import(...)`), and the NAPI backend still doesn't load it.
- clm's WASM is a fifth of its size (1.24 MB to 240 KB, 446 KB to 102 KB
  gzipped): its one regular expression, a UUID check, pulled in `regex` and
  its Unicode tables. It is now checked by hand, with the same rule.
- **Breaking** (business-data CSV): a cell an extension datatype's handler
  refuses (for `linked-text`, a malformed value, or a link to a model the
  node doesn't map) was stored as a bare string under the warning "Unknown
  datatype … storing as raw string". It is now an error naming the handler's
  reason, on its line, and fails the load, as other bad cells do. A handler's
  warnings are reported on their line; a handler that can't coerce gets its
  own warning, not "Unknown datatype".
- `@alizarin/linked-text` and `alizarin_linked_text` register no view model,
  so a `linked-text` value didn't read through the ORM as text. It now reads
  as a `string` node's (`StringViewModel`), on every binding.
- A slug descriptor template spanning nodegroups recorded whichever
  nodegroup a hash set gave first, so the same mutation could write a
  different graph on each run. It records its first placeholder's.
- The shipped declarations had seven errors a consumer without
  `skipLibCheck` saw: an undeclared `StaticResource` in the WASM bindings'
  (now `ResourceHandle`), missing `WasmPseudoValue`/`WasmPseudoList` imports,
  `SkosNodeType` exported twice, and `NodeViewModel` clashing with
  `IViewModel`. None remains, and the package smoke test now fails on any.
- **Breaking:** `NodeViewModel.toString()` returned a promise, so
  `String(node)` was `"[object Promise]"`. It returns the alias directly;
  `await node.toString()` still works. `NodeViewModel` no longer claims to be
  an `IViewModel` (it is a graph node's structure, not a value).
- `all()` on a model fetched its business-data files again each time, even
  from a static client (`ArchesClientRemoteStatic`, `ArchesClientLocal`)
  whose files can't change, so the docs examples' warm-up fetched every file
  twice. A graph such a client has given the registry in full is now read
  from it. `staticStore.loadAll(graphId, limit, false)`, a new registry or a
  new client fetches again.
- `graphManager.get(Person)` after the model had been loaded by name or graph
  id (as `getResource` does) returned the model with its default class, so
  `Person`'s methods and getters were missing from its instances. The class
  passed now replaces the default one, and a subclass of the bound class
  replaces that. An unrelated class still leaves the first class in place
  (documented in the LLM reference).

## 2.0.0-alpha.168

### Added
- **Breaking** (extension ABI 14): layers configuring one node differently
  are merged by its datatype. A handler's new optional `merge_node_configs`
  (on WASM, `mergeNodeConfigs(configs)`) gets the configs the layers set,
  topmost first, and returns one, or refuses. linked-text unions `models`,
  so text in a shared model can link to a model only some layers have; two
  layers mapping one model to different graphs refuse the registration. A
  layer that leaves a node's config empty or null no longer counts: before,
  the topmost layer's description won whole, so an empty config there hid
  a lower layer's. Rebuild every extension against this version; an ABI 13
  build is refused at load.
- **Breaking**: `register_layered_graph` / `registerLayeredGraph` is strict
  by default. A node the layers configure differently, whose datatype has
  no merge (every core datatype), refuses the registration, where the
  topmost layer's config won silently. Pass `strict` false (`strict=False`
  in Python; the ORM's `registerLayeredGraph(base, overlays, defaultAllow,
  strict)`) to keep the topmost layer's config, and read what was set aside
  with the new `layeredGraphWarnings` / `layered_graph_warnings`, which also
  reports an overlay redefining the lifecycle. In Rust,
  `register_layered_graph_with(base, overlays, strict)`, and
  `register_layered_graph_from_json` takes `strict`.
- A collection keeps its name in each language. The JSON every binding
  gives and takes for one (`getCollection`, `to_dict`) has `prefLabels`,
  `{language: name}`, when its source had names by language (a SKOS
  scheme's or collection's labels), and they're written back to SKOS and to
  the simplified JSON; Python's `RustRdmCollection` has `pref_labels`.
  `name` is still one string: English's, else the first language's in code
  order, where a collection with no English name was named by its id.
- Model CSVs (`buildGraphFromModelCsvs`) take any datatype an extension
  has registered (`linked-text`, `reference`, ...) and core's `edtf` and
  `url`, where a fixed list refused them as "invalid datatype"; import the
  extension before building. `nodes.csv` has an optional `config` column,
  the node's config as a JSON object for any datatype, laid over what
  `collection_name` and `graphs` give. linked-text now declares a widget,
  core's `text-widget`, so a linked-text node builds with cards and widgets
  on, as a model CSV builds.
- A graph built from mutations can make several Derive declarations, one
  per nodegroup they fill: `AddFunction` refused a second mapping of the
  compute-tiles function, so it could declare one linked-text field. A
  declaration's `nodegroup` and `sources` may name node aliases, for those
  nodes' nodegroups, so a mutation CSV can write one before the graph has
  ids; `AddFunction` stores the ids. A Derive declaration's mapping id is
  now derived from the nodegroup it fills, so a graph that `AddFunction`
  built with one gets a different `functions_x_graphs` id when rebuilt.
- A model CSV row of an extension's datatype can bring nodes and function
  mappings with it, declared by its handler as `model_row` in its
  declarations: a template filled from the row (`{alias}`, `{name}`,
  `"{descendants}"`). No ABI change: declarations are the JSON a handler
  already gives. A linked-text row now brings its rendered `string` node,
  `@<alias>` (transient, unsearchable, unexported), and its on-render
  declaration, sourced from every nodegroup under the row, so one row is a
  whole linked-text field.
- Transient nodes: a node whose alias begins `@` is a display artifact
  (`StaticNode::is_transient`). Only an `on_render` Derive function may fill
  it; it appears in display output only, not in `forJson`, exports or the
  ORM's fields (`getChildNodeAliases` leaves it out); a tree giving it fails
  conversion, and an edit of it is refused. `add_node` takes an `@` alias
  only with `options.transient` true, and a rename can't change whether a
  node is transient. Every binding.
- A Derive declaration's `sources` may give `{"under": "<alias>"}`: every
  nodegroup under that node, read against the graph as registered (a
  layered graph composed), so a layer's field under it is a source.
- linked-text: a bare name, `[[Name]]` or `[[Name|label]]`, is kept as
  written and shown as its words, not a link. It was an error that failed
  the whole value. Alizarin doesn't resolve names to links.
- linked-text: a link the display can't show (no label, and a target the
  reader's registry lacks) shows its key, `derry`, not `model/key`,
  `place/derry`. Likewise in the source node's display and its search text,
  and in a value part's `fallback`.

### Fixed
- SKOS XML read a scheme's `dcterms:title`s as one, the last in the file,
  always taken for English, so a bilingual scheme came back with one
  English name in its other language. Each language's first title is now
  its name in that language; an untagged one is still English.
- One RDM cache per backend in the JS package. On WASM there were two:
  `StaticCollection` (its hierarchy lookups) and `RDM.clear()` used one,
  `ensureWasmRdmCache()` and `forDisplayJson` the other, so a collection
  loaded through the first was missing from the second, and display JSON
  could not label its concepts. The cache was also kept across a backend
  switch, so `setNapiModule()` after first use still handed out the WASM one.
  `getRdmCache()`, the active backend's cache, is now exported from the
  package root; on WASM it is the cache `ensureWasmRdmCache()` returns.
- `forDisplayJson` labels concepts from the collections RDM holds, in the
  language asked for, on every backend. WASM and NAPI read a cache only a
  hierarchy lookup filled, so a collection added with `RDM.addCollection`
  displayed as concept ids; Python read core's global RDM cache, as the
  renderers do. All three now go through core's `display_tree`, which reads
  the global cache, and `forDisplayJson` / `for_display_json` fill it from
  RDM first.
- **Breaking** (for callers of the raw handles): WASM's and NAPI's
  `toDisplayJson` no longer take an RDM cache: `toDisplayJson(nodeConfigManager,
  language, resourceRegistry)`, as Python's `to_display_json` and the render
  methods. Fill core's global cache (`RDM.addToGlobalCache()`) before.
- **Breaking** (Python): a model's class name is core's rule on every
  binding: the graph's slug, else its name, in studly case (split at spaces,
  `-` and `_`). Python used the name with spaces removed, ignoring the slug,
  so a graph whose slug differs from its name (`heritage_asset` for
  "Monument") now has the slug's class (`HeritageAsset`), as on WASM and
  NAPI; `load_graph` finds it by that. New `modelClassName` /
  `model_class_name` gives it. Core's related-resource entries' `type` is
  that class name too, not the graph's name (`"HeritageAsset"`, not
  `"Heritage asset"`), as TypeScript's cache entries had it.
- **Breaking**: `forJson` and `forDisplayJson` / `for_json` and
  `for_display_json` give core's `StaticResourceReference` on every binding,
  every field present and `null` when absent: `{id, graphId, type, typeName,
  title, descriptors, legacyid, meta, root}`. New: `typeName` (the graph's
  name) and `title` (the resource's, from its descriptors) in the language
  (`forDisplayJson`'s `language`, `forJson`'s current one), as Rós Madair
  asked; `legacyid`, as Arches' resource API gives it. A loaded resource's
  title and descriptors are now given (they were `undefined`); a resource
  with no known model has `type: null`, not `"(unknown)"`; empty `meta` is
  `null`; descriptors are core's, by language. `StaticResourceReference`
  (and the TS `ResourceReference` wrapper, Python's dataclass) gain
  `typeName`, `descriptors` and `legacyid` (`legacyId` on the wrapper), and
  serialise absent fields as `null`. New `resourceReference` /
  `resource_reference` (from a cache entry) and the instance wrapper's
  `getReference` / `get_reference` build it.
- A model's name (`WKRM.modelName`), and so a slug-less model's class name,
  is its English name, else its lowest language's, on TypeScript too, as
  core and Python read it: it followed the current language, so a model's
  class changed with it.
- A translatable string built from a map (`from_translations`, the WASM
  `StaticTranslatableString` constructor) lacking the language asked for
  defaults to English, else its lowest language, not the map's first key,
  which varied from one process to the next. The WASM class's `toString`
  follows the current language, as `TranslatableString`'s does.
- Removed the unexported, unused `createStaticTranslatableString`.

## 2.0.0-alpha.167

### Changed
- The core WASM is optimised with `wasm-opt -Os` and has no `name` section:
  6.4 MB on npm 165 and 166, about 3.4 MB now. 166 meant to ship this, but
  its release job rebuilt the WASM after optimising it. Its debug file,
  `alizarin_bg.debug.wasm` on the GitHub Release, is the same module with
  names, and the same JS glue, so a drop-in via `setWasmURL`
  (`docs/debugging.mdx`).

## 2.0.0-alpha.166

### Added
- Debug files on each GitHub Release, for what the published builds leave
  out: `@alizarin/napi`'s debug info
  (`alizarin-napi.linux-x64-gnu.node.debug`, each macOS build's
  `.dSYM.zip`, Windows' `alizarin_napi.pdb`). Python's come from building
  the sdist with debug info. All in `docs/debugging.mdx`. 166's
  `alizarin_bg.debug.wasm` does not match its npm WASM, which is
  unoptimised and already has its names (fixed in 167).

### Changed
- Smaller release builds. The Linux
  native builds drop their DWARF debug info, keeping symbols, so a panic's
  backtrace still names its functions: `@alizarin/napi`'s Linux binary goes
  from 141 MB to about 10 MB and the Linux wheel from 34 MB to about 4 MB,
  in line with macOS and Windows.
- **Breaking** (for anyone reaching into the package): `alizarin` no longer
  ships `pkg/`, wasm-pack's raw output, which carried the WASM a second
  time. `dist/` has the bundle and `dist/alizarin_bg.wasm`, which Node and
  `setWasmURL` already used; `alizarin/pkg/...` was never in the package's
  `exports`. Point any hand-built path at `dist/alizarin_bg.wasm`.
- `@alizarin/napi` ships only its binaries, `index.js`, `index.d.ts` and
  `bin/`: 165 also carried its Rust sources, tests and a 39.5 MB copy of its
  own tarball.

## 2.0.0-alpha.165

### Added
- SKOS definitions, and every scope note. A concept reads `skos:definition`
  into `definitions` (`SkosConcept`; TS's and Python's `StaticConcept`), by
  language in order, and writes it back as `skos:definition`: kept apart
  from scope notes, as SKOS keeps them. The RDM cache's concept keeps every
  scope note in `scope_notes` (`scopeNotes`) and the definitions in
  `definitions`; Python's `RustRdmConcept` has both. `scopeNote` still holds
  each language's first note, and `scopeNotes` is written only when a
  language has more than one, so RDM JSON without definitions or second
  notes is unchanged.
- `load_collections_reporting` / `load_collections_from_dir_reporting`
  (Rust): what the collection loaders skipped (each file and serde's reason)
  and dropped (`concept <id>: <field>`), returned in a `CollectionLoad`
  rather than printed.
- `readSkosCollectionJson` / `read_skos_collection_json` (WASM, NAPI,
  Python; `read_skos_collections_json` in core): SKOS collection JSON (one,
  or an array) as core reads it, `{collections, dropped}`, each label and
  note `{id, value}` whatever shape it was written in.
- SKOS XML notes written as resources: a `skos:scopeNote` or
  `skos:definition` whose object is a node (`rdf:parseType="Resource"`, a
  blank node, or a URI described elsewhere in the file) is read as its
  `rdf:value`s, each in its own language, in document order with the
  literal notes. They are written back as literals: the resource's own URI
  and other properties are not kept. One with no `rdf:value` (a link to a
  document, say) has no text, so is dropped and reported against its
  concept. Arches reads neither.
- Core renders markdown. A resource's render tree
  (`toRenderJson` / `to_render_json`: each value a leaf `{"@kind", ...}`,
  the whole resource or a subtree by `node` and `tile`, down to
  `maxDepth`) and, over it, `renderMarkdown` (`{text, clean}` fragments in
  the tree's shape, a node's own value under `"_"`), `renderFlatMarkdown`
  (one block) and `renderValue` (a node's own value) on the resource view
  model, Python's too. The free `renderMarkdownTree` /
  `renderFlatMarkdownTree` (`render_markdown_tree` /
  `render_flat_markdown_tree`) render a tree already serialised. Links:
  a leaf's own `url`, else URL templates per kind (`templates`: `resource`
  by graph id or `"*"`, `concept`, `domainValue`, `node`, `geojson`, each
  `{field}` a leaf's field). The tree is the consumer's to edit before
  rendering: set a leaf's `url` (a slug looked up by id, say), change its
  `text` (a date's format), or replace it with a `markup` leaf
  (`{"@kind": "markup", text, clean?}`, output as given). The renderers
  take an `editTree(tree, request)` (`edit_tree`, sync or async) that does
  so. On every binding.
- `renderers.renderResource(resource, graphId, options)` (TS; Python's
  `alizarin.renderers.render_resource`; free `renderResource` /
  `render_resource` on every binding): a resource's JSON
  (`{resourceinstance, tiles}`) against a registered graph, plain or
  layered, rendered with no model or view model. `options.format` is
  `tree` (the default), `markdown`, `flat_markdown`, `elements` or `value`; the rest is
  a render request. Every node is rendered; on-render functions run.
- Core renders custom elements: the render tree as one string, well-formed
  XML and HTML both, for web components or XML tools. `<az-resource lang
  resource-id>` holds `<az-node alias name>` elements (a node's own value
  first, then its children in graph order), each leaf `<az-{kind}>` with
  its scalar fields as kebab-case attributes, its link as `href`, and its
  text, linked, as content, so it reads with the elements undefined. A
  GeoJSON value carries its JSON in a `<script type="application/geo+json">`;
  an image file is an `<img>`; a markup leaf is output as given if it is
  well-formed XML, else escaped. `elementPrefix` / `element_prefix` for
  another prefix. `renderElements` / `render_elements` on the resource
  view model and instance wrapper, the free `renderElementsTree` /
  `render_elements_tree`, `format: "elements"` for `renderResource`, and
  `renderers.ElementsRenderer` (with `editTree`). On every binding.
- `resourceIdForKey(graphId, key)` / `resource_id_for_key`: the id a record
  gets from its key (`id_key`, a slug), which conversion and the business
  CSV loader now both use. On every binding.
- `resourceLinks(resource, graphId, registry?)` / `resource_links`: each
  link in a resource's JSON to another resource, `{from, to, toGraph, node,
  alias, tile, property, inverseProperty}`, for a link index or edge costs.
  A link's property is its value's own `ontologyProperty`, else the node
  config's for the target's graph, else the edge into the node's (each
  direction on its own; an edge gives no inverse). The target's graph comes
  from the registry, then the resource's `__cache`, then a node config that
  allows one graph. Extension datatypes' `Link` index keys are links too.
  On every binding.
- Each JS extension package (`@alizarin/clm`, `datetime`, `filelist`, `geo`,
  `linked-text`) exports `ready`, a promise resolving once its handlers are
  registered (WASM, and NAPI where the native ext is installed): await it
  before loading a graph that uses them. Python and NAPI extensions
  register on import.
- `RDM.addToGlobalCache()` / `add_to_global_cache()`: the collections the
  RDM holds into core's global RDM cache, which core's renderers read
  concept labels from (the ORM render methods call it).
- Extension ABI 13: an optional batched `render_leaves` (WASM handler:
  `renderLeavesJson(valuesJson, language, configJson)`), a node's values'
  leaves in one call. CLM gives each reference as a `concept_value`;
  filelist gives each file as a `file` leaf, which core shows as an image
  (`![name: alt text](url)`) or a link. And `DeriveProviderInfo`'s optional
  `merge_fn` (`ExtDeriveProvider::merge_declarations`,
  `derive_provider_info_with_merge`; WASM: `mergeDeclarations(configs)`
  beside `derive`), merging the declarations a layered graph's layers make
  of one function. linked-text's unions their `sources` (topmost layer's
  first) and refuses declarations that differ in anything else.
- Layered graph registration. `registerLayeredGraph(baseJson,
  overlaysJson)` / `register_layered_graph` registers a base graph and its
  overlays (lowest first) as one graph under the base's id, replacing what
  was there; with no overlays the base registers alone, as a plain graph.
  Its model reads every layer's nodes and node configs, with the base's
  root, metadata and descriptors; what needs one concrete graph (export,
  schema, mutation, pruning, tree to tiles, registry indices, a model's
  `graph`) refuses it, naming the graph as "registered in layers". A
  function more than one layer declares runs as its provider merges the
  declarations (else the topmost), and a merge's error refuses the
  registration.
  `getGraphMeta` / `get_graph_meta` gives a registered graph's metadata.
  Model wrappers over a graph already registered, plain or layered:
  `forRegisteredGraph(graphId, defaultAllow)` (WASM, NAPI; Python's
  constructor already takes an id), and node configs from one:
  `loadRegisteredGraph(graphId)` / `load_registered_graph`. ORM:
  `graphManager.registerLayeredGraph(base, overlays, defaultAllow?)` (TS) /
  `GraphManager.register_layered_graph(base, overlays)` (Python), both
  giving the base's id and replacing the manager's model of it (TS keeps
  the model's view model class), and TS's
  `ResourceModelWrapper.fromGraphId(graphId, defaultAllow)`, as Python's
  `from_graph_id`. On every binding.

### Changed
- A TS client's collection file (`ArchesClientLocal`,
  `ArchesClientRemoteStatic`: what `RDM.retrieveCollection` loads) is read
  by core, as Python's collections are, so a hand-written or Arches-shaped
  label or note reaches view models as `{id, value}`. A field core can't
  read is dropped with a `console.warn` naming it, the rest loading. A JSON
  file core can't read at all now throws, where `ArchesClientLocal` took a
  JSON parse error for a missing file and tried SKOS XML.
- `loadCollectionJson` / `loadFromSkosJson` (`load_collection_json` /
  `load_from_skos_json`) on an RDM cache return the fields they dropped,
  as `concept <id>: <field>`, where they returned nothing.
- The CSV business-data loader resolves an extension datatype's value
  (e.g. a CLM reference) once per distinct value in the file, as tree
  conversion does per batch, not once per cell; a value that fails to
  resolve is tried, and reported, on each line. Handlers are lent the
  graph's prebuilt node config, not a copy per cell.
- **Breaking**: `MarkdownRenderer` and `FlatMarkdownRenderer` (TS and
  Python) are core's renderers, and no longer walk view models. They take
  a render request's options (`templates`, `maxDepth`, `language`,
  `resourceId`) and `editTree` / `edit_tree`, and refuse the view-model
  callbacks they took before: `conceptValueToUrl`, `domainValueToUrl`,
  `resourceReferenceToUrl`, `geojsonToUrl`, `nodeToUrl` become `templates`,
  or a leaf's `url` set in `editTree`, which is given the render tree
  (`{"@kind": "resource_reference", id, graph_id, title}`,
  `{"@kind": "concept_value", id, concept_id, concept_source, text}`, ...),
  not view models, so a slug, say, is looked up by id. `dateToText`
  becomes editing a date leaf's `text` in `editTree`.
  `extensionToMarkdown` goes: an extension renders its own leaves (as
  filelist's images now do). `render(x)` and `renderValue(x)` take a
  resource or any view model, which renders its own subtree.
- **Breaking**: rendered output differs from the view-model walk's. Dates
  show as stored (TS gave `toISOString()`). A related resource missing
  from the registry is titled by its id. A semantic node with a value of
  its own and children keeps the value, under `"_"` (the walk dropped it).
  Titles and labels inside link markup are escaped.
- **Breaking** (Python): `alizarin.renderers.BaseRenderer` and `Renderer`
  are removed, as TS never exported them.
- **Breaking** (extensions): the extension ABI is 13 (`TypeHandlerInfo`
  gains `render_leaves_fn` / `free_render_leaves_fn`), so extensions must
  be rebuilt against this version.
- **Breaking** (Rust, `alizarin-core`): the registry holds a
  `RegisteredGraph` (one graph, or a base and its overlays registered with
  `register_layered_graph`), which `get_graph`, `registered_graph`,
  `unregister_graph` and `GraphModelAccess::get_graph` return; it reads
  through `GraphLookup`, and `as_static()` / `require_static(what)` give
  the single graph. `registered_static_graph(id, what)` is the registry's
  plain-only lookup. `GraphModelAccess::get_graph_arc` is removed and
  `set_graph_nodes` / `_edges` / `_nodegroups` return `Result`.
  `GraphSource::graph` returns `Result`. Card serialisation, the value
  cache and label resolution take any `GraphLookup`. What needs one
  concrete graph (export, schema, mutation, pruning, tree to tiles,
  registry indices, an aggregate's member graphs) refuses a layered one
  with an error saying so.
- Python: `GraphManager.register_graph` under an id already registered
  drops the manager's model of it, so `load_graph` builds one over the new
  graph (it kept the old model, and listed the id twice).
  `ResourceModelWrapper.from_graph_id` no longer registers the graph again
  or copies it: its nodes come from core's model and `graph` is read when
  first asked for. An unregistered id is now a `KeyError` (it was a
  `ValueError`). The display and render node configs load from the
  registered graph (`load_registered_graph`), as before but without its
  JSON.
- The JS extension packages (`@alizarin/clm`, `filelist`, `geo`,
  `datetime`, `linked-text`) ship their WASM as a separate
  `dist/<ext>_bg.wasm` beside the bundle, as core does, instead of inlined
  as base64 (about a third of each bundle). A browser fetches it
  (`new URL(..., import.meta.url)`, which a consumer's bundler emits as an
  asset), Node reads it, and each package's `setWasmURL` names another
  source before it loads. `@alizarin/<ext>/inline` keeps the
  self-contained build, and `alizarin/full` uses it. Registration now
  waits for the WASM load, so await a package's `ready` rather than a
  tick. On `@alizarin/clm`, a base URI set before its WASM has loaded is
  held and applied once it has. Core exports `extensionWasmLoader` and
  `loadExtensionWasm` for extensions.

### Fixed

- A `SkosCollection` JSON file whose concept's `altLabels`,
  `hiddenLabels`, `scopeNotes` (or `definitions`) aren't exactly
  `{lang: [{id, value}]}` no longer fails to load, losing the whole
  vocabulary (since alpha.153). Each is read from `{lang: [value]}`,
  `{lang: value}` or a bare value (English, as a translatable string), a
  value being a string, Arches' JSON literal (`"{\"id\": ..., \"value\":
  ...}"`, as in its SKOS), `{id, value}` or Arches' string `{value,
  direction}`; one without an id takes one derived as a parsed label's. A
  field in any other shape is dropped and reported against its concept
  (`SkosConcept.dropped`, the loaders' warnings), not the collection.
- A browser bundle of a site that installs an extension's JS package no
  longer pulls in `@alizarin/napi`. Each package's `browser` field maps
  its optional NAPI peers away, and `@alizarin/filelist` lost a leftover
  second NAPI registration that imported `@alizarin/napi` directly.
- A layer or CSV `uuidNamespace` that isn't a UUID is an error
  (`Namespace '…' is not a UUID`), on every binding, instead of a panic
  inside the WASM.
- Memory that was never freed:
  - Registering a graph again (`registerLayeredGraph`, e.g. a layer
    switch; Python's `register_graph` / `register_layered_graph`) released
    nothing. Each registration kept another core model, with its indices
    and merged graph. The manager now releases the model it replaces
    (`releaseModel` / `release_model`, on every binding;
    `registeredModelCount` / `registered_model_count` count them). The
    replaced model's instances are refused ("model not found"), not served
    a superseded graph, and on WASM that is a thrown error, not a panic.
  - On WASM, no resource instance was ever freed. Its tile loader, kept by
    the backend wrapper, reached the instance and so the wrapper: a cycle
    through Rust that GC can't see. The loader now holds only the store.
  - `getMemoryUsage().wasmMemory` reports the module's linear memory. It
    read Node's `arrayBuffers`, which doesn't count it, so it stayed near
    1 MB. Linear memory only grows (Rust reuses what it frees), so watch
    whether it levels off.
- On WASM, the JS collector doesn't count a handle's memory, which is the
  module's, so it seldom collects a graph, resource or instance: a parsed
  graph keeps ~80 KB of WASM memory behind a few bytes of JS. Pages churn
  enough JS to collect them, but a long batch job (tests, builders) can run
  out of memory, and yielding to the event loop (which finalizers need)
  doesn't make it collect. `Graph` and `Resource` now have `free()`,
  releasing the backend's copy at once, and an instance wrapper's
  `release()` (`instance.$.release()`) now frees the backend's wrapper too,
  not only its tiles, and is a no-op if called again. On NAPI, whose
  collector counts its handles, `free()` is a no-op; Python's are
  refcounted. Release an instance before freeing its resource. Better
  still, parse each graph once and reuse it.

## 2.0.0-alpha.164

### Added
- Rendered text: a Derive function can write a `string` value whose
  language entries carry value parts (`parts`, beside `value`; types in
  `alizarin_extension_api::rendered`), and display shows each part as its
  datatype shows: by its node's config, with the display's RdmCache,
  resource registry and extension handlers, falling back to the text as
  written where it can't (still a bare id, or no text form). `value` holds
  the text as written, for anything reading it as a plain string. On every
  binding (core's display).
- `NodeConfigManager::add_node`: one node's config from its datatype and
  raw config, as `build_from_graph` gives it.
- linked-text: rendered text leaves links and embedded values to display.
  A link without a label shows its target's name in the display's language
  (from the resource registry, which a resource's `__cache` fills), else
  `model/key`; an embed shows as its node does: a boolean's or domain
  value's label, a concept's or reference's label, a linked resource's
  name, a `duration` in its `display` form. Before, a link showed
  `model/key`, and only `number`, `boolean`, `date`, `edtf`, `url` and
  `non-localized-string` embeds were shown, as stored; the rest were left
  as written.
- datetime: node config `display`, `iso` (the default),
  `friendly:verbose`, `friendly:short` or `friendly:compact`, shows values
  as `8 hours 38 minutes 24 seconds`, `8hrs 38mins 24secs` or `8h 38m 24s`
  (English; ISO beyond what jiff holds). It may change once set.
- Layer composition warns when a layer's tile in a single-valued nodegroup
  hides a lower layer's value for a node it leaves empty. An override of a
  value is still silent.

### Changed
- Layer composition: a layer's tile with no values in a single-valued
  nodegroup no longer overrides the tile below it.

### Fixed
- JS (WASM and NAPI): node configs load for another graph under an id
  already loaded (the model with a layer's nodes added, or mutated), and
  `wrapper.graph = …` loads them. Before, the second graph was skipped, so a
  layer's new nodes had no config (a boolean showed no label).

## 2.0.0-alpha.163

### Fixed
- Python extensions require exactly their own `alizarin` release
  (`alizarin==2.0.0a163`), not that release or later. With `>=`, pip could
  choose an older 2.0 beta, which sorts above every alpha, and the extension
  failed to register against its different ABI.
- datetime: `duration` and `relative-time` give an `Ordered` index spec with
  no keys for no value, and for a `relative-time` on another epoch than its
  node's default. Before, they gave none, so a host classifying a field by a
  null value's spec read it as `DetailOnly`, and refused range queries on it.

## 2.0.0-alpha.162

No changes from 2.0.0-alpha.161.

## 2.0.0-alpha.161

### Added
- A datatype's handler can refuse a node config: graph mutations that add a
  node, change its config or change its datatype ask it first, and fail with
  its reason (`check_node_config` natively, `checkNodeConfig(old, new)` for a
  JS handler on WASM).
- `quantize::ordered_bounds` reads a query bound for an extension's `Ordered`
  datatype exactly as the index read its values: through the handler's
  coerce and index spec.
- A JS handler on WASM can give `coerceJson` and `renderDisplayJson`, the same
  as `coerce` and `renderDisplay` but over JSON text, used in their place:
  for a handler whose logic is WASM, the value no longer becomes a JS object
  on the way in and out. clm, filelist and linked-text give them;
  `treeToTiles` over references and file lists is about a third faster on
  WASM.
- The datetime extension (`@alizarin/datetime`, `@alizarin/datetime-napi`,
  `alizarin-datetime`): the `duration` and `relative-time` datatypes, a
  length of time and a position counted from a named epoch. A value is
  whole ticks on its node's scale (config `unit`, `precision`; for
  `relative-time`, `epochRequired` and `epochDefault`), read and shown as an
  ISO 8601 duration, and indexed as `Ordered`. A node's scale and default
  epoch are fixed once set.
- `extensionRenderDisplay` / `extension_render_display` take the node's
  config as an optional last argument, for a datatype whose display depends
  on it, as `duration` and `relative-time` do.

### Performance
- clm compiles its UUID check once, where it compiled a regex for every value
  it coerced: the bulk of a reference's coerce. clm and filelist move their
  results where they copied them. A native extension's display value, when
  it is its tile data, is parsed once. Together, `treeToTiles` over
  references and file lists is about twice as fast natively and on NAPI.
- A batch conversion resolves each distinct extension value once, and
  repeats reuse the result: a reference given as a label is about a quarter
  faster to convert where a few list terms recur across many resources
  (less in parallel, on Python). A handler's `resolve_markers` must give
  the same result for the same value, node config, language and concepts.

### Changed
- **Breaking:** extension ABI 12. Every native extension must be rebuilt
  against this version; an older build is refused at registration. coerce and
  display render take their value (and coerce its node config) by pointer,
  where they took JSON text, so nothing is serialized to reach the
  extension and a node's config is never copied per value. Display render
  gets the node's config.
- A JS handler's `renderDisplay(value, language, config)` gets the node's
  config. The config every callback gets is converted once per node and
  shared by every call, so it is frozen: a handler that wrote to it now
  fails.
- A resource's descriptors render an extension's value with its node's
  config.
- **Breaking:** the Python packages (`alizarin` and every extension) need
  Python 3.10 or later; wheels are `abi3` from 3.10. Python 3.9 has been
  end-of-life since October 2025. Stay on 2.0.0a160 for 3.9.
- The native module's type stub (`alizarin/alizarin.pyi`) has real types,
  written by pyo3-stub-gen from the Rust side, where it had `Any` for every
  parameter and return. mypy can now catch a wrong argument type across the
  Rust boundary, not only a misspelt name.
- The Python extensions (`alizarin_clm`, `alizarin_filelist`, `alizarin_geo`,
  `alizarin_linked_text`, `alizarin_pg`) are marked typed (`py.typed`), with
  a stub for each native module, so type checkers read their annotations.

### Fixed
- A batch conversion that isn't strict reports each value it leaves out
  because it can't be coerced (`name: value not stored: …`) in its
  `warnings`, on every binding, where it dropped them without a word. A
  reference given in the form `tilesToTree` writes it, with its labels, is
  one: a tiles-to-tree-to-tiles round trip loses its references, and now
  says so.
- Python's `GraphManager.getResource` raises a clear `ValueError` for a registered
  resource with no graph id, where it passed `None` on to `load_graph`.

## 2.0.0-alpha.160

### Added
- The linked-text extension (`@alizarin/linked-text`,
  `@alizarin/linked-text-napi`, `alizarin-linked-text`): a `linked-text`
  datatype, translatable text holding links to other resources,
  `[[model/key|label]]`, and embedded values of the resource's own nodes,
  `{{#a.b}}` from the root or `{{#.a.b}}` from the node down (its own tile and
  the tiles under it, child nodegroups included). Its tile value has a
  `string` node's shape. `model` is a slug the node's config maps to a graph
  id (`{"models": {"place": "<graph id>"}}`), and a link's target is the
  resource alizarin's mutations give that key; a link without a model, or
  with one the config doesn't map, fails conversion. Links are cached as
  related resources. Display shows links as their labels; search is plain
  text without the embeds. Its `linked-text` Derive function renders the
  node, embeds resolved, into a `string` node in a child nodegroup, one tile
  under each source tile.
- Derive functions have an `on_render` mode: computed only for
  human-readable output (display JSON), never stored, and again only after
  the tiles change. `toDisplayJson` / `to_display_json` runs them.
- Extensions can keep what their values need in a resource's value cache. A
  handler's `cacheEntries(value, config, lookups)` (JS, WASM) or
  `cache_entries_fn` (C ABI) gives `{store: {key: entry}}`, keyed by what the
  value holds, so an entry is kept once however many values use it.
  `lookups.resource(id)` is a related resource's entry. Once a cache is loaded,
  an entry is read with `extensionCacheEntry(store, key)` (JS) /
  `extension_cache_entry` (Python), or from native code with
  `alizarin_extension_api::host::extension_cache_entry`. A handler without
  `cacheEntries` has its `indexSpec` keys cached: `Link` keys as related
  resources, concept keys as concepts. JS handlers can now give `indexSpec`
  on WASM (clm's does), and a handler with only `indexSpec` or `cacheEntries`
  registers.
- `cachedConceptValue(collectionId, valueId)` / `cached_concept_value`: a
  concept value as loaded caches hold it. It is a renderer's fallback for a
  collection the RDM lacks; a cache holds only the concepts its resource
  uses, so null means "not cached". `clearLoadedValueCaches` /
  `clear_loaded_value_caches` empties these stores.
- A registry's `relatedEntry(id)` / `related_entry`: the resource's entry as
  a value cache holds it, or null if the registry doesn't hold it.

### Changed
- **Breaking:** `__cache` holds tables keyed by id, not entries keyed by tile
  and node: `{resources: {id: entry}, concepts: {collectionId: {id, name,
  concepts}}, extensions: {store: {key: entry}}}`, each kept once. A cache in
  the old shape reads as empty: rebuild it with `populateCaches` or
  `getValueCache`. Loading a resource with its caches (`mergeFromResources`
  with `includeCaches`) puts its related resources into the registry as
  summaries (never over a full resource), and its concepts and extension
  entries into the stores above.
- **Breaking:** `getValueCache` / `get_value_cache` is built in core, from all
  of a resource's tiles, rather than from the view models already read, and
  returns the tables above. On JS, related resources the store doesn't know
  are loaded through its client and the cache rebuilt once; Python has no
  client, so they are left out. `getMeta` is called with each related
  resource's entry (it took a view model) and may be async.
  `populateCaches` / `populate_caches` returns `warnings` too (an
  extension's `cacheEntries` failing for a value).
- **Breaking:** the view models' `__forJsonCache` is removed; nothing calls
  it now.
- A related resource's view model finds its entry in the store, and a concept
  value its label in loaded caches when the RDM lacks the collection, so
  values render without their tile's cache entry. `getDescriptors` /
  `get_descriptors` prefers a loaded resource's own descriptors over its
  cache entry.
- Descriptors read related resources' names from the store (a
  `ResourceLookup`: the registry, or the resource's own `__cache` in a batch
  merge). Rust: `build_descriptors_with_diagnostics` and
  `build_descriptors_with_context` take `Option<&dyn ResourceLookup>` in
  place of the cache.
- **Breaking (extensions):** `ABI_VERSION` is 11. `TypeHandlerInfo` gained
  `cache_entries_fn`, `free_cache_entries_fn` and `set_host_fn`, so every
  extension must be rebuilt (a stale one is refused at registration).

### Fixed
- A translatable string read from a JSON object took its default language
  from the map's first key, which varies from one process to the next. It is
  now "en" if the string has it, else its lowest language code. Graph names
  without "en" were the ones affected.

## 2.0.0-alpha.159

### Changed
- **Breaking:** descriptors are per language, as Arches stores them:
  `{"en": {"name", "map_popup", "description"}, "de": {...}, "slug", "point"}`.
  Core computes them in the process's descriptor languages
  (`setDescriptorLanguages` / `set_descriptor_languages`, default `["en"]`;
  `getDescriptorLanguages`) and in every language the resource already
  holds, so none is lost on a round trip. The former flat form
  (`{"name": ...}`) still reads, as "en". A string node's text is the
  language's own (none is `""`, as in Arches); a domain value falls back as
  Arches' does. The slug is rendered in "en" alone, so ids never depend on
  the languages.
  - JS and Python: a descriptor read (`getName`, `getDescription`,
    `getMapPopup`, a descriptors object's `name`/`mapPopup`/`description`)
    is a `DescriptorString`: a `String` (JS) or `str` (Python) in the
    current language, else "en", else the lowest code held, with `get(lang)`,
    `language`, `languages` and `translations`. In JS compare with
    `String(...)` or `==`, not `===`. Setting one to a plain string sets the
    current language's; a `DescriptorString` or a `{lang: text}` map sets
    every language's; null removes it in all.
  - JS: `getDescriptors()` returns a `ResourceDescriptors` wrapper over
    core's JSON, adding `get`, `set` and `languages`; WASM's
    `StaticResourceDescriptors` class is gone, and the handle's
    `getDescriptors` returns core's JSON, as NAPI's does.
  - Python: `StaticResourceDescriptors`' fields are `by_language`, `slug` and
    `point`, with `name`/`map_popup`/`description` as properties;
    `get_descriptors()` returns one (it returned a dict).
  - Rust: `StaticResourceDescriptors` holds `languages:
    BTreeMap<String, LanguageDescriptors>`, `slug` and `point`; read with
    `get(DescriptorField, Option<&str>)` or `name()` / `description()` /
    `map_popup()` (the current language), write with `set`.
    `build_descriptors_with_diagnostics` and `build_descriptors_with_context`
    take the languages to compute.
- **Breaking:** a graph with a node, other than its root, that has no alias
  (null or "") is not registered: `register_graph` (and a graph's
  `register`, a model's registration and a prebuild import) is an error
  naming the nodes. A resource's tree is keyed by alias, so such a node's
  data was dropped without a word; Arches gives every node an alias when it
  saves a graph, so only hand-made or old test graphs lack them. Give the
  nodes aliases (as Arches would: the node's name slugified, `_n1`, `_n2`…
  for repeats). Rust: `register_graph` and `register_graph_owned` return
  `Result<(), String>`.
- **Breaking (JS):** `ResourceInstanceWrapper.wasmWrapper` (a resource's
  `$.wasmWrapper`) is renamed `handle`, as on `Graph`, `Tile` and `Resource`:
  it holds NAPI's instance wrapper on NAPI. `IInstanceWrapper` declares it
  and `getDescriptors`. Use `$.handle`.
- Python: the native module `alizarin.alizarin` has a type stub listing its
  classes, methods and parameters (types are `Any`).
  `alizarin.pseudos.HAS_RUST_PSEUDOS` is gone: the package has never loaded
  without the native module.
- Python: the package is typed (it has a `py.typed` marker), so consumers'
  type checkers read its annotations and the native module's stub; mypy
  reports no errors over it, and CI keeps it so. Annotations corrected on
  the way: a view model's `_create` and `get_view_model` take
  `tile: Optional[StaticTile]`; `IWKRM`'s members are read-only properties,
  with `meta` optional, so `WKRM` satisfies it; `IPseudo.parent_value` is
  read-only; `IRIVM` and `IViewModel` no longer list the parent pseudo, a
  name-mangled private member that no class could match;
  `ResourceInstanceWrapper.semantic_child` returns
  `PseudoValue | PseudoList | None`; `CUSTOM_DATATYPES` holds a datatype's
  name or a `CustomDatatype` (an extension's class with a static `_create`).
- Python extensions: `alizarin-clm`, `-filelist`, `-geo` and `-pg` publish
  an sdist alongside their wheels, as `alizarin` does, so they install
  (building with a Rust toolchain) where there is no prebuilt wheel, such
  as Linux aarch64 or musl.
- Docs: the install pins are the current alpha (they had stayed at a147),
  and the LLM reference's `cargo add` pins exactly (`@=`): without the `=`,
  cargo picked the paused beta.9.
- Python: the native module and the four Python extensions are built on
  pyo3 0.29 (from 0.21) and pythonize 0.29, clearing pyo3's security
  advisories (an out-of-bounds read in `PyList`/`PyTuple` iterators, fixed
  in 0.29). Nothing a Python caller sees changes (the stub and binding
  manifest are unchanged); the modules still declare that they need the GIL
  (`gil_used = true`).

### Fixed
- Graphs and business data that Arches writes but alizarin refused (found
  with upstream Arches' own test exports; all bindings): a node with
  `"config": null` (an unconfigured node, often the root) is read as `{}`
  and written back as `{}`; a card's widget row with no `visible` (older
  exports) is visible, Arches' default; a resource instance with no `name`
  (exports from before Arches 7) has an empty name.
- Descriptors from Arches' primary descriptors function are computed as
  Arches computes them (checked against its own exports; all bindings). A
  `<Node Name>` is the node of that name in the configured nodegroup, not the
  first of that name anywhere in the graph. Its value comes from that
  nodegroup's first tile by sortorder only: a later tile's value no longer
  stands in when the first has none (that gives "", so a blank descriptor is
  "Undefined"). A node the tile has no key for keeps its placeholder, as does
  a config with no nodegroup. Unlike Arches, descriptors never depend on the
  order tiles come in: tiles of equal sortorder (or none) go by tile id,
  where Arches leaves them to the database, and the slug takes the first of
  its tiles with a value in that order, not as they came; nor do they fall
  back to the descriptors a resource has stored. Display values follow
  Arches' datatypes: a domain value is its option's label (it was the id),
  a domain value list
  its labels comma-joined (it was ""), a file list its URLs joined by " | "
  (it was ""), a concept list's labels comma-joined, and a boolean its node's
  label for true or false (it was "true"/"false"; Arches writes Python's
  "True"/"False"). Unchanged and alizarin's own: a url is its label (Arches
  writes the url's JSON), the slug, and a multicard function's aliases
  (which now render domain values and files the same way).
- JS: WASM initialises inside Electron (e.g. Cypress's runner). Electron's
  renderer has `process.versions.node`, so it took the Node path and its
  synchronous `WebAssembly.Module` compile, which Chromium refuses on the
  main thread; the Node path now also requires no `window`. (From `main`,
  #6.)
- Python extensions: clm's reference-handler capsule and filelist's handler
  capsule named themselves with a `CString` freed on return, which the
  capsule kept (CPython doesn't copy the name) and alizarin read when
  registering: a use-after-free. Their names are `'static` now, as geo's
  and pg's were. A capsule alizarin can't read is an error, not a null.
- Python: `get_view_model` returns a view model, not a coroutine, when it is
  given an awaitable value (each `_create` handed back its re-call on the
  resolved value un-awaited).
- Python: a value without a tile no longer raises `AttributeError` reading
  its tile id from the value cache or in each datatype's `_create`
  (`tile.data` was read outside the `if tile:` guard).
- Python: the value-cache entries (`ConceptValueCacheEntry` and the rest)
  default `meta` and `_` to a fresh dict and list rather than None.
- `utils.buildResourceDescriptors` no longer throws when a descriptor's
  semantic node has no value (its tile absent or not permitted): it reads
  each placeholder's node alone, as it already did for unfilled ones.

## 2.0.0-alpha.158

### Added
- `summaryToMetadata(json)` on WASM, as NAPI's and Python's; it and
  `ResourceSummary.toMetadata()` / Python's `StaticResourceSummary.to_metadata()`
  give core's metadata header for a summary (golden
  `resource.summary.metadata` on every route).
- The handles' wrappers, from `js/static/handles` (phase 2 of
  `notes/static-wrapper-design.md`): `Graph`, `Resource`, `Tile` and
  `ResourceRegistry`, camelCase and the same on WASM and NAPI.
  - `Graph` is read-only, one per handle (`Graph.from`, `fromJson`,
    `create`): it reads each field from its handle once and keeps it, frozen,
    so `graph.nodes` is the same array of `Node`s on every read and writing to
    one throws. On NAPI a `nodes` read was 3.3 ms each; through `Graph` it
    is paid once per handle (about 4 ms; 6 ms on WASM, whose handle read
    was cheap), then 0.02 ms. `getNode`, `getNodeByAlias`, `getNodegroup`,
    `getChildEdges` and `meta` are Python's `StaticGraph`'s;
    `overrideDescriptorTemplate` changes it in place and reads it again.
  - `Tile` and `Resource` read and write through to their handles. A
    resource's `tiles` and `resourceInstance` are copies: set them to write
    edits back.
  - `ResourceRegistry` gives `getFull` / `getAllFull*` as `Resource`s and
    `getSummary` as a `ResourceSummary`; its other calls are on `handle`.
- A resource handle's `resourceinstance` is settable on WASM and NAPI (core's
  JSON for one; anything else throws), as Python's field is.
- Python's `StaticGraph` holds by name the core fields it kept in `extra`
  (`source_identifier_id`, `is_active`, `has_unpublished_changes`,
  `is_copy_immutable`, `resource_instance_lifecycle`, `spatial_views`,
  `group_permissions`, `user_permissions`), written only when set, as core
  does.
- NAPI's tile handle sets `nodegroup_id`, `sortorder`, `resourceinstance_id`
  and `provisionaledits`, as WASM's does: every tile field is settable on
  both. The binding manifest now records which properties have a setter
  (`settable`) on WASM and NAPI, and the parity test checks it, so a setter
  on one binding only fails until it's matched or given a `settable_why`.
- `summariesFromBusinessDataJson(json)` on NAPI and Python
  (`summaries_from_business_data_json`): a business data file's resource
  summaries without their tiles, as WASM's
  `StaticResourceSummary.summariesFromBusinessDataJsonString`, which now reads
  them through core too (golden `business_data:summaries`). WASM now has the
  free function too, so the call is the same on both JS backends.
- `constructStatic(kind, value)` on WASM, as NAPI's and Python's
  `construct_static`: a static type built by core from a JS object, as core's
  JSON.
- The static types' wrappers, from `js/static/wrappers` (the first step of
  `notes/static-wrapper-design.md`, which will replace the `Static*` classes):
  `Node`, `Nodegroup`, `Edge`, `Card`, `Constraint`, `CardsXNodesXWidgets`,
  `FunctionsXGraphs`, `Publication`, `GraphMeta`, `ResourceDescriptors`,
  `ResourceSummary`, `ResourceMetadata`, `ResourceReference` and
  `TranslatableString`. Each reads and writes core's JSON through camelCase
  fields (`node.nodeId`, `node.isTopNode`, `card.helpText`), the same on WASM
  and NAPI; `toJSON()` is core's JSON. `TranslatableString`'s text is the
  current language's, else English's, else the lowest language code's.
- Core's `canonical_static` / `construct_static` read `resource_summary`,
  `resource_metadata` and `resource_reference`, so the summary, metadata and
  reference wrappers have `create` too.
- Python's `StaticGraphMeta` holds every field core's does (`author`,
  `description`, `subtitle`, `version`, `root`, the counts `nodes`, `edges`,
  `nodegroups`, `cards`, ..., and Arches' other fields in `extra`);
  `from_dict` is core's reading and `to_dict` core's JSON. A graph's `meta`
  fills them. `StaticConstraint.from_dict`, `StaticResourceDescriptors.empty()`
  / `is_empty()`, and `StaticTranslatableString.set()` / `languages`, as the
  TS wrappers'.

### Changed
- **Breaking (summaries and metadata, JS):** the ORM hands out the wrappers,
  the same on WASM and NAPI (phase 3 of `notes/static-wrapper-design.md`).
  - `StaticStore.getMeta` gives a `ResourceMetadata` and `loadAllSummaries`
    `ResourceSummary`s: read `meta.resourceInstanceId`, `summary.graphId`
    for `resourceinstanceid`, `graph_id`.
  - An `ArchesClient`'s `getResourceSummaries` returns `ResourceSummary`s;
    a custom client builds them with `ResourceSummary.create(json)` or
    `ResourceSummary.fromBusinessData(text)`.
  - `buildResourceDescriptors` gives a `ResourceDescriptors`
    (`descriptors.mapPopup` for `map_popup`), and takes the model's nodes.
- **Breaking (the ORM's nodes, JS):** a model's nodes, nodegroups and edges
  are `Node`s, `Nodegroup`s and `Edge`s, read camelCase (`node.nodeId`,
  `node.nodegroupId`, `node.isTopNode`, `edge.domainNodeId`), the same on WASM
  and NAPI. Before, they were WASM classes on WASM and plain JSON on NAPI.
  - `getNodeObjects`, `getNodeObjectsByAlias`, `getNodeObjectFromAlias` /
    `FromId`, `getRootNode`, `getChildNodes`, `getNodegroupObjects` and
    `getEdgeObjects` read the backend once per model and give the same frozen
    objects on every call. Writing to one throws: a graph changes through its
    mutations.
  - A pseudo value's `node`, a semantic view model's `__node`, a pseudo
    list's `node` and a view model's `__create(tile, node, ...)` are `Node`s;
    so is what `assign` and `NodeConfigManager.retrieve` take. A `$edge` read
    gives an `Edge`. `addCard` takes a nodegroup id or a `Nodegroup`.
  - `getDefaultWidgetForNode` takes anything with a `datatype`.
  - `staticTypes` exports the wrappers (`staticTypes.Node`, `Graph`, ...)
    beside the `Static*` names, which go once nothing uses them.
- **Breaking (the ORM's graphs, JS):** the ORM takes and gives a `Graph`, not
  a backend's graph handle or JSON.
  - `new ResourceModelWrapper(wkrm, graph, ...)`, `new GraphMutator(graph)`
    and `nodeConfigManager.loadFromGraph(graph)` take a `Graph`
    (`Graph.fromJson(text)`, `Graph.create(json)`); anything else is refused
    with a TypeError naming it. `GraphMutator.apply()` and a model's `graph`
    give a `Graph`, read camelCase (`graph.graphId`, `graph.root.nodeId`); a
    model's `graph =` takes one.
  - A client's `getGraph(meta)` / `getGraphByIdOnly(id)` give a `Graph`;
    `getGraph` and `graphToGraphFile` take a `GraphMeta`. `getGraphs()` gives
    a `GraphResult` of `GraphMeta`s on every client (the remote ones gave
    Arches' JSON).
  - The WKRM is one class on every backend (`WKRM`, as `getWKRMClass()`),
    read-only, whose `meta` is a `GraphMeta`; `createWKRM` takes a `GraphMeta`
    or core's JSON for one. Its model name is the name's text in the current
    language, as `TranslatableString.toString()`.
  - `getEdgeObjects()` is `graph.edges`, a frozen list; `addCard` and the
    mutator's other translatable options take a string or a
    `TranslatableString`.
  - `buildResourceDescriptors` takes a graph's `functionsXGraphs` (a `Graph`).
  - `staticTypes.createStaticGraph(...)` gives a `Graph`.
- **Breaking (the ORM's resources, JS):** the ORM takes and gives a
  `Resource` and a `ResourceRegistry`, not a backend's handles.
  - `staticStore.registry` (and a client's `registry`) is a
    `ResourceRegistry`; setting it, or `new StaticStore(registry)`, takes one
    (`new ResourceRegistry()`) and refuses a handle. Its calls are the
    handle's, camelCase: `loadFromBusinessDataBytes`, `getFull`,
    `getAllFullForGraph`, the indexes, `memoryStats`, the Aggregate calls.
    A native call that takes a registry (`toDisplayJson`, the card
    serialisers) takes `registry.handle`.
  - `getFull`, `getAllFull`, `getAllFullForGraph`, a client's `getResource` /
    `getResources` (the remote client's too, which gave Arches' JSON), and the
    store's `loadAll`, `loadOne` and `ensureFullResource` give `Resource`s:
    read `resource.resourceInstance.resourceInstanceId`, not
    `resource.resourceinstance.resourceinstanceid`.
  - `fromStaticResource`, `makeInstance` and the instance wrapper take a
    `Resource`: wrap a parsed handle with `new Resource(handle)`.
    `findStatic` gives one, and an instance's `$.resource` is one.
  - `mergeFromResources` takes `Resource`s or core's JSON for them, and
    leaves them as they were (it never consumed them; the old comments said
    otherwise).
- **Breaking (the ORM's tiles, JS):** the ORM takes and gives a `Tile`, not a
  backend's tile handle.
  - A value's `tile` (`pseudo.tile`, `getTile()`) is a `Tile`, read
    camelCase (`tile.tileId`, `tile.nodegroupId`, `tile.sortOrder`); setting
    it, or `updateValue(tile)`, takes one (`Tile.create(json)`, or a
    resource's `getTiles()`) and refuses a handle.
  - The store's `loadTiles` and a client's `getResourceTiles` give `Tile`s.
  - `assign` and `isNodegroupPermitted` take a `Tile` (or null).
  - `$commit()` is unchanged: its `upserted` is core's JSON for each tile, now
    typed as such (it was typed as a handle).
- **Breaking (new graphs, JS):** `staticTypes.createStaticGraph(props)` is
  gone: `Graph.new({name, rootAlias, isResource, author?, description?,
  graphId?, rootOntologyClass?, ontologyId?}, published = true)` builds the
  graph in core (its `CreateGraph` mutation), as Python's new
  `StaticGraph.new(name, root_alias, is_resource, ...)`. What differs: the
  root alias is given (it was the slugified name); the graph id is made from
  the name unless `graphId` is given (it was random), and the root's id from
  the graph's (it was the graph id); a branch's root is a collector, as Arches
  requires; colour, slug, subtitle, version and the like are set by mutations
  or on the JSON, not here.
- **Breaking (static types, JS):** `staticTypes` no longer exports the
  backend's classes under `Static*` names. `StaticGraph`, `StaticGraphMeta`,
  `StaticNode`, `StaticNodegroup`, `StaticEdge`, `StaticCard`,
  `StaticCardsXNodesXWidgets`, `StaticConstraint`, `StaticFunctionsXGraphs`,
  `StaticPublication`, `StaticTranslatableString`, `StaticResource`,
  `StaticResourceSummary`, `StaticResourceMetadata`, `StaticResourceReference`,
  `StaticResourceDescriptors` and `StaticTile` are now types only: core's JSON
  for each. Construct and read through the wrappers instead: `new
  StaticNode(json)` is `Node.create(json)` (likewise `Nodegroup`, `Edge`,
  `Card`, `CardsXNodesXWidgets`, `Constraint`, `FunctionsXGraphs`,
  `Publication`, `GraphMeta`), `new StaticTile(json)` is `Tile.create(json)`,
  `new StaticResource(json)` is `Resource.create(json)`, `new
  StaticGraph(json)` is `Graph.create(json)`, `new
  StaticTranslatableString(text, lang)` is `TranslatableString.from(text,
  lang)`, and `StaticNode.compare(a, b)` is `Node.compare(a, b)`. The
  wrappers read camelCase (`node.nodeId`, `tile.tileId`, `card.helpText`).
  `StaticResourceRegistry` is gone: use `ResourceRegistry`. The old names
  were proxies that built WASM's class or NAPI's by backend; the wrappers are
  the same on both. `StaticValue`, `StaticConcept`, `StaticCollection` and
  `StaticDomainValue` are unchanged.
- Python: the native registry class is `RegistryHandle`, as on WASM and
  NAPI (`alizarin.alizarin.ResourceRegistry` is now
  `alizarin.alizarin.RegistryHandle`). `alizarin.ResourceRegistry` is
  unchanged: it is the same class, and still Python's public name for it.
- **Breaking (extensions):** a datatype's `__create(tile, node, value, ...)`
  gets a `Node`: read `node.nodeId`, not `node.nodeid`. Its `tile` is a
  `Tile`: read `tile.tileId`, not `tile.tileid`. `@alizarin/clm` and
  `@alizarin/filelist` do; an extension built for an earlier alpha needs the
  same change, and its `alizarin` peer pin the release that has it.
- **Breaking (WASM handles):** `ResourceHandle.fromSummary` is gone; the free
  function `staticResourceFromSummary(json)` takes core's JSON for a summary,
  as NAPI's and Python's. `RegistryHandle.insert` takes core's JSON for a
  summary, as NAPI's (a WASM summary still works: it is read through its
  `toJSON`).
- **Breaking (Python):** `StaticResourceSummary` holds core's summary fields
  (`name`, `descriptors`, `metadata`, the timestamps and lifecycle state), with
  `from_dict` / `to_dict` over core's JSON; `displayname` and
  `displaydescription`, which core never had, are gone: use `name` and
  `descriptors.description`.
- **Breaking (Python):** `StaticTranslatableString`'s `str()` and `get()` take
  the current language's text, else English's, else the lowest language
  code's, as core does (before: English first, and `get(key, default)` with
  no fallback). `get(lang)` takes a language and no default.
- Python's `StaticResourceDescriptors.to_dict()` and
  `StaticResourceMetadata.to_dict()` leave out fields core leaves out when
  empty, rather than writing `null`: core's JSON.
- **Breaking (native classes):** the graph, resource, tile and registry
  classes are the handles, one name on WASM and NAPI: `GraphHandle`,
  `ResourceHandle`, `TileHandle`, `RegistryHandle`. They were WASM's
  `StaticGraph` / `StaticResource` / `StaticTile` / `StaticResourceRegistry`
  (from `pkg`) and NAPI's `NapiStaticGraph` / `NapiStaticResource` /
  `NapiStaticTile` / `NapiStaticResourceRegistry`. `js/static-types` gives
  the wrappers over them (`Graph`, `Resource`, `Tile`, `ResourceRegistry`).
- **Breaking (in-place graph changes):** a graph handle is a snapshot that
  changes in place in one way only, `overrideDescriptorTemplate` (was
  `setDescriptorTemplate`), on the graph handle and as the registry
  function on every binding (Python's `override_descriptor_template`; core's
  `override_registered_graph_descriptor_template`). The name says the change
  is this copy's, unrecorded; a migration's change is still the
  `SetDescriptorTemplate` mutation, unchanged. WASM's graph handle loses its
  list setters (`nodes`, `edges`, `nodegroups`, `cards`,
  `cards_x_nodes_x_widgets`), which NAPI never had and nothing used: a graph
  changes through its mutations, which give a new graph.

### Fixed
- A graph handle's `ontology_id` is core's JSON on WASM and NAPI: one id as
  a string, several as a list. Both gave a list for one.
- The ORM frees WASM's `populate` result once read: it held a copy of the
  resource's values on the WASM heap, which garbage collection can't see, so
  loading many resources in one go could run WASM out of memory.
- The value cache (`$.getValueCache`) leaves out values on a tile with no id
  yet, as Python's does. JS cached them under an id made on a copy of the
  tile, which nothing could look up.

## 2.0.0-alpha.157

### Added
- `RDM.loadCollectionsForTree(tree, graphId)` (Python
  `RDM.load_collections_for_tree`, async on both) loads the collections a
  tree's values are looked up in into core's global RDM cache, before tree to
  tiles: each resolvable node's collection (extension datatypes included)
  where the tree has a value, against a registered graph. Only those the cache
  lacks are retrieved, through `retrieveCollection`. Resolves to the ids,
  sorted. It stands in for the lazy loading `RDM.resolveLabels` used to do.
- `collectionsForTree(treeJson, graphId)` on every binding (Python
  `collections_for_tree`): just the ids, from core.

### Changed
- `tile.data` is one write-through `Map` per tile on WASM and NAPI:
  `tile.data.set`, `delete` and `clear` change the tile, `tile.data ===
  tile.data`, and iteration is in the tile's own (sorted) key order.
  Assigning `tile.data` (a `Map` or an object) still replaces it all.
  - Fixed on WASM: `tile.data` returned a fresh copy, so `tile.data.set(k, v)`
    was silently lost; only an assignment persisted.
  - **Breaking (NAPI).** `tile.data` is a `Map` (it was a `NapiTileData`
    object with `has`/`get`/`set`/`delete`/`keys`, not iterable), and
    `NapiTileData` is gone. Those methods are a `Map`'s, so most code is
    unchanged; `keys()` is now an iterator, not an array (`[...tile.data.keys()]`).
  - Native tiles gain `setDataEntry(key, value)` and `deleteDataEntry(key)`,
    which the `Map` uses.
- NAPI: a primitive argument (string, number, boolean, null) converts
  directly rather than through `JSON.stringify`, as the same value.
  `tile.data` reads and writes are about 3-4× faster on NAPI.
- **Breaking (NAPI).** Resources are `NapiStaticResource` objects held in
  Rust, as WASM's `StaticResource`, not plain objects: from
  `parseStaticResources` / `resourcesFromBusinessDataJson`,
  `staticResourceFromSummary`, `createStaticResource` and the registry's
  `getFull`, `getAllFull` and `getAllFullForGraph`. They have the same
  members as WASM's (`resourceinstance`, `tiles`, `metadata`, `__cache`,
  `__scopes`, `tilesLoaded`, `copy()`, `toJSON()`), and `mergeFromResources`
  and `loadTilesFromResource` read them without a copy through JS (both still
  take plain objects or JSON text). Parsing a business data file is about 3×
  faster (2.7× `JSON.parse`, as WASM). As on WASM, `tiles` gives copies:
  change a resource's tiles by assigning `tiles` whole. Code that spreads a
  resource (`{...resource}`) or reads `Object.keys(resource)` needs
  `resource.toJSON()` first.

### Fixed
- Integers past 2^53 (`Number.MAX_SAFE_INTEGER`) in returned data come back
  as `JSON.parse` reads them, the nearest number, on WASM and NAPI alike.
  WASM refused them (a tile holding one serialised as `null`), and most NAPI
  calls gave a `BigInt`, on which `JSON.stringify` throws. Python and core
  keep them exactly.
- WASM: `StaticResourceRegistry.mergeFromResources` no longer takes the
  resources passed to it; each was left a dead handle that threw on its next
  use. It merges copies, as NAPI's does.

## 2.0.0-alpha.156

### Added
- Node and graft identity on every binding: `addedNodeId` / `added_node_id`
  (the id `AddNode` gives an alias), `graftedId` / `grafted_id` (the id a
  graft gives a branch item; `item` is `node`, `nodegroup`, `edge`, `card`,
  `card_x_node_x_widget`, `constraint` or `connecting_edge`),
  `nodeDefinition` / `node_definition` (what a node is apart from its name,
  or null) and `nodeDefinitionFingerprint` / `node_definition_fingerprint`.
  They were core-only.
- Ontology-validated mutation and realignment on every binding: JS's
  `applyMutationsWithOntology` and `planRealignmentWithOntology`, and an
  `ontology_validator` keyword on Python's `apply_mutations_with_extensions`
  and `plan_realignment`. Core's `apply_mutations_from_json_validated` was
  core-only.
- Realignment phase 2, moving (`notes/realign-design.md`, "Moving between
  groups"; Ros Madair's realign hand-off, item 2). A `MoveNode` mutation:
  a node and its subtree under another parent, keeping its id, its link
  checked as `AddNode`'s. A value node joins its new parent's group (its
  widgets go to that group's card); a group's root takes its group. A
  `MoveNode` that changes a node's group needs a `Move { node, placement }`
  rule (`ParentTile` or `NewTile`), and the transform moves the values, or
  re-parents the group's tiles. Tiles it makes are numbered as every writer
  numbers them; a single-valued tile that moves to a new parent is
  renumbered, with the single-valued tiles under it, and the report lists
  each rename (`tiles_renamed`). `applyTileTransform` / `apply_tile_transform`
  take an optional third argument, the resource's other layers' tiles, read
  only. On WASM, NAPI and Python.
- Realignment phase 2, merging and filling. A `Merge { from, into,
  conflict }` rule on `DeleteNode` of `from` (which needs `Drop` or `Merge`):
  `from`'s values join `into`'s (one datatype), within the tile where the two
  share a group, else into `into`'s tile or, for a list, an entry of its own;
  `conflict` (`PreferInto`, `PreferFrom`, `Refuse`) where `into` already holds
  another value. A `Move` takes `fill: [{node, value}]`, fixed values for
  fields of each entry it moves (an `AddNode` then a `MoveNode` with `fill`
  turns a specific field into a general group). On WASM, NAPI and Python.
- Realignment phase 2, converting. A `Convert { node, via: {name, params},
  exceptions }` rule on `ChangeNodeType` (which now takes `Map`, `Convert` or
  `Drop`): each value goes through a named, versioned conversion from core's
  catalogue (`alizarin_core::conversion::CATALOGUE`): one ↔ a list of one
  for concepts, domain values and resource instances; localised ↔ plain text
  in a stated language; date ↔ EDTF (calendar dates); number ↔ text in a
  stated format. Every parameter is required. A value a conversion has no
  answer for is undecided unless an exception settles it. On WASM, NAPI and
  Python.
- Realignment phase 3, term lists (`notes/realign-design.md`, item 5). A
  step may be `{"Collection": {mutation, data}}`: `CreateCollection`,
  `AddConcept` (labels by language), `MoveConcept`, `RelabelConcept` (keeps
  the concept's id and each relabelled label's value id) or `DeleteConcept`.
  `planRealignment` / `plan_realignment` take an optional `collections_json`
  (an array of `{id, name, concepts}`, as an RDM collection gives them;
  `planRealignmentWithOntology` takes it last) and give the collections after
  the steps as `collections`. Deleting a concept a node may hold needs a
  `Map { to }` or `Drop {}` rule, which goes to every node drawing from the
  collection. Core's `RdmCache::apply_collection_mutation` and
  `RdmCollection::{relabel_concept, move_concept, remove_concept}` do the
  edits. On WASM, NAPI and Python.
- Realignment phase 3, extension fields. A field of an extension datatype
  drawing from a changed collection (clm's `reference`) is rewritten by its
  handler's new `rewrite_concepts` hook, given `{replace, concepts}` (each
  concept a value holds that changes, and the concepts' labels and URIs after
  the step): on a `DeleteConcept`'s `Map` or `Drop`, and on a
  `RelabelConcept`, which needs a `RefreshLabels {}` rule when such a field
  draws from the collection (a reference keeps a copy of the labels; concept
  fields hold value ids, which a relabel keeps). A datatype whose handler
  can't rewrite is refused at planning. The transform carries a
  `RewriteConcepts` rule with each field's node, datatype and config, and
  needs the handler registered where it is applied. clm implements the hook
  (`rewrite_reference_concepts`; a list keeps one reference per item). JS
  handlers take an optional `rewriteConcepts(value, config, rewrite)`. On
  WASM, NAPI and Python.
- A `Map` proposal into a term list: `proposeConceptMap(valuesJson, toJson,
  language, fromJson?)` / `propose_concept_map(values_json, to_json,
  language, from_json=None)` take values (as `undecidedValues` lists them)
  and a collection (`{id, name, concepts}`), and give `{table, unmatched,
  ambiguous}`. A term (plain or localised text, or a value id of `from` by
  its label; one of the target already maps to itself) matches the
  concepts with that label, pref or alt, case and surrounding space
  ignored; a list matches element by element. A term with no match, or
  several, is listed, never chosen. `language` is stated, never taken from
  the environment. Only a proposal: the caller decides what goes into the
  rule. On WASM, NAPI and Python.
- `orphanedTiles(resourceJson)` / `orphaned_tiles(resource_json)`: the
  tiles of a resource whose `parenttile_id` names no tile of it, which every
  read leaves out (strict tiles→tree refuses them). Reads don't warn; this is
  the check to run instead (decided 13 Dec 2026). Core's `orphaned_tiles`,
  on WASM, NAPI and Python.
- `new_tile_id` in core: the id a new tile gets (single-valued groups'
  canonical id, multi-valued ones' first free slot), shared by the ORM's
  `add_tile` and the `Move` rule.

### Changed
- One child-matching rule: the ORM's semantic and path reads
  (`matches_semantic_child`) place a child's tile as the trees do
  (`matches_tile_filter`), checking only that it holds a value. Measured
  identical on all fixture, bench and client data; it differs from before only
  for an orphan with a missing parent under the root, which the ORM now
  leaves out as every other read does. In core; every binding.
- Descriptors from a function other than Arches' primary descriptors one (a
  multicard function, with `descriptor_types` in its config) are built as
  such a function builds them: a `<placeholder>` is a node's alias, in any
  nodegroup, valued from that nodegroup's first tile by sortorder; `""` when
  it has no tile, for a blank result and for an empty template (never
  `"Undefined"`). Failing an alias, a node's name still matches, as before;
  a placeholder that is neither stays as written. They were built as the
  primary function's, by name, one nodegroup each. Checked against a real
  Arches export (92 resources, all agree). A client's own rules in such a
  function (e.g. hiding a part of a Draft resource's name) are not
  reproduced (decided 13 Dec 2026). In core; every binding.
- **Breaking (extension ABI 10; rebuild every extension).** `TypeHandlerInfo`
  gains `rewrite_concepts_fn` and `free_rewrite_concepts_fn` (value, node
  config and rewrite by pointer; the result is JSON, as a fold's). Set both
  to `None` if the datatype holds no concepts; the constructors do.
  `ExtensionTypeHandler` gains `can_rewrite_concepts` and `rewrite_concepts`,
  with defaults.
- **(output)** The realignment report's per-rule counts gain
  `values_converted`, `values_moved`, `tiles_created`, `tiles_reparented`,
  `values_filled`, `values_rewritten` and `tiles_renamed` (zero or empty
  where a rule has none);
  a transform's `MoveValues` and `Reparent` rules gain `fill`.
- **(output)** A planned realignment gains `collections` (null unless the
  request gave collections).
- A `Move` whose value is already in the tile it goes to is no longer an
  error: nothing moves, nothing is lost.

## 2.0.0-alpha.155

### Changed
- **Breaking (output).** A resource model's publication id derives from its
  content, as a branch's already did, so it changes exactly when the model
  does. It derived from the graph id alone, so a changed model kept its id and
  nothing could tell which version of a model a resource was written against
  (`graph_publication_id`), what realignment checks. Still deterministic: the
  same model gives the same id. Every built model's publication id changes
  once; snapshots that pin one (golden `csv:graph`, Rós Madair's) are re-taken.
- **Breaking (output).** A resource alizarin writes names the version of the
  model it was written against, as Arches stamps a resource on save:
  `treeToTiles` / `tree_to_tiles` (and their batch forms) and the business
  data CSV loader set `resourceinstance.graph_publication_id` to the graph's
  publication id. It was left out. Reading is unchanged: a resource keeps the
  stamp it has, null included. Arches' importer ignores the field and sets its
  own on save.

### Performance
- A validated graph build shares its ontology validator instead of copying
  it: every validated build or mutation on NAPI, WASM and Python, and core's
  `apply_mutations_from_json_validated`, deep-copied the validator first.
  With the CRM (6.2 and five extensions) that copy was ≈29 ms; a small
  validated build now takes ≈40 µs (Python, measured against the previous
  commit, validating and refusing as before). **Breaking (Rust):**
  `MutatorOptions::ontology_validator` is `Option<Arc<OntologyValidator>>`,
  and `apply_mutations_from_json_validated` takes
  `Option<Arc<OntologyValidator>>`: wrap a validator in `Arc::new` once, and
  clone the `Arc`.

### Added
- Realigning a model and its data, phase 1 (`notes/realign-design.md`; Rós
  Madair's realign hand-off): `planRealignment` / `plan_realignment` takes
  realign steps, each a graph mutation with a data rule (`Keep`, `Drop`,
  `Map`, `Collapse`), and gives the new graph and a `TileTransform` from the
  old model version to the new. A step that may leave values behind
  (`DeleteNode`, `ChangeNodeType` of a value node, `ChangeCardinality` to one)
  is refused without a rule. `undecidedValues` lists what a transform doesn't
  settle for a resource; `applyTileTransform` applies it to one resource,
  deciding nothing, and stamps the new version. It refuses a resource on
  another version, or with tiles not loaded; one naming no version, as in
  Arches' exports, is taken to be on the transform's and reported. On WASM,
  NAPI and Python.
- The graph mutator checks what a node's field points at (Rós Madair's
  realign hand-off, item 4), after any mutation that may change it
  (`AddNode`, `UpdateNode`, `ChangeNodeType`, `ConceptChangeCollection`,
  grafts and extension mutations, clm's `reference_change_collection`
  included): a link field's models (`config.graphs`) and a term field's
  collection (`config.rdmCollection`, or an extension datatype's, through
  its handler's `collection_id`, as clm's `controlledList`). Each is looked
  up where everything else is: the caller's (`MutatorOptions::target_graphs`,
  `target_concepts`), then core's graph registry or global RDM cache, or the
  graph itself. Under `strict_ontology`, one that isn't found is refused
  (lenient, it passes: a batch may add it later); with a validator, a model
  whose root class isn't the node's class or beneath it is refused. New:
  `OntologyValidator::is_class_or_beneath`, `MutationError::UnknownTarget`
  and `TargetClass`. **Breaking (Rust):** a `MutatorOptions` literal needs
  `..MutatorOptions::default()`.
- `added_node_id(graph_id, alias)`, the id `AddNode` gives a node, stated
  as a contract: **a node's alias is its identity** in its model, kept
  through a change of class, property, datatype or place. Stable, as
  `grafted_id`. And `NodeDefinition` (parent, property, sorted classes,
  datatype, nodegroup cardinality), `NodeDefinition::of(graph, node)` and
  `fingerprint()`: two parties with a field of one name compare them to tell
  whether it is the same field (Rós Madair's realign hand-off, item 6).
  Core only for now.

### Changed
- **Breaking (extension ABI 9; rebuild every extension).** Marker resolution
  passes everything by pointer: `ResolveMarkersFn` takes the value and the
  node's config as `*const serde_json::Value` and the language as its own
  argument (the host used to pass the language in the config slot), concept
  lookups lend a `Value`, and `ResolveMarkersResult` carries a
  `Box<Value>` or *unchanged*. No JSON on the per-value path: on a load,
  resolving a value with nothing to change went from ≈2.4 µs to ≈0.6 µs, one
  with five references to resolve from ≈12.9 µs to ≈11.0 µs (Python, 20,000
  values).
- **Breaking (Rust).** `ExtensionTypeHandler::resolve_markers` and
  `ExtensionTypeRegistry::resolve_markers` take the node's config and return
  `Option<Value>`, `None` when nothing changed. clm's
  `resolve_reference_markers_with_lookups` takes the node's collection and
  returns `Option<Value>`.
- `extensionResolveMarkers` / `extension_resolve_markers` take an optional
  node `config` on every binding; a JS handler's `resolveMarkers` gets it as
  a fourth argument. New in core: `GraphLookup::node_config_value`, each
  node's config as a `Value`, built once with the graph's indices.

### Fixed
- `UpdateNode` and `ChangeNodeType` re-check a node's links against the
  ontology when they change its class or property, as `AddNode` checks a new
  node's: the link from its parent with the class and property as they'll
  be, and, if the class changes, each link to its children. On whenever a
  validator is given; `strict_ontology` also refuses a blank class or
  property. Before, a graph that passed as it was built could be retyped
  into one that wouldn't (`ChangeNodeType` wasn't given the validator at
  all). Rós Madair's realign hand-off, item 3.
- A changed property is set on the node's parent edge too
  (`ontologyproperty`, what Arches reads); `UpdateNode` and
  `ChangeNodeType` set only the node's `parentproperty`, leaving the edge
  naming the old one.
- clm resolves a bare list-item id in the node's collection (from its
  config) on every binding, as its in-process handler did (G-15). The
  bindings left it unresolved: their marker step was never given the node's
  config.
- clm renders a reference id it can't resolve (a `__needs_rdm_lookup`
  marker whose concept isn't cached, or a bare list-item id) as the id, on
  every binding. WASM, NAPI and Python showed nothing; clm's in-process
  handler showed the id. Both now render through one function, the
  in-process one with its resolver (G-15).
- The business-data CSV loader resolves a `domain-value` (and
  `domain-value-list`) cell from the node's own options, as Arches keeps
  them (`config.options`): an option's id, or its text in any language,
  ignoring case. It looked labels up in the build's SKOS collections, so a
  concept label could be stored as a domain value, and passed any UUID
  through. A cell that is none of the options is a diagnostic (an error with
  `strict_concepts`). `concept` cells are unchanged. New in core:
  `NodeConfigDomain::from_config`, `value_from_label`.
- Tree → tiles keeps a `reference` value's list when clm isn't loaded. A
  leaf that holds one value (a node in another node's tile, or a
  cardinality-1 nodegroup's own) takes an array as its value; it was read
  as several values, the last kept as a bare object. Any list datatype no
  extension registers is kept the same way.
- Tree → tiles keeps a resource link's `ontologyProperty`,
  `inverseOntologyProperty` and `resourceXresourceId` (`resource-instance`
  and `resource-instance-list`); it kept only `resourceId`. Other keys are
  still dropped.
- Tree → tiles reads an outer node (a value with child nodes) written as its
  own value alone, as the tree writes one with nothing under it
  (`flatten_empty_outer_nodes`). A `reference` with an empty `*_metatype`
  child failed with "Unknown field 'labels'". For an outer node, an object
  is an entry if all its keys are `_` or children's aliases, its own value if
  none are, and, when strict, an error if it mixes them.
- Descriptors as Arches exports them: a node in a tile with no value gives
  `""` (it kept the placeholder), and a blank descriptor is `"Undefined"`.
  A nodegroup with no tile, or a semantic node, still keeps its placeholder,
  as Arches does. Not the slug, which is alizarin's own. Checked against a
  real Arches 8.2 export: every descriptor from the primary descriptors
  function agrees.

### Changed
- An attribute chain used as a string before it's awaited throws, on both
  ORMs: `${resource.group.node}` (TS `AttrPromise`'s `Symbol.toPrimitive`
  and `toString`) and `f"{resource.group.node}"` (Python `AttrPromise`'s
  `__str__`/`__format__`, `TypeError`). It gave `"[object Promise]"` or
  `<coroutine …>`, wrong whether or not the resource is lazy. Await it
  first: `${await resource.group.node}`. Python's semantic view models now
  give an `AttrPromise` for a child, as TS's do, so `await
  group.child.grandchild` chains there too (it was a bare coroutine).
- A semantic view model's `forJson` (`for_json`) gives each child's JSON
  form, nested groups included, on both ORMs. TS gave its children's view
  models, and a nested group then serialised as `{}`; Python gave view
  models.
- A semantic view model's string form is its node's alias, `[location]`,
  synchronously, on both ORMs: never its children, which may not be loaded
  yet on a lazy resource (`forJson` gives those). TS's `toString` returned a
  Promise (`String(vm)` was `"[object Promise]"`) and Python's `__str__` a
  coroutine (`str(vm)` raised).
- A semantic node in its parent's tile with nothing under it is left out of
  the tree and the ORM's toJson, as Arches' label-based graph does; it was
  `{}`. (Seen when tree → tiles writes the empty parent tile over orphans.)

## 2.0.0-alpha.154

### Added
- The RDM cache keeps hidden labels: `RdmConcept.hidden_labels`
  (`hiddenLabels` in JSON, strings by language as `altLabels`, absent when
  empty, so existing RDM JSON is unchanged), and Python's
  `RustRdmConcept.hidden_labels`. `skos_to_rdm_collection` fills it from
  SKOS XML or JSON, and `rdm_to_skos_collection` gives it back with ids as
  for alternative labels, so XML → RDM → XML keeps a hidden label. Hidden
  labels are not indexed: `find_by_label` and `search` don't match them.
- `RdmConcept` derives `Default`, so a literal can end with
  `..Default::default()` and survive the next added field.
- `strict_ontology` (`MutatorOptions`, the `strict_ontology` build option on
  WASM and NAPI, Python's `build_graph_from_csv(..., strict_ontology=True)`):
  with a validator, a link with no property, or an end with no class, is
  refused instead of skipped. Off by default.
- The ontology validator knows CIDOC CRM's six primitive value classes
  (`E59_Primitive_Value`, `E60_Number`, `E61_Time_Primitive`, `E62_String`,
  `E94_Space_Primitive`, `E95_Spacetime_Primitive`) when the CRM is loaded,
  as literal classes: valid where a property's range is `rdfs:Literal` (as
  `P3_has_note`'s), and nowhere an entity is. The published RDFS declares
  none of them, so `E62_String` under `P3_has_note`, the usual typing of a
  text field, was refused. Any class an ontology declares
  `rdfs:subClassOf rdfs:Literal` behaves the same. `class_count` grows by six
  for the CRM.
- Core's `apply_mutations_from_json_validated`, mutations from JSON checked
  against a validator.

### Changed
- **Breaking, graft identity** (Rós Madair's branch-graft hand-off, items 2,
  4-7, 9). Ids derived before this release change; stored data keyed on them
  must be rebuilt or mapped:
  - A branch made by `create_skeleton_graph` gets its graph id in its own
    namespace, `v5("branch", name)` (a model keeps `v5("skeleton", name)`),
    so a branch and a model of one name are two graphs. Every id derived from
    such a branch changes with it.
  - Grafted ids are salted by the attach node as well as `alias_suffix`:
    `grafted_id(host graph, item, branch item, attach node, suffix)`, now
    public (`grafted_id`, `GraftedItem`) and stable across releases. One
    branch grafted at two places gets two sets of ids (before: the same
    ids); a second copy at one place is refused
    (`MutationError::BranchAlreadyGrafted`) unless given a suffix (before:
    accepted, with duplicate ids).
  - A branch's publication id derives from its content, so it changes when
    the branch does, and each grafted node's `sourcebranchpublication_id`
    says which version (before: from the graph id alone, the same for every
    version). A resource model's is unchanged.
  - The graft's root nodegroup records the branch:
    `StaticNodegroup.sourcebranch_graph_id` (absent elsewhere and from older
    graphs; Arches' import ignores it).
  - The branch root's alias is prefixed and de-duplicated like the others
    (before: never, so two grafts left two nodes with one alias).
  - `UpdateSubgraph` finds the earlier graft by its root's grafted id (a
    graft made before this release: by the branch's graph-id mark, as
    before), and marks the nodes it updates with the new version.
  - `alias_suffix` is documented as what it is, an id salt.
- A nodegroup `AddNode` makes names its grouping node
  (`grouping_node_id`, the node, whose id it shares), as Arches 8.0's
  `NodeGroup.grouping_node` does and its published graphs carry. Before, only
  grafted nodegroups had it, so every built graph's nodegroups now gain it.
- Composing one resource across layers that put it under different models
  (graph ids) warns, naming them (`composeResourceLayers`' `warnings`); strict,
  it is an error. Before, it composed under the topmost's model silently.
- `MutatorOptions.alias_clash` (`AliasClash::Rename`, the default, or
  `Refuse`; the `alias_clash` build option on WASM and NAPI, Python's
  `build_graph_from_csv(..., alias_clash=)`): what a graft does with an
  alias already in the graph.
- **Breaking**: with an ontology validator, `AddSubgraph` and
  `UpdateSubgraph` check the graft (the attach node's class, the property,
  the branch root's class) and every edge inside the branch, and `AddEdge`
  checks its ends, as `AddNode` did. Before, the validator never reached
  them, so any graft was accepted.
- **Breaking**: a list view model's string is its items' strings, empty
  ones dropped, joined with `, `, on every binding (PARITY-RESEARCH G-7):
  concept, domain value and resource instance lists, and the clm and
  filelist extensions' lists. Before, JS joined with `,` (clm's with `, `)
  and Python gave the list's repr (`['a', 'b']`).
- **Breaking** (Python): `create_pseudo_list` returns a list without Rust
  backing. Lists backed by core come from core.
- Business data from CSV gives every nodegroup above one with data a tile,
  empty if it has no cells, as tree-to-tiles does (PARITY-RESEARCH B-13).
  Before, a row filling a child nodegroup but not its parent made a child
  tile with no parent tile, which the ORM couldn't reach.
- **Breaking**: a denied nodegroup or tile hides everything under it, as in
  Arches' reads (PARITY-RESEARCH B-13). Tree-to-tiles, loading and merging a
  resource's tiles, and `pruneResourceTiles` drop the tiles under a dropped
  one, and every tile of a nodegroup under a denied nodegroup. Before, a
  permitted child kept a `parenttile_id` naming a tile that was gone, and
  every read lost it silently. New: `GraphModelAccess::is_tile_permitted_under`
  and `retain_permitted_tiles` in core.
- **Breaking**: a group with no tiles is absent from a tree (`toJson`,
  cascaded `forJson`, `asTree`, tiles-to-tree), as in Arches' own; before,
  it was a blank `{}` (cardinality 1) or `[{}]` (cardinality n). The ORM
  still reads it as `None` or `[]` (PARITY-RESEARCH B-13).
- A tile whose nodegroup's parent has no tile (`parenttile_id` null, as some
  Arches exports have) is read on the ORM too: the parent group reads as a
  value with no tile, and the tile under it, where the tree already showed
  it. Before, the group read as `None` or `[]`.
- A tile whose `parenttile_id` names a tile the resource doesn't have fails
  strict tiles-to-trees, naming both; lenient, it is left out, as every read
  already did. New in core: `orphaned_tiles`.

### Removed
- **Breaking** (Python): `RustPseudoList(alias, is_single)`,
  `RustPseudoList.add_value`, `RustPseudoValue.set_inner` and the
  `PseudoValue.inner` setter. Nothing called them; Python's ORM reads
  core's lists and inners, as TS's does.
- **Breaking**: `getChildren` / `get_children` and `getLength` /
  `get_length` on pseudo values (TS `PseudoValue`, `PseudoUnavailable`;
  Python `PseudoValue`). Both could only return `[]` and 0: the `direct`
  flag was ignored and nothing filled the list (PARITY-RESEARCH A-4).
- **Breaking**: the instance wrapper's `addPseudo` (TS, and on
  `IInstanceWrapper`) and `add_pseudo` (Python). Nothing called them, and
  TS's nested a collector's list inside the cached one. Use the binding's
  `makePseudoValue` / `make_pseudo_value` and wrap the result.

## 2.0.0-alpha.153

### Added
- EDTF bounds: core's `quantize::quantize_edtf(s) -> Option<DateBounds>`
  (`{lower, upper, approximate, uncertain}`, days since 1970-01-01, `upper`
  INCLUSIVE, `None` for an open `..` or unknown empty end, or `None` overall
  if the value can't be read), and `quantizeEdtf` / `quantize_edtf` on every
  binding. It reads dates, `?` `~` `%` qualifiers, seasons 21-24, `X` digits
  and intervals.
  - Seasons are the northern hemisphere's meteorological quarters; winter
    (`-24`) runs to the end of the next February.
  - Qualifiers leave the bounds as written. One on either end of an
    interval flags the whole value.
  - Not read: sets, seasons 25-41, `Y` years, exponents, significant
    digits, and qualifiers inside a date (`2004?-06-11`).
  - Golden route `edtf:bounds`.
- SKOS concepts carry their `skos:altLabel`s, `skos:hiddenLabel`s and
  `skos:scopeNote`s: `SkosConcept.alt_labels`, `hidden_labels`,
  `scope_notes` (`altLabels`, `hiddenLabels`, `scopeNotes`, by language, in
  document order), and on TS's and Python's `StaticConcept`.
  - Each value's id is derived as a prefLabel's (concept, language, text).
  - `collection_to_skos_xml` writes them back out, so a round trip keeps
    them.
  - Absent when empty, so a collection without them serialises exactly as
    before.
  - The RDM cache's concept takes the alternative labels and the first
    scope note per language from SKOS, and gives them back on export. It
    has no hidden labels.
  - `skos:definition` isn't read.
- Python renderers (`alizarin.renderers`): `MarkdownRenderer`,
  `FlatMarkdownRenderer`, `Renderer`, `Cleanable`, as TS's, with snake_case
  callbacks that may be sync or async. Both ORMs take each value's markup
  from core (`render_markdown_fragment` on every binding), so they give the
  same text. Shared expectations in `tests/data/view-models/rendered.json`
  and a golden route `markdown:fragments`.
- Card traversal on both ORMs: `traversalMode = 'card'` (Python
  `traversal_mode = "card"`) makes the root view model a `RootCardViewModel`.
  A resource is then read by its cards, by slug, then by widget node alias.
  A widget's value is the node view model on its card instance's tile, and
  assigning one records the same edit as by node.
  - Card slugs are core's (`card_slug`), now in every card serialisation
    (`slug`).
  - A card's own details are `$card` (Python `_card`).
  - New scenario steps (`card_read`, `card_count`, `card_pending`,
    `card_assign`) play it on both ORMs.
  - **Breaking** (Python): the card mode was a JSON snapshot (raw tile data,
    read-only). Its classes now give view models, `CardInstanceViewModel` is
    gone, and a card's details move to `_card`.
- NAPI's graph has WASM's fields: `color`, `deploymentdate`,
  `deploymentfile`, `jsonldcontext`, `is_editable`, `ontology_id`,
  `relatable_resource_model_ids` and `resource_2_resource_constraints`. It
  also has `getNodeById`, `getNodeByAlias` (the node, or null) and
  `getSchema`. WASM's graph has NAPI's `graphId` and `register()`.
- `isModelRegistered` and `getModelByGraphId` on NAPI's and Python's model
  wrappers, over core's model registry, as on WASM.
- `matchingEntries` on WASM's and NAPI's pseudo lists: core's, as Python's
  `matching_entries`.
- Python's `PseudoNode` has the node's other fields, as JS's does:
  `description`, `graph_id`, `ontologyclass`, `fieldname`,
  `parentproperty`, `sourcebranchpublication_id`, `exportable`,
  `hascustomalias`, `isrequired`, `issearchable`, `istopnode`, `sortorder`
  and `config`.
- Python's populate result has `all_values_map`, as JS's `allValuesMap`.
- JS's domain values serialise through core (`toJSON`), as Python's
  `to_dict`.
- `OntologyValidator` on WASM and NAPI, core's, as Python's: built from
  RDFS/XML texts (Python's takes file paths), with `isValidClass`,
  `validateEdge` and `classCount`. `buildGraphFromCsvWithOntology(csv,
  options, validator)` builds a graph validated against it, as Python's
  `build_graph_from_csv(..., ontology_validator=...)`. It's a separate
  function because wasm-bindgen can't take an optional object.
- Python's ORM has TypeScript's reads and loaders, each over core:
  - On the instance wrapper: `get_descriptors`, `get_name`,
    `get_values_at_path`, `get_view_models_at_path`, `ensure_tiles_loaded`,
    `prune_resource_tiles` and `release`.
  - On the resource view model: `get_descriptors`, `get_name`, `get_slug`,
    `get_description`, `get_map_popup` and `for_display_json`.
  - On the model wrapper: `make_instance`, `from_static_resource`, `find`,
    `find_static`, `load_full_resource`, `all_summaries`,
    `get_node_id_from_alias`, `get_node_object_from_id`, `get_edge_objects`
    and `as_tree`.
  - On a pseudo value: `get_parent_tile_id`.
- The two ORMs' kept members are now on both:
  - Python's GraphManager has `get` (a model by class name or graph id, as
    TS's) and `wkrms`.
  - Python's instance wrapper has `scopes`.
  - Python's `PseudoList` has `flattened()`.
  - Python's `StaticCollection` has `get_parent_id`, and core's SKOS fields
    (`uri`, `altLabels`, `scopeNotes`, `nodeType`), as TS's.
  - TS's semantic and resource view models have `describeField` and
    `describeFieldGroup`, and the semantic one has `forJson` (its children,
    as `toObject`), as Python's and every other view model do.
- `asTree` is core's (`GraphModelAccess::alias_tree`), on every binding's
  model wrapper; the TS ORM's `asTree` calls it, with unchanged output.

### Removed
ORM members that nothing used: no consumer we know of, nothing in alizarin
but their own tests. Each can come back, on both ORMs, if anyone needs it.
- **Breaking** (TS): `CollectionMutator`. Collections are edited through
  core's RDM editing on every binding.
- **Breaking** (TS):
  - `PseudoValue.accessed`, `valueLoaded`, `originalTile` and `nodeid`
    (`node.nodeid` remains).
  - `GraphManager.getGraph`, `ReferenceDataManager.clearCollection`, and
    `ResourceModelWrapper.getGraphId` (`wkrm.graphId` remains).
  - The instance wrapper's `metadata`, `keys`, `values` and `entries`. The
    last three couldn't work.
  - `PseudoList.ghostChildren`, `StaticNodeConfigBoolean.getLabel`, and
    `StaticCollection.getParent`, `getAncestors` and `ensureInCache`.
- **Breaking** (Python):
  - `ResourceModelWrapper.create_pseudo_value` and `export_graph`.
  - `PseudoValue.is_collector` (`node.is_collector` remains).
  - The ORM list's `matching_entries`: the native list's remains.
  - The `ResourceInstanceWrapperCore` class (`matches_semantic_child`).
- **Breaking** (native; no caller found): NAPI's `NapiPrebuildExporter`
  (use the free `exportGraphsToDir`, `exportAllGraphsToDir` and
  `buildPrebuildExport`), `mergeFromBusinessDataJson` (use
  `loadFromBusinessDataBytes`), and the old names `buildGraphFromCsvs` and
  `buildBusinessDataFromCsv` (use `buildGraphFromModelCsvs` and
  `buildResourcesFromBusinessCsv`). Python's `matches_semantic_child`.
  WASM's graph builders `pushNode`, `pushEdge`, `pushNodegroup`, `pushCard`
  and `pushCardXNodeXWidget` (use the graph mutations). Rust's
  `ComputeTilesConfig` and `compute_tiles_functions` (use `DeriveConfig` and
  `derive_functions`).
- Internal, not API: TS `PseudoValue.parent`, the PseudoList's node, parent
  and tile fields, `GraphManager.graphs` and `ReferenceDataManager.collections`
  are marked `@internal`. They remain, for the ORM's own classes.

### Fixed
- `quantize_date` and `quantize_date_upper` read a value whose year parsed
  but whose rest didn't as the bare year: `1850-01/1860` as 1850, `2004-06~`
  as the whole of 2004. They now give `None` unless the whole date is
  `YYYY[-MM[-DD]]` with a real month and day (`2021-02-29` is `None` too,
  where it was 1 March).
- The `edtf` fold takes its bounds from `quantize_edtf`. Intervals,
  qualified dates, seasons and `X` digits are folded rather than skipped.
  An open end makes that summary bound open: its `min_day` / `max_day` is
  `null`, and `fold_may_match` treats it as unbounded.
- `SemanticViewModel.toObject()` threw on NAPI (`childValuesMap.entries is
  not a function`): NAPI's `getAllSemanticChildValues` gives JSON, not a
  `Map` of live values. It fetches each child live, as a single child is.
  `render()` on a renderer, which goes through it, failed on NAPI too.
- Markdown renderers:
  - A URL linked to its own label (`[Example](Example)`); it links to its
    address now.
  - A concept's `data-concept-ref` had a stray `$` (`'$null'`, or `'$<source>'`);
    it is the source, or empty.
  - A block's keys followed the order their values finished rendering in;
    they keep the block's order.
  - In `FlatMarkdownRenderer`, a value that isn't text (a GeoJSON without
    a URL) printed as `[object Object]`; it prints as JSON.
  - A resource reference's `staticStore` metadata lookup, which never
    affected the output (it came after the text), is gone.
- `serializeRootCards` and `serializeCard`, on every binding, lost the tiles
  of any nodegroup an edit had changed: they read core's pseudo cache, which
  an edit trims. They rebuild those entries from the tiles first
  (`recache_nodegroups`).
- Python: `str(resource)` and `for_json()` on a retrieved resource raised,
  reading the model's class name and graph id with TypeScript's spelling.
- Python: a cascaded `for_json()` gives core's tree as its root (the
  instance wrapper's `to_json`), as TypeScript's does. It gave the tree its
  own view models built, which could differ. It also gives the cache entry's
  `descriptors`, as TypeScript's does. A golden route, `instance:toJson`,
  holds every binding's `toJson` to core's.
- **Breaking** (Python): view models name their field `describe_field()` and
  `describe_field_group()`, as Python's pseudos and semantic view model do.
  The value view models and the resource view model were camelCase
  (`describeField`).

### Deprecated
- WASM's graph builders `pushNode`, `pushEdge`, `pushNodegroup`, `pushCard`
  and `pushCardXNodeXWidget`: use the graph mutations. They bypass them, and
  only `pushNode` rebuilt the graph's indices.

### Changed
- An ORM parity guard: `tests/orm-parity.json` lists every class and public
  member of the TypeScript and Python ORMs, paired, with a reason for each
  one-sided one. Its tests fail on anything added to one side only, until
  it is paired or given a reason (`scripts/guards/orm_manifest.py`).
- The binding parity guard checks every class method's parameters, as it
  does free functions': `params` in `tests/binding-parity.json`, or a
  `params_why` saying why a method's differ by binding.
- **Breaking** (JS): ids are required on every binding. WASM took null for
  these and returned null, false or an empty array. NAPI and Python required
  them, except NAPI's nodeConfigManager readers, which took null as WASM's
  do. The affected methods:
  - rdmCache: `hasCollection`, `lookupLabel`, `lookupConcept`, `lookupValue`,
    `getParentId`, `getConceptIdForValue` and `validateValue`.
  - nodeConfigManager (WASM and NAPI): `getBoolean`, `getConcept`,
    `getDomain`, `getExtensionConfig`, `lookupDomainValue`, `hasConfig` and
    `getConfigType`.
  - The model wrapper: `getNodeObjectFromAlias`, `getNodeObjectFromId`,
    `getNodeIdFromAlias`, `getChildNodes`, `getChildNodeAliases` and
    `getNodegroupName`. WASM threw on null for these already.
  - The instance wrapper: `getTile`, `getCachedPseudo` and
    `isNodegroupLoaded`, and `getValue` on populate results.
  - The resource registry: `contains`, `getFull`, `hasFull`, `getSummary`,
    `getGraphId`, `getAllFullForGraph` and `getFullIdsForGraph`.
  - WASM's graph `getNodeById` and `getNodeByAlias`, and the model wrapper's
    `isModelRegistered` and `getModelByGraphId`.
- **Breaking** (JS): the resource registry's `getNodeValuesIndex`,
  `getValueToResourcesIndex`, `getFilteredTileValues` and
  `populateCachesFromJson` take a registered graph's id, as Python's do and
  as tree↔tiles does, not a graph object. Pass `graph.graphid`. A graph that
  isn't registered is an error.
- **Breaking** (NAPI): `mergeFromResourcesJson` stores summaries unless
  `storeFull`, as WASM's and Python's do. It stored full resources by
  default. It also takes `includeCaches`, defaulting to true.
- **Breaking** (WASM): `isNodegroupPermitted` drops its unused tile argument.
- **Breaking** (Python): `get_semantic_child_value`,
  `get_all_semantic_child_values` and `make_pseudo_value` return the child
  itself, as WASM and NAPI do: a `RustPseudoList`, a `RustPseudoValue`, or
  `None`. `RustSemanticChildResult` is gone. Instead of `result.is_empty`,
  test `result is None`; instead of `as_list()`/`as_single()`, use the result.
- WASM's `loadTiles` and `appendTiles` take
  `assumeTilesComprehensiveForNodegroup`, as NAPI's and Python's do. It
  defaults to true. `getDescriptors`' `recompute` is optional on JS, as on
  Python, defaulting to false.
- Python's `get_all_semantic_child_values` takes `parent_nodegroup_id`
  optionally, as JS does.
- **Breaking** (Python keyword callers): one parameter name per argument.
  Python takes JS's names:
  - instance wrapper: `tiles` (was `tiles_json`) for `load_tiles`,
    `append_tiles` and `append_fetched_tiles`; `resource` (was
    `resource_json`) for `load_tiles_from_resource`; `ops` (was `ops_json`)
    for `apply_edits`; `root_node_alias` (was `root_alias`) for `populate`.
  - resource registry: `summary` (was `summary_json`) for `insert`; `bytes`
    (was `data`) for `load_from_business_data_bytes`.

  The JS declarations' names change too, which only affects the TS types:
  `tiles` (was `tiles_js`/`tiles_json`) and `resource`; WASM's
  `createPseudoNode(alias)` and `createPseudoNodeChild(child, parent)`; NAPI's
  `addCollectionFromJson(collectionId, conceptsJson)`.

## 2.0.0-alpha.152

### Changed
- Tiles to tree is ~45% faster (Heritage Item, 210 to 3,060 tiles: 24–33 µs
  a tile → 14–18): each child of a semantic value was found by scanning every
  node of the model, and is now looked up by id. Tree to tiles had the same
  scan, and the same fix. Rust only: `VisitorContext` and
  `TileBuilderContext` gain a `nodes_by_id` field (`Default::default()`
  where you build one as a struct).
- `resource_tiles_to_tree` and `resource_tiles_to_tree_with_context` take
  the tiles by value too (any `IntoSharedTile`: `StaticTile` moved,
  `Arc<StaticTile>` shared, or `&StaticTile` copied as before, so existing
  calls are unchanged). Handing over owned tiles spares copying each one:
  a further ~8–12%.
- **Breaking** (Rust only): `PseudoValueCore::child_node_ids` is an
  `Arc<[String]>`, one list shared by every value of a node rather than a
  copy per value. `from_node_and_tile` takes anything `Into<Arc<[String]>>`,
  so a `Vec<String>` still works.

## 2.0.0-alpha.151

alpha.150's crates never reached crates.io (its token had expired); this is
the first alpha.150-or-later release there. Crates now publish through
crates.io Trusted Publishing.

### Changed
- **Breaking** (Rust only; no binding changes): `ResourceInstanceWrapperCore`'s
  `tiles` and `nodegroup_index` are private, so the child tile index can't go
  stale: read them with `tiles()` and `nodegroup_index()`, and remove tiles
  with `remove_tiles(ids)`.
- **Breaking** (Rust only): `PseudoListLike::matching_entries` takes the
  candidate positions (`None`: all) and borrowed ids, and is the one method
  for every list type; `matching_entries_at` and `PseudoListCore`'s own
  `matching_entries` are gone (import the trait). WASM's lists no longer
  re-sort their matches, which come in list (tile sortorder) order as core's.
- Both child reads, a wrapper's and tree conversion's, narrow candidates with
  one index (`tile_positions::TilePositions`); the debug-build cross-checks
  against a full scan are replaced by tests.

## 2.0.0-alpha.150

### Fixed
- **Breaking**: concept values resolve as Arches' `transform_value_for_tile`
  does, each datatype its own, the same way for a CSV build, a tree's
  conversion and a JSON load's validation (core's `label_resolution`):
  - A `concept`/`concept-list` value (label, value id or concept id) is
    looked up in its node's `rdmCollection` only. A CSV build fell through to
    any other collection holding the label, silently taking its concept.
  - A tree's labels become **value ids**, as Arches and the CSV build store
    them; tree-to-tiles stored concept ids, which the read side doesn't
    resolve. A concept id given becomes its value id.
  - A UUID not of the node's collection is refused (a CSV diagnostic, an
    error in strict conversion): Arches checks only that the value exists
    somewhere. One whose collection no cache holds passes unchecked, as
    Arches takes it.
  - Sources, per collection: a cache the caller supplies, then a CSV build's
    collections, then the global RDM cache (which the CSV build ignored).
  - A CSV build's `reference` cells go through clm's `resolve_markers`, as a
    tree's conversion does, so the tile holds Arches' references
    (`{uri, labels, list_id}`), not a bare id; the markers resolve against the
    same sources. Every binding: on WASM, a JS handler's `resolveMarkers`
    gets `lookups.byId`/`byLabel` over them (the C ABI's RDM callbacks take
    them too), and `@alizarin/clm`'s WASM build resolves through them
    (`resolveReferenceMarkers`), so a tree's references resolve on WASM too,
    where they stayed markers.
- clm's `coerce` takes an object with a `list_item_id` as that list item (as
  arches-controlled-lists' `transform_value_for_tile` takes `to_json`'s
  output), still refusing a tile-shaped one without it.
- `@alizarin/clm`'s WASM handler coerces, through `alizarin_clm_core` as the
  native handlers do (`coerceReference`): before, WASM took a pre-formed
  reference object as tree input unchecked, where NAPI and Python refuse it.
- An `Error` thrown by a JS extension callback (coerce, renderDisplay,
  resolveMarkers, validate) keeps its message on WASM, rather than becoming
  `JS <callback> callback failed`.
- A `reference` (clm) or `file-list` (filelist) value of several items
  converted from a tree to tiles as one value holding them all, as
  arches-controlled-lists and Arches store it, only on Python: WASM and NAPI
  split it into a value per item (file-list on every binding, giving two tiles
  the same id). Core's tree-to-tiles keeps an array whole only for list
  datatypes, and only clm's Python package registered `reference` as one; no
  extension registered `file-list`. Each extension's handler now declares
  this itself (below), so every binding has it. A regression test round-trips
  both through tiles-to-tree and back on all three.

### Added
- `validate_concept_values(resourcesJson, graphId)` on every binding (and a
  cache's own, using it first): loaded business data's `concept`/
  `concept-list` values checked as a CSV build checks them, `{diagnostics:
  [{resourceinstanceid, tileid, node, value, message}],
  unchecked_collections}`, for a load (e.g. starches-builder's) to report a
  value not of its collection.
- Extension handlers declare what their datatype brings with it, which core
  applies to its registries as it registers the handler, on every binding:
  whether its value is a list, its widgets, and datatype → widget mappings
  (`TypeHandlerInfo::declarations`, static JSON, and
  `TypeHandlerInfo::with_declarations`; a WASM handler's `declarations`
  option, the same JSON). **Extension ABI 8**: extensions must be rebuilt.
  clm declares `reference` a list with its select widget (also for
  `reference-list`); filelist declares `file-list` a list. clm's Python
  package no longer registers them itself.
- Core's datatype and widget registries on WASM and NAPI, as Python had them:
  `registerListDatatype`, `isListDatatype`, `listDatatypes`, `registerWidget`,
  `registeredWidgets`, `registerWidgetForDatatype`, `getWidgetForDatatype`,
  `widgetMappings`. Core's listings are now sorted on every binding.
- `streamedMergeFromFiles(filePaths, chunkSize, recomputeDescriptors, strict,
  outputPath)` on NAPI, as Python's (same defaults), over core's new
  `streamed_merge_from_files`: the file loop and the direct-to-file writing
  moved there from the Python binding. Golden-tested for the first time on any
  binding (it gives what `batchMergeResources` does for the same inputs).
- The extension functions on every binding, over core's extension registry:
  `extensionCoerce`, `extensionRenderDisplay`, `extensionResolveMarkers` and
  `hasDisplayRenderer` on WASM; `hasDisplayRenderer` and
  `unregisterExtensionHandler` on NAPI; `extension_resolve_markers` and
  `unregister_extension_handler` on Python. Core has `unregister_handler` for
  a C-ABI handler, as WASM had for its JS ones, and
  `ExtensionTypeRegistry::has_display_renderer`. Unregistering says whether
  there was a handler to remove (WASM's returned nothing); what the handler's
  declarations registered stays.
- `buildTreeFromTiles(tilesJson, resourceId, graphId)` and
  `resolveLabelsInTree(treeJson, graphId, strict)` on WASM and NAPI, as
  Python's, over core (`resolve_labels_in_tree`, now core's, the binding's
  logic moved there). Each binding's RDM cache has `resolve_labels_in_tree`
  too, resolving against that cache rather than the global one (WASM can't
  take an optional cache argument); Python's free function keeps its optional
  `rdm_cache`.
- Python's `PyResourceModelWrapper` has the model lookups WASM's and NAPI's
  model wrappers have: `get_child_node_aliases`, `get_node_id_from_alias`,
  `get_node_object_from_alias`, `get_node_object_from_id`, `get_nodegroup_ids`,
  `get_nodegroup_name`, `get_nodegroup_objects`, `get_root_node`, and the
  `nodes`, `nodes_by_alias`, `nodegroups` and `edges` getters, each core's.
- The prebuild exports are one set of free functions over core: NAPI gains
  `buildPrebuildExport(baseUri, graphIds)` (as WASM's), `exportGraphsToDir`,
  `exportAllGraphsToDir`, `exportCollectionsToDir` and `exportPrebuild` (as
  Python's, the collections one over core's new
  `export_collections_to_directory`); Python gains
  `build_prebuild_export(base_uri, graph_ids=None)`. NAPI's
  `NapiPrebuildExporter` stays, for its callers; `js/backend.ts`'s
  `buildPrebuildExport` now calls the same function on both backends.
- Python's `RustResourceInstanceWrapperCore.load_from_registry(resource_id,
  registry)`, as NAPI's `loadFromRegistry`: loads a resource straight from
  core's registry. `GraphManager.getResource` uses it, instead of copying the
  resource out to a Python dataclass and its tiles back into core as JSON:
  for one resource of 6,000 tiles, 51 ms to 6 ms lazily, 63 ms to 17 ms
  eagerly. The wrapper's `resource` is copied out only when read.
- Every binding's resource registry has `get_full_ids_for_graph(graph_id)`
  (`getFullIdsForGraph`): the ids of a graph's full resources, in registration
  order, over core's new `iter_full_for_graph`, which each binding's
  `get_all_full_for_graph` now reads too. Python's `ResourceModelWrapper.all()`
  (`GraphManager.all_for_model`) uses it, loading each resource from the
  registry as `getResource` does rather than copying them all out first.
- RDM collection editing and label search on WASM and NAPI, as Python had
  them, all over core's new `rdm_editing` module (Python's binding now calls
  it too): on `WasmRdmCache`/`NapiRdmCache`, `addCollection`, `getCollection`,
  `clearCollection`, `updateCollection(collectionId, labels)`,
  `updateCollectionNested(collectionId, structure)`, `lookupByLabel`,
  `lookupAllByLabel`, `searchAll` and `validateConcept`; free functions
  `getGlobalRdmCache`, `globalRdmLookupValue`, `globalRdmConceptPrefLabel`,
  `addToGlobalRdmCacheFromSkosJson`, `composeCollectionsInGlobalRdmCache`,
  `composeCollectionsFromCsvInGlobalRdmCache`, `updateCollectionInGlobalRdmCache`
  and `updateCollectionNestedInGlobalRdmCache`. A collection is core's
  `{id, name, concepts}` JSON; labels are strings or `{language: label}`
  objects; a nested structure's children keep their key order. WASM and
  Python gain NAPI's `loadCollectionJson`/`loadFromSkosJson`; Python's
  `add_collection` also takes the `{id, name, concepts}` dict, and
  `RustRdmCollection.to_dict()` gives it.
- The graph registry and builders on every binding, each over core:
  `registerGraph(graphJson)`, `getGraphJson(graphId)`, `getGraphSchema(graphId)`,
  `setDescriptorTemplate(graphId, type, template)`,
  `buildGraphFromCsv(csvText, options)` and
  `buildGraphFromInstructions(instructionsJson)` on WASM and NAPI (as
  Python's; JS's CSV build takes `{autocreate_card, autocreate_widget,
  skip_publication, published_time}` and no ontology validator), and
  `getRegisteredGraphIds`, `exportGraphs`, `exportAllGraphs` and
  `validateModelCsvs` on NAPI, Python gaining `export_graphs` and
  `export_all_graphs`. `js/csvModelLoader.ts`'s `validateModelCsvs` uses NAPI
  under the NAPI backend. A JSON instructions request's `options` may give
  `skip_publication` and `published_time`.
- Python re-exports `export_graphs_to_dir`, `export_all_graphs_to_dir` and
  `export_collections_to_dir` from the `alizarin` package, beside
  `export_prebuild`.

### Deprecated
- Each function now has one name on every binding. The old names work for
  one release, then go:
  - Python (each warns with a `DeprecationWarning`): `tiles_to_json_tree`,
    `json_tree_to_tiles`, `cards_to_json_tree` → `tiles_to_tree`,
    `tree_to_tiles`, `cards_to_tree`; `skos_collection(s)_to_xml` →
    `collection(s)_to_skos_xml`; `register_type_handler`, `has_type_handler` →
    `register_extension_handler`, `has_extension_handler`;
    `list_extension_mutations` → `get_registered_extension_mutations`;
    `coerce_with_extension`, `render_display_with_extension` →
    `extension_coerce`, `extension_render_display`;
    `add_collection_to_global_cache` → `add_collection_to_global_rdm_cache`;
    `add_from_skos_xml_to_global_cache`, `add_from_skos_json_to_global_cache` →
    `add_to_global_rdm_cache_from_skos_xml`/`_json`;
    `update_collection(_nested)_in_global_cache`,
    `compose_collections(_from_csv)_in_global_cache` → `…_in_global_rdm_cache`.
    The native module (`alizarin.alizarin`) has only the new names.
  - NAPI: `buildGraphFromCsvs`, `buildBusinessDataFromCsv` →
    `buildGraphFromModelCsvs`, `buildResourcesFromBusinessCsv` (as WASM's).
  - The JS global-cache editors added in this release take the same form:
    `addToGlobalRdmCacheFromSkosJson`, `updateCollection(Nested)InGlobalRdmCache`,
    `composeCollections(FromCsv)InGlobalRdmCache`.
  - The extension packages (clm, filelist, geo) register through
    `register_extension_handler`.
- Python's `matches_semantic_child` (and `ResourceInstanceWrapperCore`'s), with
  a `DeprecationWarning`, going next release: no binding's ORM calls it, and
  WASM and NAPI never had it. Core's `matches_semantic_child` stays, with its
  tests (`semantic_children_test.rs`), which covered every case Python's did.

### Removed
- **Breaking**: the tree pre-pass resolving labels, now each datatype's own
  coercion's: `resolve_labels_in_tree` (and an RDM cache's) and an RDM
  cache's `resolve_labels(tree, aliasMap, strict)` on every binding; JS's
  `RDM.resolveLabels`, `registerResolvableDatatype`,
  `unregisterResolvableDatatype` and `ResolveLabelsOptions`; core's
  `resolve_labels`, `resolve_labels_in_tree` and `LabelResolutionError`. Pass
  labels to tree-to-tiles; `build_alias_to_collection_map` and
  `find_needed_collections` stay, to load the collections a tree needs.
- **Breaking** (NAPI): `buildResourcesFromBusinessCsv`'s `rdmCache` argument,
  bound only there and passed by nothing (the TS wrapper dropped it): the
  collections passed resolve the values; core's `business_data_from_csv_json`
  loses its cache argument too.
- Core's `SkosLabel`, unused, an arches-controlled-lists label's shape.
- **Breaking** (Python): the free `resolve_labels(tree_json, graph_json, cache,
  …)` and its `(resolved_json, needed_collection_ids)` tuple, bound nowhere
  else and called by nothing. Use `resolve_labels_in_tree`, or
  `build_alias_to_collection_map` (now bound in Python, with
  `get_default_resolvable_datatypes` and `get_default_config_keys`) with
  `RustRdmCache.resolve_labels`, as on WASM and NAPI.
- **Breaking** (WASM): `resolveLabelsWithLookup`, resolving against a
  hand-built label table, bound nowhere else and called by nothing. An
  `RdmCache`'s `resolveLabels` does the same on every binding.
- **Breaking** (WASM, Python): the standalone coercion functions
  (`coerceValue`, `coerceString`, `coerceNumber`, `coerceDate`, `coerceEdtf`,
  `coerceBoolean`, `coerceUrl`, `coerceGeoJson`, `coerceNonLocalizedString`,
  `coerceDomainValue(List)`, `coerceConceptValue`, `coerceConceptList`,
  `coerceResourceInstance(List)`; Python's `coerce_*`) and their result class
  (`WasmCoercionResult`, Python's `CoercionResult`). NAPI never had them; every
  binding coerces through core as values are assigned and edits committed, and
  as the CSV loaders read. Core's `type_coercion` keeps the functions;
  `getCurrentLanguage`/`setCurrentLanguage` stay on every binding.
- **Breaking** (Python): the free function `nodegroup_name(graph_id,
  nodegroup_id)`. Use the model wrapper's `get_nodegroup_name(nodegroup_id)`,
  as on WASM and NAPI.

### Changed
- **Breaking** (Rust): `ExtensionTypeHandler::resolve_markers` (and the
  registry's) takes the call's `&ConceptSources`, whose `cache_for(collection)`
  gives the cache to look a concept up in; clm's in-process
  `resolve_reference_markers` takes them too. `coerce_value_with_concepts`
  is `coerce_value_with_registry` with them (`coerce_concept_value`/`_list`
  take an `Option<&ConceptSources>`); `convert_single_tree`,
  `batch_convert_trees` and `tree_to_tiles_with_namespace` take them in place
  of a label lookup; `build_resources_from_business_csv_with_context` takes a
  supplied cache in place of a serialisation context. A handler implemented
  outside this repository (e.g. Rós Madair's) needs the new parameter.
- `build_alias_to_collection_map` is core's `alias_to_collection_map_from_json`
  on every binding, its result sorted by alias (it was a hash map's order,
  differing by binding and by run). `find_needed_collections` is sorted too
  (core returns a `BTreeSet`).
- The binding parity guard checks parameters, not only names: every free
  function's `[name, optional]` pairs are in `tests/binding-parity.json`
  (`params`), from each binding's TS declarations and Python's
  `inspect.signature`, and the parity tests check them on all three. The
  generator fails on a difference unless `SIGNATURE_REASONS` gives one
  (`params_why`: the `register_*` forms, and Python's keyword arguments where
  JS takes an options object). `describeField(Group)`'s `list` (and
  `nodegroupName`) are optional on JS, as on Python.
- **Breaking** (keyword callers): one parameter name per argument on every
  binding. Python takes JS's: `datatype` (was `type_name`) for the extension
  functions, `value`/`config` (were `value_json`/`config_json`) for
  `extension_coerce`, `tile_data`/`language` (were `resolved_json` or
  `tile_data_json`, and `lang`) for `extension_render_display` and
  `extension_resolve_markers`, `summary`/`predicate`/`config` (were
  `*_json`) for `fold_may_match`, and `graph` (was `graph_json`) for the
  `apply_mutations*` functions; WASM's `collection(s)ToSkosXml` takes
  `collection(s)_json`, as NAPI's and Python's.
- **Breaking**: tree ↔ tiles conversion takes one set of arguments, in one
  order, with one set of defaults (core's `conversion_defaults`), on every
  binding and in the TS wrappers (`js/backend.ts`), against registered graphs:
  - `treeToTiles(treeJson, graphId, resourceId?, idKey?, fromCamel?, strict?,
    randomIds?, scopes?, tileNamespace?)`: WASM and NAPI took a graph object
    and no resource id or scopes; Python took `(tree, resource_id, graph_id,
    …, rdm_cache, …)` and no `random_ids`.
  - `batchTreesToTiles(treesJson, graphId, idKeys?, fromCamel?, strict?,
    randomIds?, resolveMarkers?, scopes?, skipExtensions?, tileNamespace?)`:
    JS took a graph object, `idKeysJson` and `scopesJson`, and no
    `skipExtensions`; Python had another order.
  - `tilesToTree(resourceJson)`, `cardsToTree(resourceJson)`,
    `batchTilesToTrees(resourcesJson, strict?)`: WASM took a graph object too;
    every binding now reads the graph the resource names from the registry.
  - Defaults: `strict` true (JS required it), `randomIds` false (JS's single
    tree defaulted to random ids), `resolveMarkers` true (JS defaulted to
    false, leaving markers).
  - The cache: an RDM cache's own `treeToTiles` / `batchTreesToTiles` (same
    arguments) resolves concept values against it first, on every binding;
    the free functions use the global cache. Python's `rdm_cache` argument
    goes (WASM can't borrow an optional cache argument).
  - Core: `tree_to_tiles_registered`, `batch_trees_to_tiles_registered`;
    `tree_to_tiles_from_json` and `batch_trees_to_tiles_from_json` borrow the
    cache (`Option<&RdmCache>`) rather than taking an `Arc` of a copy.
- **Breaking**: one argument order per function on every binding.
  - Python's `generate_uuid_v5(group_type, group_id, key)` (was `group_type,
    key, group_id=None`): a positional call gave a different id.
  - `build_graph_from_model_csvs(graph_csv, nodes_csv, collections_csv,
    rdm_namespace, autocreate_card=True, autocreate_widget=True)`: Python's
    took `rdm_namespace` before `collections_csv`, as did the public TS
    wrapper (`js/csvModelLoader.ts`); WASM and NAPI gain the two
    `autocreate_*` options.
  - `add_collection_to_global_rdm_cache(collection)` on WASM and NAPI takes
    the collection as a cache's `addCollection` does (`{id, name, concepts}`),
    not `(collectionId, conceptsJson)`; Python's also takes that dict, as its
    cache's `add_collection` does. Core's takes an `RdmCollection`.
  - NAPI's `importPrebuild` `baseUri` is optional, with Python's default
    (core's `DEFAULT_PREBUILD_BASE_URI`); WASM's `extensionCoerce` and
    `foldMayMatch` `config` is optional, as on the others.
- **Breaking** (Python): `extension_render_display` returns `None` when no
  handler renders the datatype, as on WASM and NAPI; it raised `KeyError` for
  an unregistered datatype and returned `""` for one with no display.
- **Breaking** (Python): `find_needed_collections(tree_json, alias_to_collection)`
  takes the alias map, as on WASM and NAPI (it took the graph's JSON and built
  the map itself; `build_alias_to_collection_map` does that now). Its old name
  `get_needed_collections`, with the old arguments, is removed rather than
  deprecated.
- **Breaking** (core): `resolve_labels_full`, unused since Python's free
  `resolve_labels` went, is removed.
- Python's `ResourceModelWrapper` takes a node's children (and their order),
  the nodegroup ids, nodegroup names and the root from core, as TypeScript's
  does, rather than working them out over its own graph: children and
  nodegroup ids come in core's (alias / id) order, not the graph's.
  **Breaking** (Python): `get_nodegroup_name` gives the nodegroup's grouping
  node's name (it gave the first node found in the nodegroup), and raises
  `KeyError` for a nodegroup with no grouping node (it returned the id).
- **Breaking** (Python): `PyResourceModelWrapper`'s `get_child_nodes`,
  `get_node_objects` and `get_node_objects_by_alias` give nodes as dicts
  (core's serialisation), not JSON strings; `get_child_nodes` is in alias
  order.
- **Breaking** (all bindings): a permission key must be a nodegroup id, `""`
  (the root) or the alias of a nodegroup's grouping node. Any other key is an
  error from core, every one reported at once, and leaves the rules as they
  were: another node's alias, lifted to its nodegroup, would grant or deny its
  siblings too, and an unknown key quietly did nothing. TypeScript resolved an
  alias to the node's id, core to its nodegroup; core now resolves every key.
- `get_permitted_nodegroups` / `getPermittedNodegroups` give core's effective
  rules on every binding: each nodegroup's own rule, else the model's default,
  and the root's, a conditional rule as `{path, allowed}` (`allowed` sorted).
  Natively they gave booleans; TypeScript's and Python's model wrappers gave
  the rules last set, or, before any, every nodegroup permitted (Python, even
  when the model denies by default).
- TypeScript's `isNodegroupPermitted` asks core. It read the rules last set,
  so a nodegroup without one counted as denied even when the model allows by
  default. Its `permittedNodegroups` property is gone.
- Python's `set_permitted_nodegroups` leaves validation to core, as on WASM
  and NAPI; the errors are core's.
- Python's `RustRdmCollection.from_nested_labels` adds a label repeated in
  the structure once (it re-added the concept), as `update_from_nested_labels`
  does. NAPI's `loadCollectionJson` and `loadFromSkosJson` each take one SKOS
  collection or an array of them.
- Loading a whole resource is core's `load_resource` on NAPI and Python, from
  JSON or a registry. Its tiles count only if they are loaded (its
  `tiles_loaded`, else whether it has any), as TypeScript's
  `resourceTilesLoaded`: NAPI's `loadFromRegistry` counted a resource with
  `tiles: []` as fully loaded, so a lazy lookup fetched nothing.

## 2.0.0-alpha.149

### Added
- Tiles-to-tree conversion (`resource_tiles_to_tree`, and every binding's
  tree and display JSON) looks a parent's children up rather than testing
  every value of the child node: near-flat per tile as a resource grows
  (3,060 tiles: 51 → ~40 µs a tile). **Breaking** (Rust):
  `PseudoListLike` has `matching_entries_at` and `values`, and
  `VisitorContext` a `matches` field (`Default::default()`).
- Reading a node's children no longer scans every tile of its nodegroup, so
  a resource read through the ORM takes time linear in its tiles, where it
  was quadratic in a multi-valued nodegroup's (1,540 tiles: 90 ms → 11 ms).
  A lazy wrapper gets an empty tile store from core on every binding (Python
  had none until its first fetch).
- Reading a resource through the ORM no longer copies a tile, all its
  values with it, each time one of its nodes is read, and a node's children
  are indexed once per graph rather than rebuilt on every read: a full
  traversal of a large model (Heritage Item, a tile per nodegroup) takes
  about a quarter of the time it did. **Breaking** (Rust): `TileStore` holds
  `Arc<StaticTile>` (change a stored tile by replacing it: `Arc::make_mut`,
  or a new `Arc`); `ModelAccess::get_child_nodes`,
  `GraphModelAccess::get_child_nodes` and `PseudoNodeCore.child_nodes` are
  `Arc<ChildNodes>`.
- A node's child aliases come back sorted on every binding
  (`childNodeAliases`, `getChildNodeAliases`, `getChildNodes`), where they were
  in hash order, which differed between processes and bindings.
  **Breaking** (Rust): `ModelAccess::get_child_nodes`,
  `GraphModelAccess::get_child_nodes` and `PseudoNodeCore.child_nodes` are
  `ChildNodes` (a `BTreeMap<String, Arc<StaticNode>>`), not a `HashMap`.
  Benchmark and plan: `notes/orm-traversal-performance.md`.
- No extension module links a copy of alizarin-core any more
  (`notes/extension-interface-split.md`): clm, filelist and geo build against
  `alizarin-extension-api`, which now holds the plain data both sides name
  (`StaticTile`, `StaticNode`, `StaticNodegroup`, `StaticTranslatableString`,
  `StaticEdge`, `DeriveConfig`, `IndexSpec`, `ValidationResult`,
  `ExtensionError`, …), re-exported by core at the same paths. A copy of core
  in an extension had its own, empty, language and registries. A CI guard
  (`scripts/guards/no_second_core.py`) keeps it so.
- Fixed: geo's UTM wrote a translatable (`string`) output in English
  whatever the host's language. The host now coerces every derived value, in
  its own language and with its own extension handlers.
- Fixed: `@alizarin/geo-napi` registered geo's handler but not its UTM derive
  provider, and `@alizarin/filelist` never registered `@alizarin/filelist-napi`
  on the NAPI backend. `@alizarin/geo` on NAPI no longer rejects (unhandled)
  registering its WASM build's provider.
- Fixed: a concept's stored URI was dropped when clm resolved references
  across the C ABI (Python, NAPI), so a built CLM item URI replaced it.
- clm's base URI can be set on every binding: `setClmBaseUri`,
  `getClmBaseUri`, `clearClmBaseUri` from `@alizarin/clm` (and the
  `@alizarin/clm-napi` module), as `alizarin_clm.set_clm_base_uri`; the JS
  view models build URIs with clm's Rust on it rather than a hardcoded
  `http://localhost:8000/…`.
- Extension graph mutations on every binding: NAPI gains
  `registerExtensionMutation` (a native pointer), `unregisterExtensionMutation`,
  `hasExtensionMutation`, `getRegisteredExtensionMutations` and
  `applyMutationsWithExtensions`; Python gains `unregister_extension_mutation`,
  and `register_extension_mutation` also takes an extension's capsule;
  `alizarin` (JS) gains `registerExtensionMutation`/`hasExtensionMutation`.
  Listings are sorted on every binding. `clm.reference_change_collection` is
  one implementation (clm core), registered by importing clm on all three.
- Fixed (build): every extension's Python library was named `_rust`, so in
  the shared target directory one extension's build could package another's.
- **Breaking** (extension authors): extension `ABI_VERSION` is 7. A derive
  provider returns raw values, which the host coerces; it implements
  `alizarin_extension_api::ExtDeriveProvider` (over a `DeriveLookup`), and
  `derive_with`/`derive_provider_info`/`free_derive_result` moved from
  `alizarin_core::derive_abi` to `alizarin_extension_api`
  (`alizarin_core::derive_abi::InProcess` runs one in-process).
  `CallbackGraph` is gone. `MutationHandlerInfo` carries an `AbiFingerprint`,
  which gained `mutation_info_size`. Rebuild extensions against this
  alizarin.
- **Breaking** (Rust): `DeriveConfig::resolve_nodes(graph)` is
  `resolve_derive_nodes(&config, graph)`; `StaticTile::ensure_id` is gone
  (the bindings' `ensureId` remains); `alizarin_geo_core::utm::register_global`
  is gone (register through the host). clm/filelist/geo cores'
  `ExtensionTypeHandler` impls, `register` and `create_*_handler` are behind
  their default `core` feature; `alizarin_clm` and `alizarin_filelist` (Rust)
  no longer re-export them, and clm Python's `mutations` feature is gone.
- Fixed: alizarin-pg's `batch_trees_to_pg_copy` could not work: its module
  has its own copy of core, so a graph registered with alizarin was "not
  registered", and extension handlers and concept labels were never applied.
  It now has alizarin convert the batch (new `batch_trees_to_row_sink`, Python)
  and hand each tile and resource back as borrowed C-ABI rows, written
  straight into COPY text, with no copy or re-parse at the boundary. Same
  signature and output; the module no longer links a copy of core.
  `alizarin-pg-core`'s `StaticResource` API is now behind its default `core`
  feature, beside new borrowed-field writers (`write_tile_fields`,
  `write_resource_fields`).
- **Breaking** (extension authors): extension `ABI_VERSION` is 6 (adds
  `RowSinkInfo`). Extensions built against 5 are refused; rebuild them
  against this alizarin.
- Fixed: on WASM, editing an extension datatype's value (clm `reference`,
  filelist `file-list`, …) stored it uncoerced: core's edit path reads the
  global extension registry, which only NAPI's and Python's C-ABI registration
  filled. WASM's `registerExtensionHandler` and `unregisterExtensionHandler`
  now keep it in step, so edits coerce identically on every binding.
- `@alizarin/filelist` renders display through alizarin-filelist-core's
  `renderFileListDisplay` (as NAPI and Python do), not a TypeScript copy.
- Tests: clm and filelist values through the ORM on WASM, NAPI and Python
  (`tests/dual-backend/extensions.test.ts`, `test_extensions.py`), on the
  extensions' current builds: the NAPI extension builds had no test before.
- Fixed: two managers (or model wrappers) over one graph shared, and
  overwrote, one set of permissions and prunes, on every binding: the later
  `initialize` default or `setPermittedNodegroups` replaced the earlier's, so
  a public and a private view of a graph could not be open at once. Each model
  now keeps its own, by its `modelId` (Python `model_id`), and its instances
  read through it. `createInstanceWrapperForResource` takes an optional
  `modelId`; `newWASMResourceInstanceWrapperForModel` and
  `NapiResourceInstanceWrapper` take one in place of the graph id. Functions
  given only a graph id use the graph's most recently loaded model.
- Resource registry parity: NAPI gains `getAllFull`, `isEmpty` and
  `getGraphId`; WASM and Python gain `getFilteredTileValues` /
  `get_filtered_tile_values`; Python gains `memory_stats` and
  `memory_stats_detailed`. Golden route `registry:reads` holds the reads to
  one output on all three.
- Fixed: WASM's and Python's `getValueToResourcesIndex` now render extension
  datatypes through the registered handlers, as NAPI's did, so an index over
  (say) a reference node is the same on every binding.
- NAPI's `mergeFromBusinessDataJson` reads through core's business data
  reader (as `loadFromBusinessDataBytes`), not its own: it now accepts what
  that reader accepts and fills `tiles_loaded` and descriptors the same way.
- Docs: "Batch and ETL" (`docs/batch-etl.mdx`): business data loaded in
  bulk into the registry, read raw (`getFull`, `hasFull`, `contains`, …) or
  through the ORM with no resource files, `isPublic` and `__scopes`, and the
  Python route; run as written on all three bindings. The LLM reference gains
  the registry and permissions.
- `ArchesClientLocal.getResource`: when `resourceIdToFile` names a file that
  does not exist, the error names the resource and says to load its business
  data into the registry, instead of a bare `ENOENT`.
- NAPI: the RDM cache's lookups WASM and Python have (`getCollectionIds`,
  `lookupLabel`, `lookupConcept`, `lookupValue`, `getConceptIdForValue`,
  `validateValue`, `addCollectionsFromSkosXml`), and the global RDM cache
  functions (`setGlobalRdmCache`, `hasGlobalRdmCache`, `clearGlobalRdmCache`,
  `addToGlobalRdmCacheFromSkosXml`, `addCollectionToGlobalRdmCache`,
  `removeFromGlobalRdmCache`, `globalRdmLookupLabel`, `globalRdmHasCollection`,
  `globalRdmGetParentId`, `globalRdmGetCollectionIds`). Tree-to-tiles label
  resolution against the global cache now works from NAPI.
- Python: `RustRdmCache.lookup_label`, `remove_collection` (returning whether
  it was there) and `resolve_labels(tree_json, alias_to_collection, strict)`;
  `global_rdm_lookup_label` (a label string, as WASM's and NAPI's),
  `global_rdm_get_collection_ids` and `remove_from_global_rdm_cache`. The
  package now also exports the `global_rdm_*` lookups it already had
  (`global_rdm_has_collection`, `global_rdm_lookup_value`,
  `global_rdm_concept_pref_label`, `global_rdm_get_parent_id`).
- All three bindings' RDM lookups and global-cache functions are core's, held
  to one set of expected results (golden routes `rdm`, `rdm:global`).
- NAPI and Python: the deterministic id functions WASM had,
  `generateCollectionUuid` / `generate_collection_uuid`,
  `generateConceptUuid`, `generateValueUuid`, `parseRdmNamespace`,
  `labelsToDeterministicString`; NAPI also `generateUuidV5` (Python had
  `generate_uuid_v5`). Core's on every binding, held to one set of expected
  ids.
- Python: `GraphManager.load_prebuild(dir, base_uri)` loads a prebuild
  directory's graphs, collections and business data, and
  `GraphManager.load_graph(name_or_id)` finds a model by class name (case
  and spaces aside) or graph id, as TypeScript's `loadGraph`. The manager's
  resources are held by core's registry (`gm.registry`), which references
  resolve against. Core: `StaticResourceRegistry::load_prebuild_business_data`;
  NAPI: `registry.loadPrebuildBusinessData(dir)`; Python:
  `ResourceRegistry.load_prebuild_business_data(dir)`.
- NAPI: `treeToTiles`, `batchTreesToTiles`, `mergeResources`,
  `batchMergeResources`, with WASM's arguments. TypeScript: the same four
  exported from `alizarin`, on either backend. Core now does all of each
  (`tree_to_tiles_from_json`, `batch_trees_to_tiles_from_json`,
  `merge_resources_from_json`, `batch_merge_resources_from_json`); WASM and
  Python wrap them.
- NAPI: `compareNodes(a, b)`; Python: `compare_nodes(a, b)`; TypeScript:
  `compareNodes` from `alizarin`, on either backend. Whether two nodes are
  the same apart from their ids, as WASM's `StaticNode.compare`.
- NAPI: `setRdmNamespace`, `getRdmNamespace`, `getRdmNamespaceRaw`,
  `hasRdmNamespace`, `clearRdmNamespace`, as on WASM. Python:
  `get_rdm_namespace_raw`. TypeScript: `setRdmNamespace` and
  `getRdmNamespaceRaw` exported from `alizarin`, on either backend. Core now
  keeps the string the namespace was set from (it was a WASM-only global).
- NAPI: `tilesToTree`, `cardsToTree`, `batchTilesToTrees`, against the
  registered graph the resource names. TypeScript: the same three exported
  from `alizarin`, on either backend. Python: `cards_to_json_tree` exported
  from `alizarin` (it was only in the compiled submodule).
- NAPI: `constructStatic(kind, value)` and `resourcesFromBusinessDataJson`.
  Python: `construct_static` and `resources_from_business_data_json`. A
  static type, or a business data file's resources, built by core as WASM's
  constructors build them. Python's `canonical_static` is now core's, and
  takes `"graph_meta"`.
- Python: `ResourceRegistry.load_from_business_data_bytes`, as WASM's and
  NAPI's `loadFromBusinessDataBytes`. Core now decides each ref's `isPublic`
  (its `__scopes` include `"public"`); both bindings had their own copy.
- NAPI: `staticResourceFromSummary`. Python: `static_resource_from_summary`
  and `summary_to_metadata`. A lightweight resource (no tiles,
  `tiles_loaded: false`) or the metadata from a registry summary, as WASM's
  `StaticResource.fromSummary` and `summary.toMetadata()` give; core builds
  all of them. `createStaticResourceFromSummary` on NAPI uses it (it built the
  object by hand).

### Changed
- **Breaking:** the default nodegroup permission must be chosen.
  `graphManager.initialize({ defaultAllowAllNodegroups })` rejects without
  it, and Python's `GraphManager(default_allow_all_nodegroups=...)` is
  required (keyword-only). Every model the manager builds follows it:
  `loadGraph` and `get` used to default to allow-all whatever `initialize`
  said, while `getResource` followed it, so the option half-worked. To keep
  the old reading behaviour, pass `true`; a public view passes `false` and
  grants nodegroups with `setPermittedNodegroups`. `graphManager.get` before
  `initialize` now throws instead of initialising with the defaults (a `get`
  racing an `initialize` in flight still waits for it). See
  `docs/permissions.mdx`.
- **Breaking:** a model built outside a manager must be given its default
  too. TypeScript's `new ResourceModelWrapper(wkrm, graph, viewModelClass,
  defaultAllow)` throws without `defaultAllow` (it defaulted to deny; a
  `null` view-model class is accepted); Python's `ResourceModelWrapper(wkrm,
  graph, default_allow)`, `ResourceModelWrapper.from_graph_id(graph_id,
  default_allow)`, `alizarin.load_model(graph_id, default_allow)` and the
  native `PyResourceModelWrapper(graph_id, default_allow)` require it (they
  defaulted to allow). The bindings disagreed; now neither guesses. Pass
  `false` where the TypeScript default was relied on, `True` where Python's was.
- Fixed: asking a model whose permissions were never set
  (`isNodegroupPermitted`, `getPermittedNodegroups`) filled in all-true and
  wrote it to the backend, turning a deny-by-default model allow-all. It now
  reads the backend's own rules.
- Python: `ResourceModelWrapper(wkrm, graph, default_allow=True)`,
  `from_graph_id(graph_id, default_allow=True)` and
  `set_default_allow_all_nodegroups`; `GraphManager.getResource` builds its
  model as `load_graph` does.
- Tiles to trees (`tilesToTree`, `cardsToTree`, `batchTilesToTrees`; Python
  `tiles_to_json_tree`, `cards_to_json_tree`, `batch_tiles_to_trees`) read a
  resource by one rule in core. **Breaking**, where it differed:
  - a resource with no `resourceinstanceid` takes its tiles'
    `resourceinstance_id`; with neither it is an error (a random id was
    invented). Give the resource its id.
  - a resource naming another graph than the one converted against is an
    error (WASM relabelled it with the graph's id).
  - malformed `tiles` are an error in Python too (it gave an empty tree).
  - Python's `batch_tiles_to_trees` result always has `errors` and
    `error_count`, as WASM's did.
- NAPI: `createStaticResource`, `createStaticNode`, `createStaticNodegroup`,
  `createStaticEdge`, `createStaticCard`, `createStaticPublication`,
  `createStaticCardsXNodesXWidgets`, `createStaticGraphMeta` (and `new
  StaticResource(…)` etc.) build through core, as on WASM; they returned
  their input unchanged. `parseStaticResources` parses through core too.
  **Breaking**, on NAPI only, where it differed from WASM:
  - malformed input is an error (it was passed through).
  - a resource gets `tiles_loaded` (as given, else whether it has tiles).
  - `parseStaticResources` on JSON with no `business_data.resources` is an
    error (it gave `[]`).
  - `new StaticTile(…)` gives a `NapiStaticTile`, as `createStaticTile` does
    (it gave the input object).
- Business data is read by one reader in core on every path (the prebuild
  loader, `loadFromBusinessDataBytes`, `parseStaticResources` /
  `StaticResource.fromBusinessDataJsonString`, Python's
  `resources_from_business_data_json`). Where they differed:
  - **Breaking:** `parseStaticResources` gives a resource with no tiles
    `tiles_loaded: true` (it was `false`): the file holds all its tiles. A
    declared `tiles_loaded` is kept (the loader overrode it with `true`).
  - `parseStaticResources` accepts a resource without `descriptors`, with
    `metadata: null`, or a bare resource rather than the wrapper, as the
    loader did. Any `StaticResource` read from JSON takes absent
    `descriptors` as empty.
  - A malformed `business_data` wrapper is reported as such (the error was
    about a bare resource's missing `resourceinstance`).
  - The loader reads about 30% faster.
- Trees to tiles on WASM, where it differed from Python (now one rule in
  core):
  - concept labels in a tree resolve to ids against the global RDM cache
    when one is set (`setGlobalRdmCache`), as in Python; they were left as
    given.
  - `batchTreesToTiles(…, fromCamel: true)` matches camelCase aliases, as
    `treeToTiles` and Python do, instead of rewriting every key in the trees
    to snake_case first.
  - `batchTreesToTiles` always returns `warnings` (it was dropped when
    empty), and now `warning_count`, as Python.
  - a malformed batch in `batchMergeResources` gives core's message
    (`Batch 2: …`), as Python.
- **Breaking:** `StaticNode.compare(a, b)` (WASM) returns a name, not a
  number: `"same"` (was `2`, and `true` for one object twice),
  `"same_ids_partial"` (`1`), `"nodeid_conflict"` (`-1`),
  `"nodegroup_id_conflict"` (`-2`), `"graph_id_conflict"` (`-3`),
  `"different"` (`false`). The rule is now core's, the per-node equality a
  graph diff needs, and a bad argument throws (it logged and gave `null`).
  An id missing on one side and `null` on the other now counts as unset on
  both.
- Business data from CSV (`buildResourcesFromBusinessCsv`, NAPI
  `buildBusinessDataFromCsv`, Python `build_resources_from_business_csv`) is
  one core function on every binding: extension types always go through the
  extension registry (WASM and Python used none; NAPI only with an
  `rdmCache`). Concept labels resolve against the collections, or against
  NAPI's `rdmCache` when given, as before. An invalid graph or collections
  argument is `Invalid graph JSON: …` / `Invalid collections JSON: …` on
  every binding.
- WASM: `buildGraphFromModelCsvs` returns core's serialisation (sorted keys),
  as NAPI does.
- Python: `build_graph_from_model_csvs` and `validate_model_csvs` exported
  from `alizarin` (they were only in the compiled submodule).
- **Breaking:** extension coercion returns core's `{tileData, displayValue,
  warnings}` (`warnings` always present) on NAPI (`extensionCoerce`, which
  dropped `warnings` when empty) and Python (`coerce_with_extension`, which
  gave a tuple of two JSON strings and dropped warnings). Without a handler
  that can coerce, both give `null` / `None` (Python raised `KeyError`).
- **Breaking:** a populate result's `getAllValues()` is a plain object of
  pseudo lists by alias on WASM and NAPI (WASM gave a `Map`; NAPI gave
  summaries, `{nodeAlias, isSingle, isLoaded, totalValues}`, which each list
  has).
- Python: `TreeToTilesIterator` converts each tree as `json_tree_to_tiles` and
  `batch_trees_to_tiles` do, resolving concept labels against the global RDM
  cache (it left them unresolved).
- **Breaking:** `importPrebuild` / `import_prebuild` return core's summary,
  `{graphIds, collectionIds, collections, ontologyConfigs}`, on NAPI and
  Python (Python's were `graph_ids`, `collection_ids`; it keeps its
  validator, as `ontologyValidator`). NAPI's takes the extra reference-data
  and ontology directories, as Python's did.
- **Breaking:** prebuild export data is core's on WASM and NAPI:
  `{graphFiles, referenceDataFiles, businessDataFiles}` of `{relativePath,
  content}` (NAPI's `buildExportData` gave `{files, graphFileCount,
  referenceDataFileCount}`). WASM's `buildPrebuildExport` takes `graphIds`,
  as NAPI's did. TypeScript: `buildPrebuildExport(baseUri, graphIds?)` from
  `alizarin`, on either backend.
- **Breaking (Python):** view models' `describeField()` /
  `describeFieldGroup()` (and pseudos' `describe_field` /
  `describe_field_group`) name a field as TypeScript does: `"<model> - <node
  name>"`, and `"<model> - <nodegroup name>"` for its group, `[…]` for a
  list (they gave the node's alias, and the nodegroup's id). The rule is
  core's (`describe_field`, `describe_field_group`, on every binding); a
  nodegroup's name is its grouping node's (Python's `nodegroup_name`), where
  Python took the first node it found in the group.
- **Breaking (Python):** `ResourceRegistry.populate_caches` returns
  `unknownReferences` / `hasUnknown` (were `unknown_references` /
  `has_unknown`), and `resolve_path` returns `nodegroupId` / `isSingle` /
  `targetNodeId` (were snake_case): core now builds both outputs, as WASM and
  NAPI already named them. Rename the keys you read.
- Python: the static types' `from_dict` read their input through core
  (`construct_static`), as WASM's constructors and NAPI's `createStatic*` do,
  instead of parsing it themselves. **Breaking**, where Python's own parse
  differed:
  - a dict missing a field core requires is a `ValueError` (Python filled in
    defaults, e.g. `StaticNode.from_dict({"nodeid": …})` gave `name=""`).
    Give the field.
  - `StaticResource.from_dict` settles `tiles_loaded` (as given, else whether
    it has tiles), as WASM's `new StaticResource(…)` does; `to_dict` then
    includes it.
  `alizarin.static_types.from_core(cls, data)` reads a dict that is already
  core's output (from a native call) without building it again.
- A resource's descriptors (`getDescriptors()`, `getName()`; Python
  `get_descriptors()`) take the resource's stored `name` when the graph's
  descriptor function gives none, or the graph has none (it was `null`).
  Arches keeps the computed name there. The resource's own `descriptors`
  are unchanged, so exports are too.
- Malformed resource descriptors (`{"name": 5}`, or the same under a
  language) are an error when a resource is read. The business-data loader
  used to drop them silently to empty.

### Removed
- WASM: `ExampleEdgeWrapper` and `ExampleNodegroupWrapper`, the
  `wasm_wrapper!` macro's demo, which had leaked into the API; use
  `StaticEdge` / `StaticNodegroup`. `WasmNodegroupResult`, which nothing
  returned.

### Fixed
- A graph built from CSVs lists its collections in the order they first
  appear in collections.csv; it was hash order, so it changed from run to
  run.
- A graph exports to a file named by its English name (else its
  lowest-keyed language's), as documented; it took the current language,
  so the same graph's file name changed with the UI language.
- Python: `str()` of a number view model is as TypeScript's: `"7"`, not
  `"7.0"` (and `1e+21`, `NaN`, …), by core's `number_display`
  (ECMAScript's Number::toString, from the `ryu-js` crate), exported from
  `alizarin`.
- `ResourceInstanceViewModel.getName()` / `getSlug()` / `getDescription()` /
  `getMapPopup()` give `null` when there is no value on either backend (NAPI
  gave `undefined`); typed `string | null`.
- `ArchesClientLocal.getResource` on a resource not in the file
  `resourceIdToFile` names says so (it threw a `TypeError` setting
  `__source`), and reads a one-resource file as well as a business data file.
- `graphManager.initialize()` takes a plain options object
  (`{ graphs: [...] }`); `ConfigurationOptions` is not exported, so typed
  callers could not pass any.
- `loadGraph()` / `get()` on an unknown model name list the names known (and
  say if `initialize()` has not run), in one message for both.
- Docs: new [Local testing](docs/local-testing.mdx) (`ArchesClientLocal`
  setup, the graph list's format, preloading for references) and
  [Resource references](docs/resource-references.mdx) (stubs, retrieval,
  descriptors and `__cache`) guides, run as written by
  `tests/dual-backend/docsLocalRecipe.test.ts`; `loadGraph`'s naming
  documented in the JS API and LLM reference.
- Python CLI: `alizarin to-trees` and `alizarin convert` failed on every run
  (they passed their bindings an argument those do not take).
- Per-language resource descriptors (Arches' `{"en": {"name": …}}`) are read
  wherever a resource is, as "en", else the lowest language, and written flat.
  Only the business-data loader read them; elsewhere (`StaticResource` from
  JSON, Python's `canonical_static`) they became empty.
- NAPI: `ArchesClientLocal` parsed collections from SKOS XML against
  `http://localhost/` whatever namespace was set, since NAPI had none; it uses
  the namespace's string, as WASM does.
- Python: `StaticGraph.to_dict` keeps the keys of a graph's `publication`
  that it does not model (`user_id`, `most_recent_edit_id`), as core does;
  `StaticPublication` holds them in `extra`.
- Python: a card's `is_editable: null` stays `None` (it became `True`), and a
  resource's `tiles: []` is written back as `[]` (it was dropped), as core
  does.
- Python: `StringViewModel`, `DateViewModel`, `UrlViewModel`,
  `ConceptValueViewModel`, and clm's `ReferenceValueViewModel` and filelist's
  `FileItemViewModel` survive `copy.copy`, `copy.deepcopy` and `pickle` (they
  raised). `DateViewModel` supports `datetime` arithmetic, `replace()` and
  `astimezone()` (they raised); the results are `DateViewModel`s.
- Python: `describeField()` / `describeFieldGroup()` on view models (core, clm,
  filelist) raised `AttributeError` once the view model had its parent; they
  return the field's description. (It still differs from TypeScript's, which
  prefixes the model name.)
- Python: `ResourceModelWrapper.all()` returns the model's registered
  resources (it returned `[]`). `params` takes `limit` and `lazy` (default
  `False`, as in TypeScript).
- Python: reading through a resource-instance reference into another resource
  (`await group.members[0].name`), `for_json(cascade=True)` on an unloaded
  reference, and the reference's cache entry raised `AttributeError`
  (`GraphManager` has no `get_root_view_model`). They now load the resource
  through `GraphManager.getResource`, as TypeScript does.
- Python: `StaticResource.from_dict` accepts Arches' per-language descriptors
  (`{"en": {...}}`), which crashed `GraphManager.register_resource` on
  resources straight from an Arches export. It takes `"en"`, else the first
  language, as core's business-data loader does. (Core's own
  `StaticResource` parsing still drops them; that is to be made one rule in
  core.)

## 2.0.0-alpha.148

### Added
- Resource lifecycles: `resourceLifecycleState` / `transitionResourceLifecycle`
  (Python `resource_lifecycle_state` / `transition_resource_lifecycle`) on
  every backend. Transitions are strict by default. Composing layers whose
  lifecycle states disagree gives a Conflict state, resolved by a transition
  record. See `docs/lifecycles.mdx`.

### Fixed
- Python: `DateViewModel.for_json()` returned the raw stored string on
  Python 3.12+ (where `datetime.replace` builds the subclass); it returns the
  ISO timestamp again.
