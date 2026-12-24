"""
clm's `reference` and filelist's `file-list` through the ORM, as
tests/dual-backend/extensions.test.ts checks on WASM and NAPI: importing each
extension registers its handler, then a resource's values are read, rendered
for display by core through the handlers, and an edit is coerced by the
handler before it is stored. Same fixture, same expected values.
"""

import json
import os

import pytest

import alizarin
import alizarin_clm  # noqa: F401  (registers the reference handler)
import alizarin_filelist  # noqa: F401  (registers the file-list handler)
from alizarin import GraphMutator
from alizarin.graph_manager import GraphManager
from alizarin.static_types import StaticGraph
from alizarin.view_models import viewContext

CRM = "http://www.cidoc-crm.org/cidoc-crm/"
RESOURCE_ID = "eeeeeeee-1111-2222-3333-444444444444"
LIST_ID = "2730d609-3a8d-49dc-bf51-6ac34e80294a"

# clm's fixture reference (ext/clm/js/tests/data).
REFERENCE = [{
    "labels": [{
        "id": "0ea39e2e-6663-467c-8707-ab492896d23e", "language_id": "en",
        "list_item_id": "6672d187-dfc3-4424-8c63-7a3b377b4159", "value": "Item 1>1",
        "valuetype_id": "prefLabel",
    }],
    "list_id": LIST_ID,
    "uri": "http://localhost:8000/plugins/controlled-list-manager/item/6672d187-dfc3-4424-8c63-7a3b377b4159",
}]
FILES = [
    {"name": "file1.pdf", "url": "/files/1", "file_id": "id-1", "type": "application/pdf"},
    {"name": "file2.jpg", "url": "/files/2", "file_id": "id-2", "type": "image/jpeg"},
]


@pytest.fixture
def record():
    """A record with a file-list and a reference node, and a value in each."""
    yield _record(REFERENCE)
    viewContext.graphManager = None


@pytest.fixture
def marker_record():
    """The record, its reference still an unresolved label marker."""
    yield _record([LABEL_MARKER])
    viewContext.graphManager = None


# A reference value not yet resolved against its list: what a tree carries
# when the concept wasn't in the RDM cache at conversion.
LABEL_MARKER = {"__needs_rdm_label_lookup": True, "label": "Bowl", "controlledList": LIST_ID}


def _record(kind):
    path = os.path.join(os.path.dirname(__file__), "../../../tests/data/models/Group.json")
    with open(path) as f:
        base = StaticGraph.from_dict(json.load(f)["graph"][0])
    mutator = GraphMutator(base)
    # Added as strings, then given their datatypes, as the JS test must.
    mutator._add_node(None, "attachments", "Attachments", "1", "string",
                      f"{CRM}E31_Document", f"{CRM}P70i_is_documented_in", None, None, None)
    mutator._add_node(None, "kind", "Kind", "1", "string",
                      f"{CRM}E55_Type", f"{CRM}P2_has_type", None, None, None)
    graph = mutator.apply().to_dict()
    nodes = {n["alias"]: n for n in graph["nodes"] if n.get("alias")}
    nodes["attachments"]["datatype"] = "file-list"
    nodes["kind"]["datatype"] = "reference"
    nodes["kind"]["config"] = {"controlledList": LIST_ID, "multiValue": True}

    def tile(alias, value):
        return {
            "tileid": f"{alias}-tile", "nodegroup_id": nodes[alias]["nodegroup_id"],
            "resourceinstance_id": RESOURCE_ID, "parenttile_id": None,
            "data": {nodes[alias]["nodeid"]: value}, "sortorder": 0, "provisionaledits": None,
        }

    gm = GraphManager(default_allow_all_nodegroups=True)
    gm.register_graph(graph)
    gm.register_resource({
        "resourceinstance": {"resourceinstanceid": RESOURCE_ID, "graph_id": graph["graphid"], "name": "Record"},
        "tiles": [tile("attachments", FILES), tile("kind", kind)],
    })
    viewContext.graphManager = gm
    return gm, graph


def test_a_reference_label_becomes_arches_reference_from_a_csv_and_from_a_tree(record):
    # As tests/dual-backend/extensions.test.ts's, on WASM and NAPI: the list in
    # the global RDM cache, which clm's handler resolves its markers against.
    _, graph = record
    item = REFERENCE[0]["labels"][0]
    alizarin.clear_global_rdm_cache()
    alizarin.add_collection_to_global_rdm_cache({
        "id": LIST_ID, "name": "List",
        "concepts": [{"id": item["list_item_id"], "prefLabels": {"en": {"id": item["id"], "value": item["value"]}}}],
    })
    try:
        kind = next(n for n in graph["nodes"] if n.get("alias") == "kind")["nodeid"]

        def references(resource):
            return next(t["data"][kind] for t in resource["tiles"] if kind in t["data"])

        def as_expected(value):
            assert len(value) == 1 and value[0]["list_id"] == LIST_ID
            assert [(lab["list_item_id"], lab["value"]) for lab in value[0]["labels"]] == [
                (item["list_item_id"], item["value"])
            ]

        from_csv = json.loads(alizarin.build_resources_from_business_csv(
            f"ResourceID,kind\nr1,{item['value']}\n", json.dumps(graph), "[]", "en", True,
        ))
        as_expected(references(from_csv["business_data"]["resources"][0]))

        graph_id = alizarin.register_graph(json.dumps(graph))
        from_tree = alizarin.tree_to_tiles(
            json.dumps({"kind": [item["value"]]}), graph_id, RESOURCE_ID, strict=True,
        )
        as_expected(references(from_tree["business_data"]["resources"][0]))

        # A bare list item id resolves in the node's collection, given its
        # config; without one it can't know where to look (G-15)
        bare = json.dumps([item["list_item_id"]])
        config = json.dumps(next(n for n in graph["nodes"] if n.get("alias") == "kind")["config"])
        as_expected(alizarin.extension_resolve_markers("reference", bare, "en", config))
        assert alizarin.extension_resolve_markers("reference", bare, "en") == [item["list_item_id"]]
    finally:
        alizarin.clear_global_rdm_cache()


def test_clms_own_mutation_is_held_to_the_target_check(record):
    # Pointing a reference node at another list with clm's mutation, across
    # the C ABI: the mutator checks the list as it checks a concept node's,
    # through clm's collection_id (Rós Madair's realign hand-off, item 4)
    _, graph = record
    alizarin.clear_global_rdm_cache()
    alizarin.add_collection_to_global_rdm_cache({"id": LIST_ID, "name": "List", "concepts": []})

    def change(list_id, strict):
        return alizarin.apply_mutations_with_extensions(json.dumps(graph), json.dumps({
            "mutations": [{"Extension": {
                "name": "clm.reference_change_collection",
                "params": {"node_id": "kind", "collection_id": list_id},
            }}],
            "options": {"strict_ontology": strict},
        }))

    try:
        assert change(LIST_ID, True)
        assert change("no-such-list", False)
        with pytest.raises(ValueError, match="no-such-list"):
            change("no-such-list", True)
    finally:
        alizarin.clear_global_rdm_cache()


def test_both_handlers_are_registered():
    assert alizarin.has_extension_handler("reference")
    assert alizarin.has_extension_handler("file-list")


def test_a_handler_is_reached_directly_through_the_extension_functions_on_every_binding():
    # As tests/dual-backend/extensions.test.ts's, on WASM and NAPI.
    reference = json.dumps(REFERENCE)
    assert alizarin.has_display_renderer("reference") is True
    assert alizarin.has_display_renderer("no-such-datatype") is False
    assert alizarin.extension_render_display("reference", reference, "en") == "Item 1>1"
    # An id nothing resolves shows as the id, as in clm's in-process handler (G-15)
    unresolved = json.dumps([{"uuid": "550e8400-e29b-41d4-a716-446655440000", "__needs_rdm_lookup": True}])
    assert alizarin.extension_render_display("reference", unresolved, "en") == "550e8400-e29b-41d4-a716-446655440000"
    assert alizarin.extension_render_display("no-such-datatype", reference, "en") is None
    assert alizarin.extension_coerce("no-such-datatype", '"x"', None) is None
    with pytest.raises(ValueError, match="Pre-formed reference objects are not valid input"):
        alizarin.extension_coerce("reference", json.dumps(REFERENCE[0]), None)
    # Nothing to resolve: the tile data comes back as it went in.
    assert alizarin.extension_resolve_markers("reference", reference, "en") == REFERENCE
    assert alizarin.unregister_extension_handler("no-such-datatype") is False


def test_unregistering_a_handler_removes_it_until_registered_again():
    from alizarin_clm import _register_rust_handler

    assert alizarin.unregister_extension_handler("reference") is True
    try:
        assert not alizarin.has_extension_handler("reference")
        assert alizarin.extension_render_display("reference", json.dumps(REFERENCE), "en") is None
    finally:
        assert _register_rust_handler()
    assert alizarin.extension_render_display("reference", json.dumps(REFERENCE), "en") == "Item 1>1"


REGISTRATIONS = os.path.join(
    os.path.dirname(__file__), "../../../tests/data/extension-registrations.json"
)
with open(REGISTRATIONS) as f:
    # Every extension with handlers (scripts/guards/extension_matrix.py checks
    # this against ext/).
    EXTENSIONS = [name for name in json.load(f) if not name.startswith("_")]


@pytest.mark.parametrize("extension", EXTENSIONS)
def test_importing_an_extension_registers_what_it_does_on_every_binding(extension):
    # The same fixture tests/dual-backend/extensions.test.ts reads on WASM and NAPI.
    import importlib

    importlib.import_module(f"alizarin_{extension.replace('-', '_')}")
    with open(REGISTRATIONS) as f:
        expected = json.load(f)[extension]
    handlers = alizarin.get_registered_extension_handlers()
    mutations = alizarin.get_registered_extension_mutations()
    assert [h for h in expected["handlers"] if h not in handlers] == []
    assert [m for m in expected["mutations"] if m not in mutations] == []
    assert [d for d in expected["derive"] if not alizarin.has_derive_provider(d)] == []
    # What its handlers declare, which core applies as each registers.
    assert [d for d in expected["lists"] if not alizarin.is_list_datatype(d)] == []
    assert {d: alizarin.get_widget_for_datatype(d) for d in expected["widgets"]} == expected["widgets"]


def test_a_list_datatypes_value_converts_tiles_to_tree_and_back_as_one_value():
    # As tests/dual-backend/extensions.test.ts: several references, or files,
    # are one tile value (as arches-controlled-lists and Arches store them).
    import copy

    second = copy.deepcopy(REFERENCE[0])
    second["labels"][0]["list_item_id"] = "7772d187-dfc3-4424-8c63-7a3b377b4159"
    second["labels"][0]["value"] = "Item 1>2"
    gm, graph = _record([REFERENCE[0], second])
    try:
        resource = gm.registry.get_full(RESOURCE_ID)
        tree = alizarin.tiles_to_tree(json.dumps(resource))
        # References go in as clm takes them (list item ids; its handler
        # refuses pre-formed reference objects as input).
        tree["kind"] = [r["labels"][0]["list_item_id"] for r in (REFERENCE[0], second)]
        result = alizarin.tree_to_tiles(json.dumps(tree), graph["graphid"], RESOURCE_ID)
        tiles = result["business_data"]["resources"][0]["tiles"]
        nodes = {n["alias"]: n for n in graph["nodes"] if n.get("alias")}

        def values_of(alias):
            node_id = nodes[alias]["nodeid"]
            return [t["data"][node_id] for t in tiles if node_id in t["data"]]

        assert [len(v) for v in values_of("kind")] == [2]
        assert [len(v) for v in values_of("attachments")] == [2]
    finally:
        viewContext.graphManager = None


@pytest.mark.asyncio
async def test_values_read_through_the_orm(record):
    gm, _ = record
    asset = await gm.getResource(RESOURCE_ID, lazy=False)
    assert len(await asset.attachments) == 2
    # Item by item: how a list view model stringifies differs per binding
    # (PARITY-RESEARCH.md, G-6).
    assert [str(v) for v in await asset.kind] == ["Item 1>1"]


@pytest.mark.asyncio
async def test_core_renders_both_for_display_through_their_handlers(record):
    gm, graph = record
    asset = await gm.getResource(RESOURCE_ID, lazy=False)
    # The graph's node configs, as the JS ORM passes its node config manager.
    ncm = alizarin._alizarin_rust.RustNodeConfigManager()
    ncm.load_graph_json(json.dumps(graph))
    display = asset._i._rust_core.to_display_json(ncm, "en")
    # A multi-value reference displays as a list (clm's display_as_list).
    assert {k: display[k] for k in ("attachments", "kind")} == {
        "attachments": "file1.pdf, file2.jpg",
        "kind": ["Item 1>1"],
    }


@pytest.mark.asyncio
async def test_an_unresolved_reference_displays_as_on_every_binding(marker_record):
    # clm renders an unresolved label marker by its label, as on WASM and
    # NAPI (tests/dual-backend/extensions.test.ts).
    gm, graph = marker_record
    asset = await gm.getResource(RESOURCE_ID, lazy=False)
    ncm = alizarin._alizarin_rust.RustNodeConfigManager()
    ncm.load_graph_json(json.dumps(graph))
    display = asset._i._rust_core.to_display_json(ncm, "en")
    assert display["kind"] == ["Bowl"]


@pytest.mark.asyncio
async def test_an_edit_is_coerced_by_the_handler_before_it_is_stored(record):
    gm, _ = record
    asset = await gm.getResource(RESOURCE_ID, lazy=False)
    asset.attachments = [FILES[1]]
    delta = asset.commit()
    assert [list(t["data"].values())[0] for t in delta["upserted"]] == [[{
        "accepted": False, "content": None, "file_id": "id-2", "index": 0, "last_modified": None,
        "name": "file2.jpg", "path": None, "renderer": None, "selected": False, "size": None,
        "status": None, "type": "image/jpeg", "url": "/files/2",
    }]]


def test_a_realignment_rewrites_the_references_a_list_change_touches_through_clm(record):
    # A reference keeps a copy of its item's labels, so relabelling the item
    # needs RefreshLabels, and deleting it a Map or Drop; clm's
    # rewrite_concepts does the rewrite, as on WASM and NAPI
    # (tests/dual-backend/extensions.test.ts).
    from alizarin.alizarin import apply_tile_transform, plan_realignment

    _, graph = record
    label = REFERENCE[0]["labels"][0]
    item, other = label["list_item_id"], "6672d187-dfc3-4424-8c63-7a3b377b4160"

    def concept(id, value_id, text):
        return {"id": id, "uri": f"http://example.org/item/{id}",
                "prefLabels": {"en": {"id": value_id, "value": text}}}

    collections = json.dumps([{"id": LIST_ID, "name": "Kinds", "concepts": [
        concept(item, label["id"], "Item 1>1"),
        concept(other, "0ea39e2e-6663-467c-8707-ab492896d240", "Item 2"),
    ]}])
    kind = next(n for n in graph["nodes"] if n.get("alias") == "kind")

    def plan(mutation, data):
        request = {"steps": [{"Collection": {"mutation": mutation, "data": data}}]}
        return plan_realignment(json.dumps({"graph": [graph]}), json.dumps(request),
                                collections_json=collections)

    resource = json.dumps({
        "resourceinstance": {
            "descriptors": {"name": "Record", "description": "", "map_popup": "", "slug": "record"},
            "graph_id": graph["graphid"], "legacyid": None, "name": "Record",
            "resourceinstanceid": RESOURCE_ID,
        },
        "tiles": [{
            "tileid": "kind-tile", "nodegroup_id": kind["nodegroup_id"], "resourceinstance_id": RESOURCE_ID,
            "parenttile_id": None, "data": {kind["nodeid"]: REFERENCE}, "sortorder": 0,
            "provisionaledits": None,
        }],
    })

    def apply(planned):
        out = apply_tile_transform(resource, json.dumps(planned["transform"]))
        return out["resource"]["tiles"][0]["data"][kind["nodeid"]], out["report"]["rules"][0]

    relabel = {"RelabelConcept": {"collection": LIST_ID, "concept": item, "labels": {"en": "Item one"}}}
    with pytest.raises(Exception, match="RefreshLabels"):
        plan(relabel, None)
    relabelled, refreshed = apply(plan(relabel, {"RefreshLabels": {}}))
    assert [(l["id"], l["value"]) for l in relabelled[0]["labels"]] == [(label["id"], "Item one")]
    assert refreshed["values_rewritten"] == 1

    remove = {"DeleteConcept": {"collection": LIST_ID, "concept": item}}
    with pytest.raises(Exception, match="Map or Drop"):
        plan(remove, None)
    mapped, _ = apply(plan(remove, {"Map": {"to": other}}))
    assert [(r["labels"][0]["list_item_id"], r["labels"][0]["value"], r["list_id"]) for r in mapped] == [
        (other, "Item 2", LIST_ID)
    ]
    dropped, report = apply(plan(remove, {"Drop": {}}))
    assert dropped is None
    assert report["values_dropped"] == 1
