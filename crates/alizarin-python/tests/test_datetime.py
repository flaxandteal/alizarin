"""
The datetime extension's duration and relative-time datatypes end to end,
from tests/data/datetime/fixture.json, as tests/dual-backend/datetime.test.ts
checks on WASM and NAPI: importing alizarin_datetime registers both handlers,
a resource is converted from a tree (each value as ticks on its node's scale),
displayed on each node's scale, single values rendered given a node's config,
and conversion and graph edits refuse what they should.
"""

import json
import os

import pytest

import alizarin
import alizarin_datetime  # noqa: F401  (registers its handlers)
from alizarin.graph_manager import GraphManager
from alizarin.view_models import viewContext

FIXTURE_PATH = os.path.join(
    os.path.dirname(__file__), "../../../tests/data/datetime/fixture.json"
)

with open(FIXTURE_PATH) as f:
    FIXTURE = json.load(f)


def _graph(extra=()):
    """The fixture's graph, with any extra mutations applied."""
    mutations = dict(FIXTURE["mutations"], mutations=FIXTURE["mutations"]["mutations"] + list(extra))
    return json.loads(alizarin.apply_mutations_create(json.dumps(mutations), graph=None))


def _convert(graph, tree):
    full = {"resourceinstanceid": FIXTURE["tree"]["resourceinstanceid"], **tree}
    return alizarin.tree_to_tiles(json.dumps(full), graph["graphid"], strict=True)


@pytest.fixture
def voyage():
    graph = _graph()
    gm = GraphManager(default_allow_all_nodegroups=True)
    gm.register_graph(graph)
    resource = _convert(graph, FIXTURE["tree"])["business_data"]["resources"][0]
    gm.register_resource(resource)
    viewContext.graphManager = gm
    yield gm, graph, resource
    viewContext.graphManager = None


def test_both_handlers_are_registered():
    assert alizarin.has_extension_handler("duration")
    assert alizarin.has_extension_handler("relative-time")


def test_a_trees_values_are_stored_as_ticks_on_each_nodes_scale(voyage):
    _, graph, resource = voyage
    alias = {n["nodeid"]: n["alias"] for n in graph["nodes"]}
    stored = {alias[k]: v for tile in resource["tiles"] for k, v in tile["data"].items()}
    assert stored == FIXTURE["stored"]


@pytest.mark.asyncio
async def test_display_shows_each_value_on_its_nodes_scale(voyage):
    gm, graph, resource = voyage
    asset = await gm.getResource(resource["resourceinstance"]["resourceinstanceid"], lazy=False)
    ncm = alizarin._alizarin_rust.RustNodeConfigManager()
    ncm.load_graph_json(json.dumps(graph))
    display = asset._i._rust_core.to_display_json(ncm, "en")
    assert {alias: display[alias] for alias in FIXTURE["display"]} == FIXTURE["display"]


@pytest.mark.parametrize("case", FIXTURE["render"], ids=lambda c: c["expected"])
def test_a_value_renders_given_its_nodes_config(case):
    shown = alizarin.extension_render_display(
        case["datatype"], json.dumps(case["value"]), "en", json.dumps(case["config"]))
    assert shown == case["expected"]


@pytest.mark.parametrize("case", FIXTURE["refused"], ids=lambda c: c["error"])
def test_conversion_refuses(case):
    graph = _graph()
    alizarin.register_graph(json.dumps(graph))
    with pytest.raises(Exception, match=case["error"]):
        _convert(graph, case["tree"])


@pytest.mark.parametrize("case", FIXTURE["refused_mutations"], ids=lambda c: c["error"])
def test_a_graph_edit_is_refused(case):
    with pytest.raises(Exception, match=case["error"]):
        _graph([case["mutation"]])
