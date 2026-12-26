"""
The linked-text extension end to end, from tests/data/linked-text/fixture.json,
as tests/dual-backend/linkedText.test.ts checks on WASM and NAPI: importing
alizarin_linked_text registers its handler and render Derive function, a
resource is converted from a tree (its links checked against the node config's
models), displayed (the on-render function rendering each linked-text node
into its string node, with absolute and relative embeds, a subnode in a
cardinality-n nodegroup from its own tile), and its links cached as related
resources.
"""

import json
import os

import pytest

import alizarin
import alizarin_linked_text  # noqa: F401  (registers its handler and Derive function)
from alizarin.alizarin import RegistryHandle
from alizarin.graph_manager import GraphManager
from alizarin.view_models import viewContext

COMPUTE_TILES = "60000000-0000-0000-0000-000000000002"
FIXTURE_PATH = os.path.join(
    os.path.dirname(__file__), "../../../tests/data/linked-text/fixture.json"
)

with open(FIXTURE_PATH) as f:
    FIXTURE = json.load(f)


def _graph():
    """The fixture's graph, with its on-render declarations."""
    graph = json.loads(alizarin.apply_mutations_create(json.dumps(FIXTURE["mutations"]), graph=None))
    nodegroup = {n["alias"]: n["nodegroup_id"] for n in graph["nodes"] if n.get("alias")}
    graph["functions_x_graphs"] = [{
        "id": f["id"],
        "function_id": COMPUTE_TILES,
        "graph_id": graph["graphid"],
        "config": {
            "provider": f["provider"], "mode": f["mode"], "member_of": "base",
            "nodegroup": nodegroup[f["target"]],
            "sources": [nodegroup[s] for s in f["sources"]],
            "nodes": f["nodes"],
        },
    } for f in FIXTURE["functions"]]
    return graph


@pytest.fixture
def document():
    graph = _graph()
    gm = GraphManager(default_allow_all_nodegroups=True)
    gm.register_graph(graph)
    converted = alizarin.tree_to_tiles(json.dumps(FIXTURE["tree"]), graph["graphid"])
    resource = converted["business_data"]["resources"][0]
    gm.register_resource(resource)
    # What the display names a related resource from.
    for related in FIXTURE["related"]:
        gm.register_resource(related)
    viewContext.graphManager = gm
    yield gm, graph, resource
    viewContext.graphManager = None


async def _display(gm, graph, resource, language):
    asset = await gm.getResource(resource["resourceinstance"]["resourceinstanceid"], lazy=False)
    ncm = alizarin._alizarin_rust.RustNodeConfigManager()
    ncm.load_graph_json(json.dumps(graph))
    return asset._i._rust_core.to_display_json(ncm, language, gm.registry)


def test_its_render_function_is_registered():
    assert alizarin.has_derive_provider("linked-text")


@pytest.mark.asyncio
async def test_display_renders_each_linked_text_node_into_its_string_node(document):
    display = await _display(*document, "en")
    description = display["description"]
    # The node itself shows its links as labels and its embeds as written.
    assert description["_"] == FIXTURE["expected"]["description_display"]
    # Its children, in its tile and in child nodegroups, display as any do.
    assert description["year"] == 1613
    assert description["caption"] == ["Bishop's Gate", "Ferryquay Gate"]
    # Absolute and relative embeds; an embed naming no node, or reaching up
    # rather than down, is left as written.
    assert description["description_rendered"] == FIXTURE["expected"]["description_rendered"]["en"]


@pytest.mark.asyncio
async def test_a_subnode_in_a_cardinality_n_nodegroup_renders_from_its_own_entry(document):
    display = await _display(*document, "en")
    notes = [n["note_text"]["note_rendered"] for n in display["notes"]]
    assert notes == FIXTURE["expected"]["note_rendered"]
    assert display["notes"][0]["note_text"]["note_sources"] == ["Raven 1622"]


@pytest.mark.asyncio
async def test_rendering_is_in_the_displays_language(document):
    display = await _display(*document, "ga")
    assert display["description"]["description_rendered"] == FIXTURE["expected"]["description_rendered"]["ga"]


@pytest.mark.asyncio
async def test_links_are_cached_as_related_resources(document):
    gm, graph, resource = document
    asset = await gm.getResource(resource["resourceinstance"]["resourceinstanceid"], lazy=False)
    build = asset._i._rust_core.value_cache(RegistryHandle(), None)
    node_ids = {n["alias"]: n["nodeid"] for n in graph["nodes"] if n.get("alias")}
    for alias, targets in FIXTURE["expected"]["linked"].items():
        found = sorted(
            r["referenced_id"] for r in build["unknownReferences"] if r["node_id"] == node_ids[alias]
        )
        assert found == sorted(targets.values()), alias


def test_a_link_without_a_model_the_node_config_maps_fails_conversion():
    graph = _graph()
    alizarin.register_graph(json.dumps(graph))

    def convert(text):
        tree = {"resourceinstanceid": "d0c00000-0000-4000-8000-0000000000bb", "description": text}
        return alizarin.tree_to_tiles(json.dumps(tree), graph["graphid"], strict=True)

    with pytest.raises(Exception, match="needs a model"):
        convert("See [[derry]]")
    with pytest.raises(Exception, match="no model 'person'"):
        convert("See [[person/ann]]")
