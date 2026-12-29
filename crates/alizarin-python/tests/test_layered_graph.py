"""
A graph registered in layers (GraphManager.register_layered_graph): a base and
an overlay under the base's id, read through one model with every layer's
nodes and node configs, and re-registered to toggle the overlay. As
tests/dual-backend/layeredGraph.test.ts (WASM and NAPI) and core's
crates/alizarin-core/tests/layered_registration_test.rs.
"""

import json

import pytest

import alizarin
from alizarin.graph_manager import GraphManager
from alizarin.model_wrapper import ResourceModelWrapper
from alizarin.view_models import viewContext

GRAPH_ID = "c0f10000-0000-4000-8000-0000000000aa"
RESOURCE_ID = "c0f10000-0000-4000-8000-0000000000bb"


def model(with_layer):
    """The model as core's mutations build it: `recipe` -> `title`, and with
    the layer, `timed` (a boolean) too."""
    mutations = [
        {"CreateGraph": {"name": "Layered Recipe", "is_resource": True, "root_alias": "recipe",
                         "root_ontology_class": "http://example.org/Recipe", "graph_id": GRAPH_ID}},
        {"AddNode": {"parent_alias": "recipe", "alias": "title", "name": "Title", "cardinality": "1",
                     "datatype": "string", "ontology_class": "http://example.org/Title",
                     "parent_property": "http://example.org/has_title", "options": {}}},
    ]
    if with_layer:
        mutations.append(
            {"AddNode": {"parent_alias": "recipe", "alias": "timed", "name": "Timed", "cardinality": "1",
                         "datatype": "boolean", "ontology_class": "http://example.org/Timed",
                         "parent_property": "http://example.org/is_timed", "options": {},
                         "config": {"trueLabel": {"en": "timed"}, "falseLabel": {"en": "untimed"}}}},
        )
    return json.loads(alizarin.apply_mutations_create(json.dumps({
        "mutations": mutations, "options": {"autocreate_card": True, "autocreate_widget": False},
    }), graph=None))


def layers():
    """The base, and an overlay holding only what the layer adds (its root
    aside, which every graph has)."""
    base = model(False)
    full = model(True)
    timed = next(n for n in full["nodes"] if n["alias"] == "timed")
    title = next(n for n in full["nodes"] if n["alias"] == "title")
    overlay = {
        **full,
        "nodes": [n for n in full["nodes"] if n["nodeid"] in (full["root"]["nodeid"], timed["nodeid"])],
        "edges": [e for e in full["edges"] if e["rangenode_id"] == timed["nodeid"]],
        "nodegroups": [g for g in full["nodegroups"] if g["nodegroupid"] == timed["nodegroup_id"]],
        "cards": [c for c in full.get("cards") or [] if c["nodegroup_id"] == timed["nodegroup_id"]],
        "cards_x_nodes_x_widgets": [
            c for c in full.get("cards_x_nodes_x_widgets") or [] if c["node_id"] == timed["nodeid"]
        ],
    }
    return base, overlay, title, timed


def resource(title, timed):
    """A resource with a value in each layer's nodegroup."""
    def tile(tileid, node, value):
        return {
            "tileid": tileid, "nodegroup_id": node["nodegroup_id"], "parenttile_id": None,
            "resourceinstance_id": RESOURCE_ID, "sortorder": 0, "data": {node["nodeid"]: value},
        }

    return {
        "resourceinstance": {
            "resourceinstanceid": RESOURCE_ID, "graph_id": GRAPH_ID, "name": "Bread", "descriptors": {},
        },
        "tiles": [
            tile("c0f10000-0000-4000-8000-0000000000c1", title, {"en": {"value": "Bread", "direction": "ltr"}}),
            tile("c0f10000-0000-4000-8000-0000000000c2", timed, True),
        ],
    }


@pytest.fixture
def manager():
    gm = GraphManager(default_allow_all_nodegroups=True)
    viewContext.graphManager = gm
    try:
        yield gm
    finally:
        viewContext.graphManager = None


async def test_a_model_of_the_layers_reads_every_layers_nodes_and_values(manager):
    base, overlay, title, timed = layers()
    assert manager.register_layered_graph(base, [overlay]) == GRAPH_ID

    model = manager.load_graph(GRAPH_ID)
    assert model.wkrm.model_class_name == "LayeredRecipe"
    assert sorted(model.get_node_objects_by_alias()) == ["recipe", "timed", "title"]
    assert model.get_root_node().nodeid == base["root"]["nodeid"]
    # Metadata is the base's, counting the merged nodes.
    assert alizarin.get_graph_meta(GRAPH_ID)["nodes"] == 3

    manager.register_resource(resource(title, timed))
    asset = await manager.getResource(RESOURCE_ID, lazy=False)
    tree = (await asset.for_json(cascade=True))["root"]
    assert tree["title"] == {"en": {"value": "Bread", "direction": "ltr"}}
    assert tree["timed"] is True
    # The overlay's node configs, with the base's, label the boolean.
    display = await asset.for_display_json(cascade=True)
    assert display["root"] == {"title": "Bread", "timed": "timed"}


async def test_layers_configuring_a_node_differently_need_a_merge_unless_not_strict(manager):
    base, overlay, title, timed = layers()
    # A second overlay labelling the boolean otherwise: a boolean has no merge.
    rival = json.loads(json.dumps(overlay))
    next(n for n in rival["nodes"] if n["nodeid"] == timed["nodeid"])["config"] = {
        "trueLabel": {"en": "quick"}, "falseLabel": {"en": "slow"},
    }
    with pytest.raises(ValueError, match="node timed is configured differently.*has no merge"):
        manager.register_layered_graph(base, [overlay, rival])

    # Not strict: the topmost layer's config, and a warning saying so.
    manager.register_layered_graph(base, [overlay, rival], strict=False)
    warnings = alizarin.layered_graph_warnings(GRAPH_ID)
    assert len(warnings) == 1 and "topmost layer's config is used" in warnings[0]
    manager.register_resource(resource(title, timed))
    asset = await manager.getResource(RESOURCE_ID, lazy=False)
    assert (await asset.for_display_json(cascade=True))["root"]["timed"] == "quick"
    # Re-registered with one overlay: nothing set aside.
    manager.register_layered_graph(base, [overlay])
    assert alizarin.layered_graph_warnings(GRAPH_ID) == []


def test_a_layered_model_has_no_one_graph(manager):
    base, overlay, _, _ = layers()
    manager.register_layered_graph(base, [overlay])
    model = ResourceModelWrapper.from_graph_id(GRAPH_ID, True)
    with pytest.raises(ValueError, match="registered in layers"):
        model.graph
    with pytest.raises(ValueError, match="registered in layers"):
        alizarin.get_graph_json(GRAPH_ID)


def test_registering_again_toggles_the_layer_and_replaces_the_model(manager):
    base, overlay, _, _ = layers()
    manager.register_layered_graph(base, [overlay])
    layered = manager.load_graph(GRAPH_ID)
    assert "timed" in layered.get_node_objects_by_alias()

    # Every layer toggled off: the base alone, a plain graph again.
    manager.register_layered_graph(base, [])
    plain = manager.load_graph("Layered Recipe")
    assert plain is not layered
    assert "timed" not in plain.get_node_objects_by_alias()
    assert plain.graph.graphid == GRAPH_ID
    assert manager._graph_ids.count(GRAPH_ID) == 1


def test_registering_again_releases_the_replaced_model(manager):
    base, overlay, title, timed = layers()
    manager.register_layered_graph(base, [overlay])
    replaced = manager.load_graph(GRAPH_ID)
    count = alizarin.registered_model_count()
    # Layer switches: each registration replaces the last, its model loaded.
    for i in range(20):
        manager.register_layered_graph(base, [overlay] if i % 2 else [])
        manager.load_graph(GRAPH_ID)
    assert alizarin.registered_model_count() == count
    # A replaced model is released: releasing it again finds nothing.
    assert not alizarin.release_model(replaced.model_id)
    assert "timed" in manager.load_graph(GRAPH_ID).get_node_objects_by_alias()
