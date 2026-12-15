"""RDM.load_collections_for_tree loads the collections a tree's values are
looked up in, so tree to tiles resolves their labels. As
tests/dual-backend/rdmLoadCollections.test.ts on WASM and NAPI."""

import asyncio
import json
import os

import pytest

import alizarin
from alizarin.rdm import RDM
from alizarin.static_types import StaticCollection, StaticConcept, StaticValue

CSV_DIR = os.path.join(os.path.dirname(__file__), "../../../tests/data/output-parity/csv")
TREE = {
    "resourceinstanceid": "0c0c0c0c-0000-4000-8000-000000000001",
    "person_type": "Historical Figure",
    "names": [{"name_value": "John Smith", "name_type": "Preferred Name"}],
}


def csv(name):
    with open(os.path.join(CSV_DIR, name), encoding="utf-8") as f:
        return f.read()


def values(by_lang):
    return {lang: StaticValue(id=v["id"], value=v["value"]) for lang, v in (by_lang or {}).items()}


def concept(c):
    return StaticConcept(
        id=c["id"],
        prefLabels=values(c["prefLabels"]),
        source=c.get("source"),
        sortOrder=c.get("sortOrder"),
        children=[concept(child) for child in c["children"]] if c.get("children") else None,
    )


def collection(c):
    return StaticCollection(
        id=c["id"],
        prefLabels=values(c["prefLabels"]),
        concepts={cid: concept(v) for cid, v in c["concepts"].items()},
        nodeType=c.get("nodeType", "ConceptScheme"),
    )


@pytest.fixture
def graph():
    built = json.loads(
        alizarin.build_graph_from_model_csvs(
            csv("graph.csv"), csv("nodes.csv"), csv("collections.csv"), "https://example.org/parity"
        )
    )
    graph_id = alizarin.register_graph(json.dumps(built["graph"]))
    alizarin.clear_global_rdm_cache()
    RDM.clear()
    for c in built["collections"]:
        RDM.add_collection(collection(c))
    yield built["graph"], graph_id
    alizarin.clear_global_rdm_cache()
    RDM.clear()


def test_loads_the_trees_collections_so_tree_to_tiles_resolves_labels(graph):
    built, graph_id = graph
    expected = alizarin.collections_for_tree(json.dumps(TREE), graph_id)
    assert expected
    with pytest.raises(Exception):
        alizarin.tree_to_tiles(json.dumps(TREE), graph_id)

    assert asyncio.run(RDM.load_collections_for_tree(TREE, graph_id)) == expected
    assert all(alizarin.global_rdm_has_collection(cid) for cid in expected)
    tiles = alizarin.tree_to_tiles(json.dumps(TREE), graph_id)
    tiles = json.loads(tiles) if isinstance(tiles, str) else tiles
    person_type = next(n["nodeid"] for n in built["nodes"] if n["alias"] == "person_type")
    tile = next(t for t in tiles["business_data"]["resources"][0]["tiles"] if person_type in t["data"])
    assert isinstance(tile["data"][person_type], str)
    assert tile["data"][person_type] != "Historical Figure"


def test_retrieves_only_what_the_global_cache_doesnt_hold(graph, monkeypatch):
    _, graph_id = graph
    asyncio.run(RDM.load_collections_for_tree(json.dumps(TREE), graph_id))

    async def fail(collection_id):
        raise AssertionError(f"retrieved {collection_id}")

    monkeypatch.setattr(RDM, "retrieve_collection", fail)
    asyncio.run(RDM.loadCollectionsForTree(TREE, graph_id))


def test_a_tree_with_no_resolvable_values_needs_no_collections(graph):
    _, graph_id = graph
    assert asyncio.run(RDM.load_collections_for_tree({"names": [{"name_value": "John Smith"}]}, graph_id)) == []


def test_a_collection_not_added_raises_key_error(graph):
    _, graph_id = graph
    RDM.clear()
    with pytest.raises(KeyError):
        asyncio.run(RDM.load_collections_for_tree(TREE, graph_id))
