"""
The markdown renderers on the view-models fixture, against the shared
expectations in tests/data/view-models/rendered.json, which TypeScript's
tests/dual-backend/renderers.test.ts checks on WASM and NAPI: the same on
every backend.
"""

import json
import os

import pytest

import alizarin
from alizarin.graph_manager import GraphManager
from alizarin.renderers import Cleanable, FlatMarkdownRenderer, MarkdownRenderer
from alizarin.view_models import viewContext

DATA_DIR = os.path.join(os.path.dirname(__file__), "../../../tests/data/view-models")


def load(name: str):
    with open(os.path.join(DATA_DIR, name), encoding="utf-8") as f:
        return json.load(f)


RENDERED = load("rendered.json")


def as_json(value):
    """A rendering as JSON: each Cleanable as its text and plain text."""
    if isinstance(value, Cleanable):
        return {"text": str(value), "clean": getattr(value, "__clean")}
    if isinstance(value, list):
        return [as_json(item) for item in value]
    if isinstance(value, dict):
        return {key: as_json(item) for key, item in value.items()}
    return value if value is None or isinstance(value, (int, float, bool)) else str(value)


@pytest.fixture
async def resource():
    """The fixture resource, its concepts' collection in core's RDM cache."""
    collection = load("collection.json")
    cache = alizarin.RustRdmCache()
    cache.add_collection_from_json(collection["id"], json.dumps(list(collection["concepts"].values())))
    alizarin.set_global_rdm_cache(cache)

    gm = GraphManager(default_allow_all_nodegroups=True)
    gm.register_graph(load("graph.json"))
    data = load("resource.json")
    gm.register_resource(data)
    viewContext.graphManager = gm
    try:
        yield await gm.getResource(data["resourceinstance"]["resourceinstanceid"], lazy=False)
    finally:
        viewContext.graphManager = None
        alizarin.clear_global_rdm_cache()


@pytest.mark.asyncio
async def test_markdown_without_links(resource):
    assert as_json(await MarkdownRenderer().render(resource)) == RENDERED["bare"]


@pytest.mark.asyncio
async def test_markdown_with_each_callbacks_link(resource):
    async def resource_url(reference):
        # Callbacks may be async, as TypeScript's are awaited.
        return f"/resource/{reference.id}"

    renderer = MarkdownRenderer(
        concept_value_to_url=lambda value: f" /concept/{value} ",
        date_to_text=lambda date: f"on {date.strftime('%Y-%m-%d')}",
        domain_value_to_url=lambda value: f"/domain/{value}",
        resource_reference_to_url=resource_url,
        geojson_to_url=lambda _: "/map",
    )
    assert as_json(await renderer.render(resource)) == RENDERED["linked"]


@pytest.mark.asyncio
async def test_flat_markdown(resource):
    renderer = FlatMarkdownRenderer(node_to_url=lambda node: f"/node/{node.alias}")
    assert await renderer.render(resource) == RENDERED["flat"]
