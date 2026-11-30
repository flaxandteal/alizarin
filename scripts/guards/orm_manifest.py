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
CLASS_RENAMES = {"TSWkrm": "WKRM"}

# The same member, named differently: (TS class, TS member) -> Python member.
MEMBER_RENAMES = {
    ("GraphManager", "defaultAllow"): "default_allow_all_nodegroups",
    ("NodeConfigManager", "clear"): "clear_cache",
    ("PseudoValue", "fromWasm"): "from_rust",
    ("ResourceInstanceWrapper", "cache"): "value_cache",
    ("StaticDomainValue", "forJson"): "to_dict",
    ("StaticValue", "toJSON"): "to_dict",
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
    "ecosystem: TS calls its backend wrapper (`wasmWrapper`) for this; Python's is private (`_rust_core`), "
    "so the ORM wraps the call"
)
ECO_FROM_DICT = "ecosystem: Python's dataclass from a dict; TS builds from the backend's object"
ECO_PRUNE = "ecosystem: TS's tile-pruning flag; Python's core loads only the tiles the model permits"
GAP_CARDS = "gap: card-hierarchy traversal (traversal_mode='card', card_view_model.py) is Python's alone"
GAP_RENDERERS = "gap: TS's text renderers (js/renderers.ts) have no Python counterpart"
GAP_NO_PROXY_METHOD = (
    "gap: TS's has none (its Proxy would read the name as a child); Python's has it"
)

# Reasons for one-sided items: ("class:<TS or Python name>" or
# "op:<class>.<member>", fnmatch) -> {side lacking it: reason}.
REASONS = [
    # Classes TS has alone.
    ("class:ArchesClient*", {"python": ECO_CLIENT}),
    ("class:GraphResult", {"python": ECO_CLIENT}),
    ("class:StaticStore", {"python": ECO_STORE_TS}),
    ("class:*Renderer", {"python": GAP_RENDERERS}),
    ("class:Cleanable", {"python": GAP_RENDERERS}),
    ("class:CardComponent", {"python": "gap: TS's card components (js/cards.ts) have no Python counterpart"}),
    ("class:Widget", {"python": "gap: TS's card components (js/cards.ts) have no Python counterpart"}),
    ("class:CollectionMutator", {"python": "gap: TS's collection editor (js/collectionMutator.ts); Python edits "
                                           "collections on core's RustRdmCollection"}),
    ("class:ConfigurationOptions", {"python": "gap: TS's GraphManager options class; no Python counterpart"}),
    ("class:GraphLoadingValidator", {"python": "ecosystem: TS's validation entry point (alizarin/validation, "
                                               "JSON Schema with ajv)"}),
    ("class:PseudoUnavailable", {"python": "gap: TS's placeholder for a value that can't be read; no Python "
                                           "counterpart"}),
    ("class:Span*", {"python": ECO_TRACING}),
    ("class:Tracer*", {"python": ECO_TRACING}),
    ("class:SummaryExporter", {"python": ECO_TRACING}),
    # Classes Python has alone.
    ("class:Card*ViewModel", {"ts": GAP_CARDS}),
    ("class:RootCardViewModel", {"ts": GAP_CARDS}),
    ("class:ConditionalPermission", {"ts": "ecosystem: a type in TS (js/interfaces.ts), a TypedDict in Python"}),
    ("class:I*", {"ts": ECO_PROTOCOL}),
    ("class:CoreCollection", {"ts": "ecosystem: Python's view of a collection in core's global RDM cache; TS's "
                                    "StaticCollection reads that cache itself"}),
    ("class:EditableList", {"ts": "ecosystem: Python's editable list of a child's values (append, del, ...); "
                                  "TS's PseudoList edits with push and splice"}),
    ("class:ResourceInstanceWrapperCore", {"ts": "gap: a Python helper beside ResourceInstanceWrapper; no TS "
                                                 "counterpart"}),
    ("class:Static*", {"ts": ECO_STATIC}),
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
    ("op:GraphManager.get", {"python": "gap: a model wrapper by model class name; Python's GraphManager looks "
                                       "models up by graph id (load_graph)"}),
    ("op:GraphManager.getGraph", {"python": "gap: a loaded graph by id; no Python counterpart"}),
    ("op:GraphManager.graphs", {"python": "gap: TS's loaded models by graph id, public; Python's are private"}),
    ("op:GraphManager.wkrms", {"python": "gap: TS's models' metadata by graph id, public; Python's are private"}),
    ("op:*.getPruneTiles", {"python": ECO_PRUNE}),
    ("op:*.pruneTiles", {"python": ECO_PRUNE}),
    # NodeConfigManager: TS's fills the backend's manager per graph.
    ("op:NodeConfigManager.hasGraph", {"python": "ecosystem: TS loads each graph's configs into the backend's "
                                                 "manager; Python's builds a node's config from the node"}),
    ("op:NodeConfigManager.loadFromGraph", {"python": "ecosystem: TS loads each graph's configs into the "
                                                      "backend's manager; Python's builds a node's config from "
                                                      "the node"}),
    ("op:NodeConfigManager.wasmManager", {"python": "ecosystem: TS's backend manager, which toDisplayJson takes; "
                                                    "Python builds core's per call"}),
    ("op:NodeConfigManager.cache", {"ts": "ecosystem: TS's cache is private"}),
    # PseudoList and PseudoValue.
    ("op:PseudoList.push", {"python": "ecosystem: Python's list protocol on EditableList (append, extend), "
                                      "recording the same edits (A-2)"}),
    ("op:PseudoList.splice", {"python": "ecosystem: Python's list protocol on EditableList (del, pop, remove), "
                                        "recording the same edits (A-2)"}),
    ("op:PseudoList.toString", {"python": "ecosystem: Python's list's own str()"}),
    ("op:PseudoList.flattened", {"python": "gap: a nested list's values, resolved and flattened; no Python "
                                           "counterpart"}),
    ("op:PseudoList.initialize", {"python": "ecosystem: TS sets a list's node and parent after constructing it; "
                                            "Python's constructor takes them"}),
    ("op:PseudoList.*", {"python": "ecosystem: TS keeps the list's node, parent and tile as fields; Python's "
                                   "reads them through core's list"}),
    ("op:PseudoList.alias", {"ts": "ecosystem: TS keeps the alias private (__alias)"}),
    ("op:PseudoList.from_rust", {"ts": "ecosystem: TS builds its list from the backend's in its constructor"}),
    ("op:PseudoList.matching_entries", {"ts": "gap: core's matching_entries, on every binding's list, is "
                                              "wrapped by Python's ORM list only"}),
    ("op:PseudoValue.updateValue", {"python": "ecosystem: TS's loader behind getValue, which Python's get_value "
                                              "does itself (A-2)"}),
    ("op:PseudoValue.accessed", {"python": "gap: runtime state from core's snapshot; Python's ORM value lacks it "
                                           "(the native value has it, to_snapshot)"}),
    ("op:PseudoValue.valueLoaded", {"python": "gap: runtime state from core's snapshot; Python's ORM value lacks "
                                              "it (the native value has it, to_snapshot)"}),
    ("op:PseudoValue.nodeid", {"python": "gap: a shortcut for node.nodeid; Python reads node.nodeid"}),
    ("op:PseudoValue.originalTile", {"python": "gap: the tile as constructed; no Python counterpart"}),
    ("op:PseudoValue.parent", {"python": "gap: the resource view model holding the value; Python's is private "
                                         "(_parent_wkri)"}),
    ("op:PseudoValue.is_collector", {"ts": "gap: a shortcut for node.is_collector; TS reads node.is_collector"}),
    # ReferenceDataManager.
    ("op:ReferenceDataManager.archesClient", {"python": ECO_CLIENT}),
    ("op:ReferenceDataManager.collections", {"python": "gap: TS's loaded collections, public; no Python "
                                                       "counterpart"}),
    ("op:ReferenceDataManager.clearCollection", {"python": "gap: drop a loaded collection; no Python "
                                                           "counterpart"}),
    # The resource view model and its wrapper.
    ("op:ResourceInstanceViewModel.$", {"python": "ecosystem: TS's instance wrapper is `$`; Python's is `_i`"}),
    ("op:ResourceInstanceViewModel.describeField*", {"ts": GAP_NO_PROXY_METHOD}),
    ("op:ResourceInstanceWrapper.keys", {"python": "gap: can't work in TS (the root's Proxy reads `keys` as a "
                                                   "child); to fix or remove there (A-2)"}),
    ("op:ResourceInstanceWrapper.values", {"python": "gap: can't work in TS (the root's Proxy reads `values` as "
                                                     "a child); to fix or remove there (A-2)"}),
    ("op:ResourceInstanceWrapper.entries", {"python": "gap: can't work in TS (the root's Proxy reads `entries` "
                                                      "as a child); to fix or remove there (A-2)"}),
    ("op:ResourceInstanceWrapper.*OrmAttribute", {"python": "ecosystem: Python's view model's __getattr__ and "
                                                            "__setattr__ (A-2)"}),
    ("op:ResourceInstanceWrapper.metadata", {"python": "gap: TS keeps the resource's metadata; Python doesn't"}),
    ("op:ResourceInstanceWrapper.scopes", {"python": "gap: TS keeps the resource's scopes; Python doesn't"}),
    ("op:ResourceInstanceWrapper.wasmWrapper", {"python": "ecosystem: TS's backend wrapper; Python's is private "
                                                          "(_rust_core)"}),
    ("op:ResourceInstanceWrapper.clear_caches", {"ts": "ecosystem: Python's own wrapped-object and JSON caches; "
                                                       "TS clears its own in release"}),
    ("op:ResourceInstanceWrapper.graph_id", {"ts": "ecosystem: TS reads it from its backend wrapper"}),
    ("op:ResourceInstanceWrapper.resource_id", {"ts": "ecosystem: TS reads it from its backend wrapper"}),
    ("op:ResourceInstanceWrapper.is_lazy", {"ts": ECO_BACKEND}),
    ("op:ResourceInstanceWrapper.set_tile_loader", {"ts": ECO_BACKEND}),
    ("op:ResourceInstanceWrapper.semantic_child", {"ts": ECO_BACKEND}),
    ("op:ResourceInstanceWrapper.to_display_json", {"ts": ECO_BACKEND}),
    ("op:ResourceInstanceWrapper.traversal_mode", {"ts": GAP_CARDS}),
    ("op:ResourceInstanceWrapper.use_registry", {"ts": "ecosystem: Python's store is core's registry, which a "
                                                       "wrapper reads in place (A-3)"}),
    # The model wrapper.
    ("op:ResourceModelWrapper.staticStore", {"python": ECO_STORE_TS}),
    ("op:ResourceModelWrapper.iterAll*", {"python": "ecosystem: TS's async generators behind all and "
                                                    "allSummaries; Python's return lists"}),
    ("op:ResourceModelWrapper.*Generator", {"python": "ecosystem: TS's async generators behind all and "
                                                      "allSummaries; Python's return lists"}),
    ("op:ResourceModelWrapper.nodesByAlias", {"python": "ecosystem: Python's is get_node_objects_by_alias()"}),
    ("op:ResourceModelWrapper.getGraphId", {"python": "gap: a shortcut; Python reads graph.graphid"}),
    ("op:ResourceModelWrapper.viewModelClass", {"python": "ecosystem: TS's per-model view model class, which "
                                                          "makeInstance builds; Python's is "
                                                          "ResourceInstanceViewModel"}),
    ("op:ResourceModelWrapper.create_pseudo_value", {"ts": "gap: TS makes pseudo values inside its instance "
                                                           "wrapper; no model-level counterpart"}),
    ("op:ResourceModelWrapper.export_graph", {"ts": "gap: the model's graph as pruned; TS reads `graph`"}),
    ("op:ResourceModelWrapper.from_graph_id", {"ts": "ecosystem: Python's constructor from a registered graph; "
                                                     "TS's model wrappers come from GraphManager.get"}),
    # View models.
    ("op:BooleanViewModel.__str__", {"ts": "ecosystem: TS's BooleanViewModel is a Boolean, whose own toString it "
                                           "keeps"}),
    ("op:SemanticViewModel.*", {"ts": GAP_NO_PROXY_METHOD}),
    # The model's metadata.
    ("op:TSWkrm.from_meta", {"ts": "ecosystem: Python's constructor from a StaticGraphMeta; TS's constructor "
                                   "takes one"}),
    ("op:TSWkrm.*", {"ts": "ecosystem: Python's shortcut into the model's graph meta; TS reads wkrm.meta"}),
    # Static types.
    ("op:StaticCollection.ensureInCache", {"python": "ecosystem: TS puts its collection into core's cache on "
                                                     "demand; Python's CoreCollection reads it there"}),
    ("op:StaticCollection.getParent*", {"python": "gap: concept hierarchy on TS's collection; Python's is core's "
                                                  "(RustRdmCache.get_parent_id)"}),
    ("op:StaticCollection.getAncestors", {"python": "gap: concept hierarchy on TS's collection; Python's is "
                                                    "core's (RustRdmCache.get_parent_id)"}),
    ("op:StaticCollection.*", {"python": "gap: a SKOS field TS's collection carries and Python's doesn't"}),
    ("op:StaticNodeConfigBoolean.getLabel", {"python": "gap: a boolean's label in a language; no Python "
                                                       "counterpart"}),
    ("op:Static*.from_dict", {"ts": ECO_FROM_DICT}),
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
    pairs, used = [], set()
    for name in ts_members:
        candidates = [MEMBER_RENAMES.get((ts_class, name)), name, snake(name), "__str__" if name == "toString" else None]
        match = next((c for c in candidates if c and c in python and c not in used), None)
        if match:
            used.add(match)
        pairs.append((name, match))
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
