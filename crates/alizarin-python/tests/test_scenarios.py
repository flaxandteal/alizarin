"""
Scenarios: sequences of ORM steps (read, assign, commit), as data in
tests/data/scenarios/*.json, each checked as it runs. TypeScript plays the
same files on WASM and NAPI in tests/dual-backend/scenarios.test.ts, so the
ORMs agree step by step. The vocabulary is in tests/data/scenarios/README.md.
"""

import inspect
import json
import os

import pytest

import alizarin
from alizarin.graph_manager import GraphManager
from alizarin.view_models import viewContext

DATA = os.path.join(os.path.dirname(__file__), "../../../tests/data")
SCENARIOS = os.path.join(DATA, "scenarios")
FILES = sorted(f for f in os.listdir(SCENARIOS) if f.endswith(".json"))


def load(*parts):
    with open(os.path.join(DATA, *parts), encoding="utf-8") as f:
        return json.load(f)


def plain(value):
    """As JSON would write it."""
    if hasattr(value, "to_dict"):
        value = value.to_dict()
    return json.loads(json.dumps(value, default=str))


async def resolved(value):
    return await value if inspect.isawaitable(value) else value


async def open_fixture(fixture):
    """A fixture's resource, opened through the ORM, and its nodes by alias."""
    if os.path.exists(os.path.join(DATA, fixture, "collection.json")):
        collection = load(fixture, "collection.json")
        # Its concepts by id, or as a list.
        concepts = collection["concepts"]
        concepts = list(concepts.values()) if isinstance(concepts, dict) else concepts
        cache = alizarin.RustRdmCache()
        cache.add_collection_from_json(collection["id"], json.dumps(concepts))
        alizarin.set_global_rdm_cache(cache)
    # One graph, or a `{"graph": [graph]}` file.
    graph = load(fixture, "graph.json")
    graph = graph["graph"][0] if "graph" in graph else graph
    gm = GraphManager(default_allow_all_nodegroups=True)
    gm.register_graph(graph)
    data = load(fixture, "resource.json")
    gm.register_resource(data)
    viewContext.graphManager = gm
    resource = await gm.getResource(data["resourceinstance"]["resourceinstanceid"], lazy=False)
    return resource, {node["alias"]: node["nodeid"] for node in graph["nodes"]}


def upserted_by_alias(upserted, node_ids, aliases):
    """Each upserted tile's value for an alias, as JSON."""
    tiles = [plain(tile) for tile in upserted]
    out = {}
    for alias in aliases:
        tile = next((t for t in tiles if node_ids[alias] in (t.get("data") or {})), None)
        out[alias] = tile["data"][node_ids[alias]] if tile else "(no upserted tile)"
    return out


async def _for_json(value):
    return plain(await resolved(value.for_json()))


async def _str(value):
    return str(value)


# A read's checks, by the key a step names them with.
READS = {"forJson": _for_json, "str": _str}


async def view_model_at(resource, path):
    """The view model a read path (`location.address.0.full_address`) names:
    each part an attribute, or a number for one item of a list."""
    at = resource
    for segment in path.split("."):
        at = await resolved(at[int(segment)] if segment.isdigit() else getattr(at, segment))
    return at


async def read(step, resource, node_ids, at):
    value = await view_model_at(resource, step["read"])
    checks = [key for key in READS if key in step]
    actual = {key: await READS[key](value) for key in checks}
    assert actual == {key: step[key] for key in checks}, at


async def unawaited(step, resource, node_ids, at):
    # The path's chain, not awaited: used as a string, it fails
    chain = resource
    for segment in step["unawaited"].split("."):
        chain = chain[int(segment)] if segment.isdigit() else getattr(chain, segment)
    with pytest.raises(TypeError, match=step["error"]):
        f"{chain}"
    await chain


async def pending(step, resource, node_ids, at):
    # Assigned and not yet committed: the value as given.
    assert plain(await getattr(resource, step["pending"])) == step["value"], at


async def assign(step, resource, node_ids, at):
    setattr(resource, step["assign"], step["value"])


async def assign_fails(step, resource, node_ids, at):
    with pytest.raises(Exception, match=step["error"]):
        setattr(resource, step["assign_fails"], step["value"])


async def commit(step, resource, node_ids, at):
    delta = resource.commit()
    aliases = list(step["commit"]["upserted"])
    assert upserted_by_alias(delta["upserted"], node_ids, aliases) == step["commit"]["upserted"], at
    assert len(delta["upserted"]) == len(aliases), f"{at} (upserted tiles)"
    assert list(delta["removed"]) == step["commit"]["removed"], at


async def commit_fails(step, resource, node_ids, at):
    with pytest.raises(Exception, match=step["commit_fails"]):
        resource.commit()


async def describe(step, resource, node_ids, at):
    value = await getattr(resource, step["describe"])
    actual = {"field": value.describe_field(), "group": value.describe_field_group()}
    assert actual == {"field": step["field"], "group": step["group"]}, at


async def card_root(resource):
    """The resource's root card view model (card traversal), the wrapper's mode left as it was."""
    wrapper = resource._i
    mode = wrapper.traversal_mode
    wrapper.traversal_mode = "card"
    try:
        return await wrapper.get_root_view_model()
    finally:
        wrapper.traversal_mode = mode


async def card_path(resource, path):
    """What a card path (`part.0.part_label`) names but its last part, and its last part."""
    segments = path.split(".")
    at = await card_root(resource)
    for segment in segments[:-1]:
        at = at[int(segment)] if segment.isdigit() else getattr(at, segment)
    return at, segments[-1]


async def card_read(step, resource, node_ids, at):
    card, widget = await card_path(resource, step["card_read"])
    value = await getattr(card, widget)
    checks = [key for key in READS if key in step]
    actual = {key: await READS[key](value) for key in checks}
    assert actual == {key: step[key] for key in checks}, at


async def card_count(step, resource, node_ids, at):
    card, last = await card_path(resource, step["card_count"])
    assert len(getattr(card, last)) == step["count"], at


async def card_pending(step, resource, node_ids, at):
    card, widget = await card_path(resource, step["card_pending"])
    assert plain(await getattr(card, widget)) == step["value"], at


async def card_assign(step, resource, node_ids, at):
    card, widget = await card_path(resource, step["card_assign"])
    setattr(card, widget, step["value"])


# One handler per step, keyed by the step's kind (its first key).
STEPS = {
    f.__name__: f
    for f in (
        read,
        unawaited,
        pending,
        assign,
        assign_fails,
        commit,
        commit_fails,
        describe,
        card_read,
        card_count,
        card_pending,
        card_assign,
    )
}


@pytest.mark.asyncio
@pytest.mark.parametrize("file", FILES)
async def test_scenario(file):
    scenario = load("scenarios", file)
    resource, node_ids = await open_fixture(scenario["fixture"])
    try:
        for i, step in enumerate(scenario["steps"]):
            at = f"{file} step {i}: {json.dumps(step, ensure_ascii=False)}"
            kind = next(iter(step))
            assert kind in STEPS, f"{at}: a known step"
            await STEPS[kind](step, resource, node_ids, at)
    finally:
        viewContext.graphManager = None
        alizarin.clear_global_rdm_cache()
