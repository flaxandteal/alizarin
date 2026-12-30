"""
Regenerate tests/orm-parity.json, the ORM manifest: every class of the
TypeScript ORM (js/) and the Python one (crates/alizarin-python/python/alizarin)
and their public members, paired, each one-sided item with a reason:
`ecosystem: ...` (by design) or `gap: ...` (to fix). Its native counterpart is
tests/binding-parity.json (binding_manifest.py); this one covers the classes
users hold, so a member added on one side only fails the parity tests
(tests/ormParity.test.ts, crates/alizarin-python/tests/test_orm_parity.py)
until it is paired or given a reason here.

A TS member pairs with a Python one of the same name, its snake_case form, or
the name MEMBER_RENAMES gives; `toString` with `__str__`. Reasons come from
REASONS, else the manifest's existing ones, else "gap: unclassified".

Usage:
  node scripts/guards/orm_surface.mjs > /tmp/orm-ts.json
  .venv/bin/python scripts/guards/orm_manifest.py /tmp/orm-ts.json > /tmp/orm-parity.json
Then review the diff against tests/orm-parity.json before replacing it.
"""
import fnmatch
import json
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from orm_surface import python_orm_surface  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parents[2]
MANIFEST = ROOT / "tests/orm-parity.json"
UNCLASSIFIED = "gap: unclassified"
SIDES = ("ts", "python")

# The same class, named differently: TS name -> Python name.
CLASS_RENAMES = {
    # TS's static wrappers (js/static) and Python's dataclasses, which are its
    # wrappers (notes/static-wrapper-design.md).
    "Card": "StaticCard",
    "CardsXNodesXWidgets": "StaticCardsXNodesXWidgets",
    "Constraint": "StaticConstraint",
    "Edge": "StaticEdge",
    "FunctionsXGraphs": "StaticFunctionsXGraphs",
    "Graph": "StaticGraph",
    "GraphMeta": "StaticGraphMeta",
    "Node": "StaticNode",
    "Nodegroup": "StaticNodegroup",
    "Publication": "StaticPublication",
    "Resource": "StaticResource",
    "ResourceDescriptors": "StaticResourceDescriptors",
    "ResourceMetadata": "StaticResourceMetadata",
    "ResourceReference": "StaticResourceReference",
    "ResourceSummary": "StaticResourceSummary",
    "Tile": "StaticTile",
    "TranslatableString": "StaticTranslatableString",
}
STATIC_WRAPPERS = {ts for ts, py in CLASS_RENAMES.items() if py.startswith("Static")}
# The wrappers' word table: core's field name -> the wrapper's (js/static/fields.ts).
STATIC_FIELD_NAMES = json.loads((ROOT / "js/static/fields.json").read_text())

# The same member, named differently: (TS class, TS member) -> Python member.
MEMBER_RENAMES = {
    ("GraphManager", "defaultAllow"): "default_allow_all_nodegroups",
    ("NodeConfigManager", "clear"): "clear_cache",
    ("PseudoValue", "fromWasm"): "from_rust",
    ("ResourceInstanceWrapper", "cache"): "value_cache",
    ("StaticDomainValue", "forJson"): "to_dict",
    ("StaticValue", "toJSON"): "to_dict",
    # The handle wrappers' own toJSON (the JSON wrappers' is JsonWrapper's).
    ("Graph", "toJSON"): "to_dict",
    ("Resource", "toJSON"): "to_dict",
    ("Tile", "toJSON"): "to_dict",
}

ECO_CLIENT = "ecosystem: Python has no remote client; resources come into its GraphManager's core registry (A-3)"
ECO_STORE_TS = "ecosystem: Python's store is its GraphManager's core registry (`registry`) (A-3)"
ECO_STORE_PY = "ecosystem: TS's store is `staticStore`, over its client and core's registry (A-3)"
ECO_TRACING = "ecosystem: TS's tracing (js/tracing), for the WASM crate's timings"
ECO_STATIC = (
    "ecosystem: TS's static types are the backend's classes or plain objects (js/static-types.ts); "
    "Python's are dataclasses mirroring core's"
)
ECO_PROTOCOL = "ecosystem: an interface in TS (js/interfaces.ts), a Protocol in Python"
ECO_BACKEND = (
    "ecosystem: TS calls its backend wrapper (`handle`) for this; Python's is private (`_rust_core`), "
    "so the ORM wraps the call"
)
ECO_FROM_DICT = "ecosystem: Python's dataclass from a dict; TS builds from the backend's object"
ECO_PRUNE = "ecosystem: TS's tile-pruning flag; Python's core loads only the tiles the model permits"
ECO_CARD_INFO = (
    "ecosystem: a card's own details: TS's `$card` (`$cards` on the root), Python's `_card` (`_cards`), "
    "as the resource view model's `$`/`_i`, so no node alias clashes with them"
)
ECO_INTERNAL_TS = "ecosystem: internal to the TS ORM, not exported from js/main.ts"
ECO_GRAPH_REGISTRY = (
    "ecosystem: Python's graph is a dataclass; registering one, its schema and overriding its descriptor "
    "template are the module's functions over a registered graph (register_graph, get_graph_schema, "
    "override_descriptor_template)"
)
ECO_CORE_INTERNALS = "ecosystem: core's internals (`__cache`, `__scopes`), which TS's wrappers leave out (js/static/fields.json)"
ECO_FREE = (
    "ecosystem: TS releases a backend's handle at once, as the JS collector doesn't count WASM memory; "
    "Python's dataclass holds plain data, refcounted"
)

# Reasons for one-sided items: ("class:<TS or Python name>" or
# "op:<class>.<member>", fnmatch) -> {side lacking it: reason}.
REASONS = [
    # Classes TS has alone.
    ("class:ArchesClient*", {"python": ECO_CLIENT}),
    ("class:GraphResult", {"python": ECO_CLIENT}),
    ("class:StaticStore", {"python": ECO_STORE_TS}),
    ("class:CardComponent", {"python": ECO_INTERNAL_TS}),
    ("class:Widget", {"python": ECO_INTERNAL_TS}),
    ("class:ConfigurationOptions", {"python": ECO_INTERNAL_TS}),
    ("class:GraphLoadingValidator", {"python": "ecosystem: TS's validation entry point (alizarin/validation, "
                                               "JSON Schema with ajv)"}),
    ("class:PseudoUnavailable", {"python": ECO_INTERNAL_TS}),
    ("class:TileDataMap", {"python": "ecosystem: the write-through Map TS gives a native tile's `data` (B-15); "
                                     "Python's StaticTile.data is a dict, live already"}),
    ("class:Span*", {"python": ECO_TRACING}),
    ("class:Tracer*", {"python": ECO_TRACING}),
    ("class:SummaryExporter", {"python": ECO_TRACING}),
    # Classes Python has alone.
    ("class:CardInfo", {"ts": "ecosystem: an interface in TS (js/cardViewModels.ts), a dataclass in Python"}),
    ("class:ConditionalPermission", {"ts": "ecosystem: a type in TS (js/interfaces.ts), a TypedDict in Python"}),
    ("class:I*", {"ts": ECO_PROTOCOL}),
    ("class:CustomDatatype", {"ts": "ecosystem: the type of CUSTOM_DATATYPES' extension classes; TS's map "
                                    "holds IViewModel classes"}),
    ("class:CoreCollection", {"ts": "ecosystem: Python's view of a collection in core's global RDM cache; TS's "
                                    "StaticCollection reads that cache itself"}),
    ("class:EditableList", {"ts": "ecosystem: Python's editable list of a child's values (append, del, ...); "
                                  "TS's PseudoList edits with push and splice"}),
    ("class:Static*", {"ts": ECO_STATIC}),
    ("class:ResourceRegistry", {"python": "ecosystem: Python's is the binding's RegistryHandle (A-3), "
                                          "already snake_case; TS's wraps the handle's results"}),
    # The handle wrappers (js/static/handles) and Python's dataclasses.
    ("op:Graph.from", {"python": "ecosystem: TS's graph over a backend's handle, one per handle; Python's "
                                 "dataclass holds the graph's JSON itself"}),
    ("op:Graph.register", {"python": ECO_GRAPH_REGISTRY}),
    ("op:Graph.schema", {"python": ECO_GRAPH_REGISTRY}),
    ("op:Graph.overrideDescriptorTemplate", {"python": ECO_GRAPH_REGISTRY}),
    ("op:Graph.build_indices", {"ts": "ecosystem: Python's dataclass builds its lookups when asked; TS's Graph "
                                      "builds each on first use"}),
    ("op:Graph.extra", {"ts": "ecosystem: Python keeps the graph fields it doesn't model; TS's Graph reads "
                              "every core field by name, and toJSON gives the whole"}),
    ("op:ResourceDescriptors.by_language", {"ts": "ecosystem: Python's dataclass field of core's languages; "
                                                  "TS's wrapper reads them from its JSON (toJSON)"}),
    ("op:Graph.free", {"python": ECO_FREE}),
    ("op:Resource.free", {"python": ECO_FREE}),
    ("op:Resource.cache", {"ts": ECO_CORE_INTERNALS}),
    ("op:Resource.scopes", {"ts": ECO_CORE_INTERNALS}),
    # GraphManager: TS's loads through its client; Python's is a store (A-3).
    ("op:GraphManager.archesClient", {"python": ECO_CLIENT}),
    ("op:GraphManager.staticStore", {"python": ECO_STORE_TS}),
    ("op:GraphManager.registry", {"ts": ECO_STORE_PY}),
    ("op:GraphManager.initialize", {"python": "ecosystem: TS loads its graphs through its client; Python's are "
                                              "registered (register_graph, load_prebuild) (A-3)"}),
    ("op:GraphManager.register_*", {"ts": "ecosystem: Python's store takes graphs and resources directly; TS's "
                                          "come through initialize and its client (A-3)"}),
    ("op:GraphManager.load_prebuild", {"ts": "ecosystem: Python's store loads a prebuild directory; TS's comes "
                                             "through its client (A-3)"}),
    ("op:GraphManager.all_for_model", {"ts": "ecosystem: Python's store behind ResourceModelWrapper.all; TS's is "
                                             "staticStore.loadAll"}),
    ("op:*.getPruneTiles", {"python": ECO_PRUNE}),
    ("op:*.pruneTiles", {"python": ECO_PRUNE}),
    # NodeConfigManager: TS's fills the backend's manager per graph.
    ("op:NodeConfigManager.hasGraph", {"python": "ecosystem: TS loads each graph's configs into the backend's "
                                                 "manager; Python's builds a node's config from the node"}),
    ("op:NodeConfigManager.loadFromGraph", {"python": "ecosystem: TS loads each graph's configs into the "
                                                      "backend's manager; Python's builds a node's config from "
                                                      "the node"}),
    ("op:NodeConfigManager.loadRegisteredGraph", {"python": "ecosystem: TS loads each graph's configs into the "
                                                            "backend's manager; Python's builds a node's config "
                                                            "from the node"}),
    ("op:NodeConfigManager.wasmManager", {"python": "ecosystem: TS's backend manager, which toDisplayJson takes; "
                                                    "Python builds core's per call"}),
    ("op:NodeConfigManager.cache", {"ts": "ecosystem: TS's cache is private"}),
    # PseudoList and PseudoValue.
    ("op:PseudoList.push", {"python": "ecosystem: Python's list protocol on EditableList (append, extend), "
                                      "recording the same edits (A-2)"}),
    ("op:PseudoList.splice", {"python": "ecosystem: Python's list protocol on EditableList (del, pop, remove), "
                                        "recording the same edits (A-2)"}),
    ("op:PseudoList.toString", {"python": "ecosystem: Python's list's own str()"}),
    ("op:PseudoList.alias", {"ts": "ecosystem: TS keeps the alias private (__alias)"}),
    ("op:PseudoList.from_rust", {"ts": "ecosystem: TS builds its list from the backend's in its constructor"}),
    ("op:PseudoValue.updateValue", {"python": "ecosystem: TS's loader behind getValue, which Python's get_value "
                                              "does itself (A-2)"}),
    # ReferenceDataManager.
    ("op:ReferenceDataManager.archesClient", {"python": ECO_CLIENT}),
    # The resource view model and its wrapper.
    ("op:ResourceInstanceViewModel.$", {"python": "ecosystem: TS's instance wrapper is `$`; Python's is `_i`"}),
    ("op:ResourceInstanceViewModel.modelName", {"python": "ecosystem: names a model class's model where a JS "
                                                          "minifier renames the class; Python's names survive"}),
    ("op:ResourceInstanceViewModel.of", {"python": "ecosystem: sets `modelName`, for JS minifiers; Python's "
                                                   "class names survive"}),
    ("op:ResourceInstanceWrapper.*OrmAttribute", {"python": "ecosystem: Python's view model's __getattr__ and "
                                                            "__setattr__ (A-2)"}),
    ("op:ResourceInstanceWrapper.handle", {"python": "ecosystem: TS's backend wrapper; Python's is private "
                                                     "(_rust_core)"}),
    ("op:ResourceInstanceWrapper.clear_caches", {"ts": "ecosystem: Python's own wrapped-object and JSON caches; "
                                                       "TS clears its own in release"}),
    ("op:ResourceInstanceWrapper.graph_id", {"ts": "ecosystem: TS reads it from its backend wrapper"}),
    ("op:ResourceInstanceWrapper.resource_id", {"ts": "ecosystem: TS reads it from its backend wrapper"}),
    ("op:ResourceInstanceWrapper.is_lazy", {"ts": ECO_BACKEND}),
    ("op:ResourceInstanceWrapper.set_tile_loader", {"ts": ECO_BACKEND}),
    ("op:ResourceInstanceWrapper.semantic_child", {"ts": ECO_BACKEND}),
    ("op:ResourceInstanceWrapper.to_display_json", {"ts": ECO_BACKEND}),
    ("op:ResourceInstanceWrapper.to_render_json", {"ts": ECO_BACKEND}),
    ("op:ResourceInstanceWrapper.render_*", {"ts": ECO_BACKEND}),
    # Card traversal.
    ("op:*Card*ViewModel.$card*", {"python": ECO_CARD_INFO}),
    ("op:*Card*ViewModel.then", {"python": "ecosystem: TS's guard against being taken for a promise when "
                                           "awaited; Python awaits only what defines __await__"}),
    ("op:ResourceInstanceWrapper.use_registry", {"ts": "ecosystem: Python's store is core's registry, which a "
                                                       "wrapper reads in place (A-3)"}),
    # The model wrapper.
    ("op:ResourceModelWrapper.staticStore", {"python": ECO_STORE_TS}),
    ("op:ResourceModelWrapper.iterAll*", {"python": "ecosystem: TS's async generators behind all and "
                                                    "allSummaries; Python's return lists"}),
    ("op:ResourceModelWrapper.*Generator", {"python": "ecosystem: TS's async generators behind all and "
                                                      "allSummaries; Python's return lists"}),
    ("op:ResourceModelWrapper.nodesByAlias", {"python": "ecosystem: Python's is get_node_objects_by_alias()"}),
    ("op:ResourceModelWrapper.viewModelClass", {"python": "ecosystem: TS's per-model view model class, which "
                                                          "makeInstance builds; Python's is "
                                                          "ResourceInstanceViewModel"}),
    # View models.
    ("op:BooleanViewModel.__str__", {"ts": "ecosystem: TS's BooleanViewModel is a Boolean, whose own toString it "
                                           "keeps"}),
    # The model's metadata.
    ("op:WKRM.from_meta", {"ts": "ecosystem: Python's constructor from a StaticGraphMeta; TS's constructor "
                                 "takes one"}),
    ("op:WKRM.*", {"ts": "ecosystem: Python's shortcut into the model's graph meta; TS reads wkrm.meta"}),
    # Static types.
    ("op:Static*.from_dict", {"ts": ECO_FROM_DICT}),
    # TS's static wrappers (js/static) and Python's dataclasses.
    ("class:JsonWrapper", {"python": "ecosystem: the base of TS's static wrappers; Python's dataclasses need none"}),
    ("op:*.to_dict", {"ts": "ecosystem: TS's is toJSON, on the wrappers' base class JsonWrapper"}),
    ("op:TranslatableString.to_json", {"ts": "ecosystem: TS's is toJSON, on the wrappers' base class JsonWrapper"}),
    ("op:*.copy", {"python": "ecosystem: Python copies a dataclass with copy.deepcopy"}),
    ("op:Node.compare", {"python": "ecosystem: Python's is the free function compare_nodes, over core's"}),
    ("op:ResourceSummary.fromBusinessData", {"python": "ecosystem: Python's is the free function "
                                                       "summaries_from_business_data_json, over core's"}),
    ("op:Publication.extra", {"ts": "ecosystem: a graph keeps its publication as raw JSON; Python keeps its other "
                                    "keys to write back, TS's wrapper writes through the JSON itself"}),
    ("op:Publication.as_raw", {"ts": "ecosystem: TS's toJSON is the raw JSON (it wraps it)"}),
]


def snake(name):
    return re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "_", name.lstrip("$")).lower()


def reason(key, side, existing):
    for pattern, per in REASONS:
        if fnmatch.fnmatchcase(key, pattern) and side in per:
            return per[side]
    return existing or UNCLASSIFIED


def existing_why(manifest, key, ts_member, py_member, side):
    spec = manifest.get("classes", {}).get(key)
    if spec is None:
        return None
    if ts_member is None and py_member is None:
        return (spec.get("why") or {}).get(side)
    for member in spec.get("members", []):
        if (member["ts"], member["python"]) == (ts_member, py_member):
            return (member.get("why") or {}).get(side)
    return None


def pair_members(ts_class, ts_members, py_members):
    python = set(py_members)
    used, matched = set(), {}

    def direct(name):
        return [MEMBER_RENAMES.get((ts_class, name)), name, snake(name), "__str__" if name == "toString" else None]

    def fallback(name):
        if ts_class not in STATIC_WRAPPERS:
            return []
        # A static wrapper's field reads core's field of that name; its
        # builders are Python's from Arches' JSON.
        return [field for field, wrapper in STATIC_FIELD_NAMES.items() if wrapper == name] + [
            {"create": "from_dict", "from": "from_json"}.get(name)
        ]

    # Names that match outright first, so a fallback can't take one of theirs.
    for candidates in (direct, fallback):
        for name in ts_members:
            if name in matched:
                continue
            match = next((c for c in candidates(name) if c and c in python and c not in used), None)
            if match:
                used.add(match)
                matched[name] = match
    pairs = [(name, matched.get(name)) for name in ts_members]
    pairs += [(None, name) for name in py_members if name not in used]
    return pairs


def main():
    ts_surface = json.loads(pathlib.Path(sys.argv[1]).read_text())
    py_surface = python_orm_surface()
    manifest = json.loads(MANIFEST.read_text()) if MANIFEST.exists() else {}
    renamed = set(CLASS_RENAMES.values())
    classes = {}
    for ts_class in sorted(ts_surface):
        py_class = CLASS_RENAMES.get(ts_class, ts_class if ts_class in py_surface else None)
        classes[ts_class] = (ts_class, py_class)
    for py_class in sorted(py_surface):
        if py_class not in ts_surface and py_class not in renamed:
            classes[py_class] = (None, py_class)

    out = {}
    for key, (ts_class, py_class) in sorted(classes.items()):
        spec = {"ts": ts_class, "python": py_class}
        lacking = "python" if py_class is None else "ts" if ts_class is None else None
        if lacking:
            spec["why"] = {lacking: reason(f"class:{key}", lacking, existing_why(manifest, key, None, None, lacking))}
            out[key] = spec
            continue
        members = []
        for ts_member, py_member in pair_members(ts_class, ts_surface[ts_class], py_surface[py_class]):
            entry = {"ts": ts_member, "python": py_member}
            if ts_member is None or py_member is None:
                side = "python" if py_member is None else "ts"
                name = ts_member or py_member
                entry["why"] = {side: reason(f"op:{key}.{name}", side, existing_why(manifest, key, ts_member, py_member, side))}
            members.append(entry)
        spec["members"] = members
        out[key] = spec

    print(
        json.dumps(
            {
                "_doc": (
                    "The ORM manifest: every TypeScript (js/) and Python (crates/alizarin-python/python/alizarin) "
                    "ORM class and public member, paired; anything one side lacks is null with a `why`: "
                    "'ecosystem: ...' by design, 'gap: ...' to fix. tests/ormParity.test.ts and "
                    "crates/alizarin-python/tests/test_orm_parity.py check each side has exactly what is listed. "
                    "Rebuild with scripts/guards/orm_manifest.py; reasons and renames are rules there."
                ),
                "classes": out,
            },
            indent=2,
            ensure_ascii=False,
        )
    )


if __name__ == "__main__":
    main()
