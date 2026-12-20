"""
The graph registry and builders: core's errors, as on WASM and NAPI
(tests/dual-backend/graphRegistry.test.ts). The outputs are golden routes
graph:fromCsv, graph:fromInstructions and graph:registry.
"""

import json
import re

import pytest

import alizarin

MISSING = re.escape("Graph 'nope' not registered. Call register_graph() first.")


def test_a_graph_that_isnt_registered_is_an_error_as_core_gives_it():
    with pytest.raises(ValueError, match=MISSING):
        alizarin.get_graph_json("nope")
    with pytest.raises(ValueError, match=MISSING):
        alizarin.override_descriptor_template("nope", "name", "<Name>")
    with pytest.raises(ValueError, match="Failed to parse graph"):
        alizarin.register_graph("{")


def test_a_graph_with_an_unaliased_node_but_the_root_is_not_registered():
    root = {"nodeid": "root", "name": "Root", "datatype": "semantic", "graph_id": "unaliased"}
    child = {**root, "nodeid": "child", "name": "Child", "alias": None}
    graph = {"graphid": "unaliased", "name": {"en": "Unaliased"}, "root": root, "nodes": [root, child]}
    error = (
        "Graph 'unaliased' has 1 node(s) with no alias, which Arches gives every node "
        "it saves: 'Child' (child)"
    )
    with pytest.raises(ValueError, match=re.escape(error)):
        alizarin.register_graph(json.dumps(graph))
    with pytest.raises(ValueError, match="not registered"):
        alizarin.get_graph_json("unaliased")
    child["alias"] = "child"
    assert alizarin.register_graph(json.dumps(graph)) == "unaliased"


def test_instructions_must_start_by_creating_or_loading_the_graph():
    csv = "action,subject,object,params.datatype\nadd_node,monument,name,string\n"
    with pytest.raises(ValueError, match="First instruction must be"):
        alizarin.build_graph_from_csv(csv)
