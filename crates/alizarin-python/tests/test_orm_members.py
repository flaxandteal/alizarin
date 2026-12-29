"""
The Python ORM's counterparts of TypeScript's (PARITY-RESEARCH A-1, A-2), each
over core: the instance wrapper's reads and lifecycle, the resource view
model's descriptors and display JSON, the model wrapper's lookups and loaders,
and a pseudo value's parent tile.
"""

import json
import os

import pytest

from alizarin.graph_manager import GraphManager
from alizarin.static_types import DescriptorString
from alizarin.view_models import viewContext

DATA = os.path.join(os.path.dirname(__file__), "../../../tests/data/output-parity")


def load(name):
    with open(os.path.join(DATA, name), encoding="utf-8") as f:
        return json.load(f)


GRAPH = load("graph.json")["graph"][0]
RESOURCE = load("resource.json")
RESOURCE_ID = RESOURCE["resourceinstance"]["resourceinstanceid"]
NAME_TILE = next(t for t in RESOURCE["tiles"] if t["nodegroup_id"] == "0a0a0a0a-0000-4000-8000-000000000011")


@pytest.fixture
def manager():
    gm = GraphManager(default_allow_all_nodegroups=True)
    gm.register_graph(GRAPH)
    gm.register_resource(RESOURCE)
    viewContext.graphManager = gm
    try:
        yield gm
    finally:
        viewContext.graphManager = None


async def test_the_instance_wrappers_reads_are_cores(manager):
    resource = await manager.getResource(RESOURCE_ID, lazy=False)
    wrapper = resource._i
    descriptors = wrapper.get_descriptors()
    assert descriptors.name == "Parity one"
    assert isinstance(descriptors.name, DescriptorString)
    assert descriptors.to_dict()["en"]["name"] == "Parity one"
    assert wrapper.get_name() == "Parity one"

    names = wrapper.get_values_at_path("name")
    assert [value.tile.tileid for value in names] == [NAME_TILE["tileid"]]
    assert [str(vm) for vm in await wrapper.get_view_models_at_path("name")] == [str(vm) for vm in await names.get_value()]
    assert names[0].get_parent_tile_id() is None

    wrapper.prune_resource_tiles()
    wrapper.release()
    assert not wrapper._rust_core.tiles_loaded()


async def test_a_lazy_wrapper_fetches_a_paths_nodegroup(manager):
    resource = await manager.getResource(RESOURCE_ID, lazy=True)
    names = await resource._i.get_view_models_at_path("name")
    assert len(names) == 1


async def test_tiles_load_when_there_are_none(manager):
    model = manager.load_graph(GRAPH["graphid"])
    resource = model.make_instance(RESOURCE_ID, model.find_static(RESOURCE_ID))
    assert not resource._i._rust_core.tiles_loaded()
    await resource._i.ensure_tiles_loaded()
    assert resource._i._rust_core.tiles_loaded()


async def test_the_view_models_descriptors_and_display_json(manager):
    resource = await manager.getResource(RESOURCE_ID, lazy=False)
    assert await resource.get_descriptors() == resource._i.get_descriptors()
    assert await resource.get_name() == "Parity one"
    assert await resource.get_slug() == ""
    assert await resource.get_description() == ""
    assert await resource.get_map_popup() == ""

    # The model's class name and graph id, as the WKRM spells them (read as
    # TypeScript's camelCase, these raised).
    assert str(resource).endswith(f":{RESOURCE_ID}]")
    assert (await resource.for_json())["graphId"] == GRAPH["graphid"]

    # Cascaded, the root is core's tree, as TypeScript's (golden instance:toJson).
    assert (await resource.for_json(cascade=True))["root"] == resource._i._rust_core.to_json()

    display = await resource.for_display_json(cascade=True)
    assert display["id"] == RESOURCE_ID
    assert display["root"] == resource._i.to_display_json()
    assert (await resource.for_display_json())["root"] is None


async def test_a_cached_references_for_json_carries_its_descriptors():
    from alizarin.view_models import ResourceInstanceCacheEntry, ResourceInstanceViewModel

    entry = ResourceInstanceCacheEntry(
        id=RESOURCE_ID, type="Parity", graphId=GRAPH["graphid"], descriptors={"name": "Parity one"}
    )
    reference = ResourceInstanceViewModel(RESOURCE_ID, cacheEntry=entry)
    # As TypeScript's forJson: the cache entry's descriptors, as core reads
    # them (the flat form is English), and its name as the title.
    json = await reference.for_json()
    assert json["descriptors"] == {"en": {"name": "Parity one"}}
    assert json["title"] == "Parity one"


async def test_the_model_wrappers_lookups(manager):
    model = manager.load_graph(GRAPH["graphid"])
    for node in GRAPH["nodes"]:
        assert model.get_node_id_from_alias(node["alias"]) == node["nodeid"]
        assert model.get_node_object_from_id(node["nodeid"]).alias == node["alias"]
    assert model.get_node_object_from_id("nope") is None
    assert [edge.edgeid for edge in model.get_edge_objects()] == [edge["edgeid"] for edge in GRAPH["edges"]]


async def test_the_graph_managers_get_and_wkrms(manager):
    model = await manager.get(GRAPH["graphid"])
    assert model is manager.load_graph(GRAPH["graphid"])
    [(name, wkrm)] = manager.wkrms.items()
    assert wkrm.graph_id == GRAPH["graphid"] and name == wkrm.model_class_name
    assert await manager.get(name) is model


async def test_scopes_and_flattened(manager):
    scoped_id = "0b0b0b0b-0000-4000-8000-0000000000ff"
    scoped = {
        **RESOURCE,
        "resourceinstance": {**RESOURCE["resourceinstance"], "resourceinstanceid": scoped_id},
        "tiles": [{**tile, "resourceinstance_id": scoped_id} for tile in RESOURCE["tiles"]],
        "__scopes": ["public"],
    }
    manager.register_resource(scoped)
    resource = await manager.getResource(scoped_id, lazy=False)
    assert resource._i.scopes == ["public"]
    names = resource._i.get_values_at_path("name")
    assert [str(vm) for vm in await names.flattened()] == [str(vm) for vm in await names.get_value()]


def test_a_static_collections_parent_and_skos_fields():
    from alizarin.static_types import StaticCollection, StaticConcept

    child = StaticConcept.from_value(None, "Child")
    parent = StaticConcept.from_value(None, "Parent")
    parent.children = [child]
    collection = StaticCollection.create("Things", [parent])
    assert collection.get_parent_id(child.id) == parent.id
    assert collection.get_parent_id(parent.id) is None
    assert (collection.uri, collection.altLabels, collection.scopeNotes, collection.nodeType) == (
        None,
        {},
        {},
        "ConceptScheme",
    )


async def test_the_model_wrappers_loaders(manager):
    model = manager.load_graph(GRAPH["graphid"])
    assert model.find_static(RESOURCE_ID).resourceinstance.resourceinstanceid == RESOURCE_ID
    with pytest.raises(ValueError, match="Resource not found"):
        model.find_static("nope")

    for loaded in (
        await model.find(RESOURCE_ID),
        await model.load_full_resource(RESOURCE_ID),
        await model.from_static_resource(model.find_static(RESOURCE_ID)),
    ):
        assert loaded._i.get_name() == "Parity one"

    [summary] = await model.all_summaries()
    assert not summary._i._rust_core.tiles_loaded()
    assert len(await summary._i.get_view_models_at_path("name")) == 1
