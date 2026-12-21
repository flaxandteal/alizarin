"""
linked-text's handler through alizarin, from an installed wheel: importing
alizarin_linked_text registers its handler and render Derive function, tree to
tiles coerces a value (checking its links against the node config's models),
and its display renders links as their labels. The full flow (rendering,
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


def test_a_value_is_stored_as_its_source_text(graph_id):
    [tile] = convert(graph_id, "Near [[place/derry|Derry]]")
    [value] = tile["data"].values()
    assert value == {"en": {"value": "Near [[place/derry|Derry]]", "direction": "ltr"}}


def test_display_shows_links_as_labels():
    value = json.dumps({"en": {"value": "Near [[place/derry|Derry]] in {{#.year}}", "direction": "ltr"}})
    assert alizarin.extension_render_display("linked-text", value, "en") == "Near Derry in {{#.year}}"


def test_a_link_needs_a_model_the_config_maps(graph_id):
    with pytest.raises(Exception, match="needs a model"):
        convert(graph_id, "[[derry]]")
    with pytest.raises(Exception, match="no model 'person'"):
        convert(graph_id, "[[person/ann]]")
