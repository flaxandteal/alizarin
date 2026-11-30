"""
The members Python gained to match WASM and NAPI (tests/binding-parity.json):
a pseudo node's node fields and the model registry queries, each core's. JS: tests/dual-backend/staticGraphMembers.test.ts.
"""

import json
import os

import pytest

from alizarin import PyResourceModelWrapper, register_graph

DATA_DIR = os.path.join(os.path.dirname(__file__), "../../../tests/data/output-parity")


def load(name: str):
    with open(os.path.join(DATA_DIR, name), encoding="utf-8") as f:
        return json.load(f)


GRAPH = load("graph.json")["graph"][0]
# Core's serialisation of the graph, as the output parity tests check it.
CORE_GRAPH = json.loads(load("expected.json")["graph"])

FIELDS = [
    "description",
    "ontologyclass",
    "fieldname",
    "parentproperty",
    "sourcebranchpublication_id",
    "exportable",
    "hascustomalias",
    "isrequired",
    "issearchable",
    "istopnode",
    "sortorder",
    "config",
    "graph_id",
]


@pytest.fixture
def model():
    register_graph(json.dumps(GRAPH))
    return PyResourceModelWrapper(GRAPH["graphid"], True)


@pytest.mark.parametrize("node", CORE_GRAPH["nodes"], ids=lambda node: node["alias"])
def test_a_pseudo_nodes_fields_are_its_nodes_as_core_serialises_them(model, node):
    pseudo = model.create_pseudo_node(node["alias"])
    assert {field: getattr(pseudo, field) for field in FIELDS} == {field: node[field] for field in FIELDS}


# A populate result's all_values_map is golden route populate:maps
# (test_output_parity.py).


def test_the_model_registry_is_queried_by_graph_id(model):
    assert PyResourceModelWrapper.is_model_registered(GRAPH["graphid"])
    assert not PyResourceModelWrapper.is_model_registered("nope")
    assert PyResourceModelWrapper.get_model_by_graph_id("nope") is None
    found = PyResourceModelWrapper.get_model_by_graph_id(GRAPH["graphid"])
    assert found.get_node_id_from_alias("name") == model.get_node_id_from_alias("name")
