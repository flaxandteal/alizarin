"""for_display_json in a language: concepts labelled through core's global RDM
cache, filled from RDM (a collection added with RDM.add_collection alone);
linked resources named from the registry. As
tests/dual-backend/displayJson.test.ts on WASM and NAPI, over the same
fixtures (tests/data/display-language/)."""

import json
import os

import pytest

import alizarin
from alizarin.graph_manager import GraphManager
from alizarin.rdm import RDM
from alizarin.static_types import StaticCollection, StaticConcept, StaticValue
from alizarin.view_models import viewContext

DATA = os.path.join(os.path.dirname(__file__), "../../../tests/data/display-language")


def load(name):
    with open(os.path.join(DATA, name), encoding="utf-8") as f:
        return json.load(f)


GRAPH = load("graph.json")["graph"][0]
FIXTURE = load("data.json")
RESOURCE_ID = FIXTURE["resource"]["resourceinstance"]["resourceinstanceid"]
MISSING = "4d4d4d4d-0000-4000-8000-0000000000ff"


def values(by_lang):
    return {lang: StaticValue(id=v["id"], value=v["value"]) for lang, v in (by_lang or {}).items()}


def collection(c):
    return StaticCollection(
        id=c["id"],
        prefLabels=values(c["prefLabels"]),
        concepts={
            cid: StaticConcept(id=v["id"], prefLabels=values(v["prefLabels"]), source=None, sortOrder=None)
            for cid, v in c["concepts"].items()
        },
    )


@pytest.fixture
def manager():
    alizarin.clear_global_rdm_cache()
    RDM.clear()
    gm = GraphManager(default_allow_all_nodegroups=True)
    gm.register_graph(GRAPH)
    gm.register_resource(FIXTURE["resource"])
    for target in FIXTURE["targets"]:
        gm.register_resource(target)
    # Added as a consumer would: no global-cache call.
    RDM.add_collection(collection(FIXTURE["collection"]))
    viewContext.graphManager = gm
    try:
        yield gm
    finally:
        viewContext.graphManager = None
        alizarin.clear_global_rdm_cache()
        RDM.clear()


async def display(gm, language):
    resource = await gm.getResource(RESOURCE_ID, lazy=False)
    return await resource.for_display_json(cascade=True, language=language)


async def test_concepts_are_labelled_in_the_language_from_a_collection_rdm_holds(manager):
    en = (await display(manager, "en"))["root"]
    assert (en["material"], en["materials"]) == ("Stone", ["Stone", "Sand"])
    ga = (await display(manager, "ga"))["root"]
    assert (ga["material"], ga["materials"]) == ("Cloch", ["Cloch", "Gaineamh"])


async def test_the_reference_around_the_tree_is_cores_in_the_language(manager):
    reference = await display(manager, "ga")
    del reference["root"]
    meta = FIXTURE["resource"]["resourceinstance"]
    assert reference == {
        "id": RESOURCE_ID,
        "graphId": GRAPH["graphid"],
        "type": "ProbeModel",
        "typeName": "Samhail Thástála",
        "title": "Tástáil a haon",
        "descriptors": meta["descriptors"],
        "legacyid": None,
        "meta": None,
    }


async def test_linked_resources_are_named_in_the_language_else_their_only_one_else_their_id(manager):
    ga = (await display(manager, "ga"))["root"]
    assert ga["part_of"] == "Geata"
    assert ga["refers_to"] == ["Geata", "Wall", MISSING]
