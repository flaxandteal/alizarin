"""
linked-text's handler through alizarin, from an installed wheel: importing
alizarin_linked_text registers its handler and render Derive function, tree to
tiles coerces a value (checking its links against the node config's models),
and its display renders links as their labels. A layered graph's layers'
declarations of its render function run merged (their sources unioned) as a
layer is toggled on and off, and don't register if they disagree otherwise.
The full flow (rendering,
embeds, the value cache) is crates/alizarin-python/tests/test_linked_text.py,
on the shared fixture.
"""

import json

import pytest

import alizarin
import alizarin_linked_text  # noqa: F401  (registers its handler and Derive function)

EX = "http://example.org/"
PLACE = "91ace000-0000-4000-8000-000000000001"
RESOURCE_ID = "d0c00000-0000-4000-8000-0000000000cc"


@pytest.fixture(scope="module")
def graph_id():
    # Built here rather than read from the repo's tests/data: CI runs these
    # tests from a copy outside the source tree.
    graph = json.loads(alizarin.apply_mutations_create(json.dumps({
        "mutations": [
            {"CreateGraph": {"name": "Note", "is_resource": True, "root_alias": "note",
                             "root_ontology_class": f"{EX}Note"}},
            {"AddNode": {
                "parent_alias": "note", "alias": "text", "name": "Text",
                "cardinality": "1", "datatype": "linked-text",
                "ontology_class": f"{EX}Text", "parent_property": f"{EX}has_text",
                "options": {}, "config": {"models": {"place": PLACE}},
            }},
        ],
        "options": {"autocreate_card": True, "autocreate_widget": False},
    }), graph=None))
    alizarin.register_graph(json.dumps(graph))
    return graph["graphid"]


def convert(graph_id, text):
    tree = json.dumps({"resourceinstanceid": RESOURCE_ID, "text": text})
    result = alizarin.tree_to_tiles(tree, graph_id, strict=True)
    return result["business_data"]["resources"][0]["tiles"]


def test_importing_registers_the_handler_and_the_render_function():
    assert alizarin.has_extension_handler("linked-text")
    assert alizarin.has_derive_provider("linked-text")


def test_a_value_reads_through_the_orm_as_a_string(graph_id):
    import asyncio
    from alizarin.graph_manager import GraphManager
    from alizarin.view_models import CUSTOM_DATATYPES, StringViewModel, viewContext

    assert CUSTOM_DATATYPES["linked-text"] == "string"
    source = "Near [[place/derry|Derry]]"
    tree = json.dumps({"resourceinstanceid": RESOURCE_ID, "text": source})
    [resource] = alizarin.tree_to_tiles(tree, graph_id, strict=True)["business_data"]["resources"]

    async def read():
        gm = GraphManager(default_allow_all_nodegroups=True)
        gm.register_graph(json.loads(alizarin.get_graph_json(graph_id)))
        gm.register_resource(resource)
        viewContext.graphManager = gm
        try:
            return await (await gm.getResource(RESOURCE_ID, lazy=False)).text
        finally:
            viewContext.graphManager = None

    text = asyncio.run(read())
    assert isinstance(text, StringViewModel)
    assert str(text) == source


def test_a_value_is_stored_as_its_source_text(graph_id):
    [tile] = convert(graph_id, "Near [[place/derry|Derry]]")
    [value] = tile["data"].values()
    assert value == {"en": {"value": "Near [[place/derry|Derry]]", "direction": "ltr"}}


def test_display_shows_links_as_labels():
    value = json.dumps({"en": {"value": "Near [[place/derry|Derry]] in {{#.year}}", "direction": "ltr"}})
    assert alizarin.extension_render_display("linked-text", value, "en") == "Near Derry in {{#.year}}"


def test_a_link_needs_a_model_the_config_maps(graph_id):
    # A bare name is no link: kept as written, no error.
    convert(graph_id, "[[Derry]] or [[Derry|the city]]")
    with pytest.raises(Exception, match="no model 'person'"):
        convert(graph_id, "[[person/ann]]")


COMPUTE_TILES = "60000000-0000-0000-0000-000000000002"


def _layers():
    """A base graph whose `text` renders into `text_rendered`, and an overlay
    declaring that render function again with `title` as a source too (its
    text embedding the title), as a layer adding a field would."""
    def node(parent, alias, datatype, options=None):
        return {"AddNode": {
            "parent_alias": parent, "alias": alias, "name": alias, "cardinality": "1",
            "datatype": datatype, "ontology_class": f"{EX}{alias}",
            "parent_property": f"{EX}has_{alias}", "options": options or {},
        }}

    base = json.loads(alizarin.apply_mutations_create(json.dumps({
        "mutations": [
            {"CreateGraph": {"name": "Layered note", "is_resource": True, "root_alias": "note",
                             "root_ontology_class": f"{EX}Note",
                             "graph_id": "d0c00000-0000-4000-8000-0000000000d1"}},
            node("note", "title", "string"),
            node("note", "text", "linked-text"),
            node("text", "text_rendered", "string", {"is_collector": True}),
        ],
        "options": {"autocreate_card": True, "autocreate_widget": False},
    }), graph=None))
    nodegroup = {n["alias"]: n["nodegroup_id"] for n in base["nodes"] if n.get("alias")}

    def declaring(graph, sources, **changes):
        graph["functions_x_graphs"] = [{
            "id": "fxg-text", "function_id": COMPUTE_TILES, "graph_id": graph["graphid"],
            "config": {
                "provider": "linked-text", "mode": "on_render",
                "nodegroup": nodegroup["text_rendered"],
                "sources": [nodegroup[s] for s in sources],
                "nodes": {"source": "text", "rendered": "text_rendered"},
                **changes,
            },
        }]
        return graph

    def overlay(**changes):
        layer = json.loads(json.dumps(base))
        layer["graphid"] = "d0c00000-0000-4000-8000-0000000000d2"
        return declaring(layer, ["title"], **changes)

    return declaring(base, ["text"]), overlay, nodegroup


def test_toggling_a_layer_runs_the_render_function_with_its_sources():
    from alizarin.instance_wrapper import RustResourceInstanceWrapperCore
    from alizarin.model_wrapper import ResourceModelWrapper

    base, overlay, nodegroup = _layers()

    def to_fetch():
        """What a lazy resource fetches before rendering the text."""
        model = ResourceModelWrapper.from_graph_id(base["graphid"], True)
        wrapper = RustResourceInstanceWrapperCore(model.model_id)
        wrapper.set_lazy(True)
        return set(wrapper.nodegroups_to_fetch(nodegroup["text_rendered"]))

    def register(*overlays):
        alizarin.register_layered_graph(json.dumps(base), json.dumps(list(overlays)))

    # On: every layer's sources, the base's and the overlay's.
    register(overlay())
    assert {nodegroup["text"], nodegroup["title"]} <= to_fetch()
    # Off: the base's own.
    register()
    fetched = to_fetch()
    assert nodegroup["text"] in fetched
    assert nodegroup["title"] not in fetched
    # On again.
    register(overlay())
    assert nodegroup["title"] in to_fetch()


def test_layers_whose_declarations_disagree_dont_register():
    base, overlay, _ = _layers()
    with pytest.raises(Exception, match="fxg-text.*differ in `mode`"):
        alizarin.register_layered_graph(json.dumps(base), json.dumps([overlay(mode="on_load")]))
