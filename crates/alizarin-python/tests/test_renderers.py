"""
The markdown renderers on the view-models fixture, against core's outputs
in tests/data/view-models/core-rendered.json, which TypeScript's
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


CORE_RENDERED = load("core-rendered.json")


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


TEMPLATES = {"resource": {"*": "/resource/{id}"}, "concept": "/concept/{id}"}


def by_kind(requests):
    return [f"/{request['kind']}" for request in requests]


@pytest.mark.asyncio
async def test_markdown_is_cores_each_value_a_cleanable(resource):
    markdown = await MarkdownRenderer(link_callback=by_kind, templates=TEMPLATES).render(resource)
    assert isinstance(markdown["string"], Cleanable)
    assert as_json(markdown) == CORE_RENDERED["markdown"]


@pytest.mark.asyncio
async def test_flat_markdown_is_cores(resource):
    renderer = FlatMarkdownRenderer(templates={"node": "/node/{alias}"}, max_depth=1)
    assert await renderer.render(resource) == CORE_RENDERED["flat"]


@pytest.mark.asyncio
async def test_a_view_model_renders_its_own_subtree(resource):
    value = await resource.string
    assert as_json(await MarkdownRenderer().render_value(value, 0)) == CORE_RENDERED["value"]


def test_the_view_model_callbacks_are_refused():
    with pytest.raises(TypeError, match="link_callback"):
        MarkdownRenderer(concept_value_to_url=lambda value: "/c")


@pytest.mark.asyncio
async def test_core_renderers(resource):
    """Core's renderers through the wrapper, against core-rendered.json, as
    TypeScript's on WASM and NAPI."""
    asked = []

    def link_callback(requests):
        # Asked once, with every link no template gives.
        asked.append(requests)
        return [f"/{request['kind']}" for request in requests]

    wrapper = resource._i
    templates = {"resource": {"*": "/resource/{id}"}, "concept": "/concept/{id}"}
    outputs = {
        "tree": wrapper.to_render_json(),
        "markdown": wrapper.render_markdown({"templates": templates}, link_callback),
        "requests": asked,
        "flat": wrapper.render_flat_markdown({"templates": {"node": "/node/{alias}"}, "max_depth": 1}),
        "value": wrapper.render_value({"node": "string"}),
    }
    assert outputs == CORE_RENDERED
