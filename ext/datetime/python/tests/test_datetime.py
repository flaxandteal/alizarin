"""
datetime's handlers through alizarin, from an installed wheel: importing
alizarin_datetime registers both, tree to tiles stores a value as ticks on its
node's scale, its display is the canonical ISO 8601 duration on that scale,
and a node's scale is fixed once set. The shared cross-binding cases are
crates/alizarin-python/tests/test_datetime.py, on tests/data/datetime/fixture.json.
"""

import json

import pytest

import alizarin
import alizarin_datetime  # noqa: F401  (registers its handlers)

EX = "http://example.org/"
RESOURCE_ID = "d0c00000-0000-4000-8000-0000000000dd"
LENGTH_CONFIG = {"unit": "day", "precision": 2}


def add_node(alias, datatype, config):
    return {"AddNode": {
        "parent_alias": "voyage", "alias": alias, "name": alias, "cardinality": "1",
        "datatype": datatype, "ontology_class": f"{EX}{alias}",
        "parent_property": f"{EX}has_{alias}", "options": {}, "config": config,
    }}


@pytest.fixture(scope="module")
def graph():
    # Built here rather than read from the repo's tests/data: CI runs these
    # tests from a copy outside the source tree.
    graph = json.loads(alizarin.apply_mutations_create(json.dumps({
        "mutations": [
            {"CreateGraph": {"name": "Voyage", "is_resource": True, "root_alias": "voyage",
                             "root_ontology_class": f"{EX}Voyage"}},
            add_node("length", "duration", LENGTH_CONFIG),
            add_node("landfall", "relative-time", {"unit": "day", "epochDefault": "departure"}),
        ],
        "options": {"autocreate_card": True, "autocreate_widget": False},
    }), graph=None))
    alizarin.register_graph(json.dumps(graph))
    return graph


def values(graph, tree):
    tree = json.dumps({"resourceinstanceid": RESOURCE_ID, **tree})
    result = alizarin.tree_to_tiles(tree, graph["graphid"], strict=True)
    tiles = result["business_data"]["resources"][0]["tiles"]
    by_id = {node["nodeid"]: node["alias"] for node in graph["nodes"]}
    return {by_id[k]: v for tile in tiles for k, v in tile["data"].items()}


def test_importing_registers_both_handlers():
    assert alizarin.has_extension_handler("duration")
    assert alizarin.has_extension_handler("relative-time")


def test_a_value_is_stored_as_ticks_on_its_nodes_scale(graph):
    stored = values(graph, {"length": "P8DT6H", "landfall": "P7D"})
    assert stored == {"length": {"ticks": 825}, "landfall": {"ticks": 7}}


def test_display_is_the_iso_duration_on_the_nodes_scale():
    shown = alizarin.extension_render_display(
        "duration", json.dumps({"ticks": 36}), "en", json.dumps(LENGTH_CONFIG))
    assert shown == "PT8H38M24S"


def test_a_value_between_ticks_is_refused(graph):
    with pytest.raises(Exception, match="duration"):
        values(graph, {"length": "PT1M"})


def test_a_nodes_scale_is_fixed_once_set(graph):
    mutations = json.dumps({"mutations": [
        {"UpdateNode": {"node_id": "length", "config": {"precision": 3}, "options": {}}},
    ]})
    with pytest.raises(Exception, match="fixed once set"):
        alizarin.apply_mutations_create(mutations, graph=json.dumps(graph))
