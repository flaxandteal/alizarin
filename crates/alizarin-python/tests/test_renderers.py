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
from alizarin.renderers import (
    Cleanable,
    ElementsRenderer,
    FlatMarkdownRenderer,
    MarkdownRenderer,
    render_resource,
)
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


# Every link kind the fixture has a template for.
TEMPLATES = {
    "resource": {"*": "/resource/{id}"}, "concept": "/concept/{id}",
    "domain_value": "/domain_value", "geojson": "/geojson",
}


@pytest.mark.asyncio
async def test_markdown_is_cores_each_value_a_cleanable(resource):
    markdown = await MarkdownRenderer(templates=TEMPLATES).render(resource)
    assert isinstance(markdown["string"], Cleanable)
    assert as_json(markdown) == CORE_RENDERED["markdown"]


@pytest.mark.asyncio
async def test_the_tree_is_the_consumers_to_edit_before_rendering(resource):
    # A slug looked up asynchronously, and a value's own markup.
    async def edit_tree(tree, request):
        tree["domain"] = {**tree["domain"], "url": "/accepted"}
        tree["string"] = {"@kind": "markup", "text": "<b>edited</b>", "clean": "edited"}
        return tree

    markdown = as_json(await MarkdownRenderer(edit_tree, templates=TEMPLATES).render(resource))
    assert markdown["string"] == {"text": "<b>edited</b>", "clean": "edited"}
    assert "[Accepted](/accepted)" in markdown["domain"]["text"]
    assert markdown["boolean"] == CORE_RENDERED["markdown"]["boolean"]
    flat = await FlatMarkdownRenderer(edit_tree).render(resource)
    assert "<b>edited</b>" in flat


@pytest.mark.asyncio
async def test_elements_are_the_tree_as_custom_elements_edited_or_not(resource):
    elements = await ElementsRenderer(templates=TEMPLATES).render(resource)
    assert elements.startswith('<az-resource lang="en"')
    assert '<az-node alias="string" name="string"><az-text>Ráth</az-text></az-node>' in elements
    assert 'href="/concept/' in elements
    # An unchanged tree renders as with no edit; a markup edit as given, a
    # text one escaped.
    same = await ElementsRenderer(lambda tree, request: tree, templates=TEMPLATES).render(resource)
    assert same == elements

    def edit_tree(tree, request):
        tree["string"] = {"@kind": "markup", "text": "<b>edited</b>"}
        tree["nonlocalized"] = {"@kind": "text", "text": "<b>escaped</b>"}
        return tree

    edited = await ElementsRenderer(edit_tree, element_prefix="her").render(resource)
    assert "<her-markup><b>edited</b></her-markup>" in edited
    assert "<her-text>&lt;b&gt;escaped&lt;/b&gt;</her-text>" in edited
    # On the view model too, and refusing a prefix no element can have.
    assert await resource.render_elements({"templates": TEMPLATES}) == elements
    with pytest.raises(Exception, match="prefix"):
        await resource.render_elements({"element_prefix": "Her"})


@pytest.mark.asyncio
async def test_flat_markdown_is_cores(resource):
    renderer = FlatMarkdownRenderer(templates={"node": "/node/{alias}"}, max_depth=1)
    assert await renderer.render(resource) == CORE_RENDERED["flat"]


@pytest.mark.asyncio
async def test_a_view_model_renders_its_own_subtree(resource):
    value = await resource.string
    assert as_json(await MarkdownRenderer().render_value(value, 0)) == CORE_RENDERED["value"]


def test_the_view_model_callbacks_are_refused():
    with pytest.raises(TypeError, match="edit_tree"):
        MarkdownRenderer(concept_value_to_url=lambda value: "/c")


@pytest.mark.asyncio
async def test_core_renderers(resource):
    """Core's renderers through the wrapper, against core-rendered.json, as
    TypeScript's on WASM and NAPI."""
    wrapper = resource._i
    outputs = {
        "tree": wrapper.to_render_json(),
        "markdown": wrapper.render_markdown({"templates": TEMPLATES}),
        "flat": wrapper.render_flat_markdown({"templates": {"node": "/node/{alias}"}, "max_depth": 1}),
        "value": wrapper.render_value({"node": "string"}),
    }
    assert outputs == CORE_RENDERED


@pytest.mark.asyncio
async def test_a_resources_json_renders_with_no_view_model(resource):
    data = {**load("resource.json"), "tiles_loaded": True}
    graph_id = data["resourceinstance"]["graph_id"]
    assert await render_resource(data, graph_id) == CORE_RENDERED["tree"]
    markdown = await render_resource(data, graph_id, {"format": "markdown", "templates": TEMPLATES})
    assert markdown == CORE_RENDERED["markdown"]
    flat = await render_resource(data, graph_id, {
        "format": "flat_markdown", "templates": {"node": "/node/{alias}"}, "max_depth": 1,
    })
    assert flat == CORE_RENDERED["flat"]
