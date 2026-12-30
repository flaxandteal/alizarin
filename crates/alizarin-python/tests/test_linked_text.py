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

with open(FIXTURE_PATH, encoding="utf-8") as f:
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


def _mutated_graph():
    """The same graph from mutations alone: its declarations `AddFunction`s by alias."""
    declarations = [{"AddFunction": {
        "function_id": COMPUTE_TILES,
        "config": {
            "provider": f["provider"], "mode": f["mode"], "member_of": "base",
            "nodegroup": f["target"], "sources": f["sources"], "nodes": f["nodes"],
        },
    }} for f in FIXTURE["functions"]]
    request = {**FIXTURE["mutations"], "mutations": FIXTURE["mutations"]["mutations"] + declarations}
    return json.loads(alizarin.apply_mutations_create(json.dumps(request), graph=None))


@pytest.fixture(params=["by_id", "from_mutations"])
def document(request):
    # The hand-written declarations, and the same made by mutations alone.
    graph = _graph() if request.param == "by_id" else _mutated_graph()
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


def test_a_graph_from_mutations_alone_stores_its_declarations_by_id():
    def declared(graph):
        return [(f["config"]["nodegroup"], f["config"]["sources"])
                for f in graph["functions_x_graphs"] if f["function_id"] == COMPUTE_TILES]
    assert declared(_mutated_graph()) == declared(_graph())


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


def test_a_link_to_a_model_the_node_config_doesnt_map_fails_conversion_a_bare_name_is_words():
    graph = _graph()
    alizarin.register_graph(json.dumps(graph))

    def convert(text):
        tree = {"resourceinstanceid": "d0c00000-0000-4000-8000-0000000000bb", "description": text}
        return alizarin.tree_to_tiles(json.dumps(tree), graph["graphid"], strict=True)

    # A bare name is kept as written: not a link.
    bare = convert("See [[Derry]] or [[Derry|the city]]")
    assert "See [[Derry]] or [[Derry|the city]]" in json.dumps(bare["business_data"]["resources"][0]["tiles"])
    with pytest.raises(Exception, match="no model 'person'"):
        convert("See [[person/ann]]")


def test_a_model_csv_declares_a_linked_text_node_its_config_a_json_column():
    crm = "http://www.cidoc-crm.org/cidoc-crm/"
    config = json.dumps({"models": {"place": "91ace000-0000-4000-8000-000000000001"}}).replace('"', '""')
    built = json.loads(alizarin.build_graph_from_model_csvs(
        f"name,ontology_class,author,description,is_resource\nLetter,{crm}E31_Document,,,true",
        "parent_alias,alias,name,datatype,cardinality,ontology_class,parent_property,config\n"
        f',body,Body,linked-text,1,{crm}E33_Linguistic_Object,{crm}P3_has_note,"{config}"',
        None,
        "https://example.org/linked-text",
    ))
    graph = built["graph"]
    body = next(n for n in graph["nodes"] if n["alias"] == "body")
    assert body["datatype"] == "linked-text"
    assert body["config"]["models"] == {"place": "91ace000-0000-4000-8000-000000000001"}
    # The widget linked-text declares, core's text widget.
    assert any(w["node_id"] == body["nodeid"] for w in graph["cards_x_nodes_x_widgets"])

    # Its links are checked against that config.
    graph_id = alizarin.register_graph(json.dumps(graph))

    def convert(text):
        tree = {"resourceinstanceid": "1e77e400-0000-4000-8000-000000000001", "body": text}
        return alizarin.tree_to_tiles(json.dumps(tree), graph_id, strict=True)

    convert("At [[place/culmore]]")
    with pytest.raises(Exception, match="no model 'person'"):
        convert("To [[person/ann]]")


@pytest.mark.asyncio
async def test_a_model_csv_row_of_linked_text_brings_its_rendered_node_and_render_function():
    crm = "http://www.cidoc-crm.org/cidoc-crm/"
    config = json.dumps({"models": {"place": "91ace000-0000-4000-8000-000000000001"}}).replace('"', '""')

    def row(parent, alias, datatype, cardinality, extra=""):
        return f"{parent},{alias},{alias},{datatype},{cardinality},{crm}E33_Linguistic_Object,{crm}P3_has_note,{extra}"

    graph = json.loads(alizarin.build_graph_from_model_csvs(
        f"name,ontology_class,author,description,is_resource\nLetter,{crm}E31_Document,,,true",
        "\n".join([
            "parent_alias,alias,name,datatype,cardinality,ontology_class,parent_property,config",
            row("", "body", "linked-text", "1", f'"{config}"'),
            row("body", "year", "number", "1"),
            row("body", "gate", "string", "n"),
        ]),
        None,
        "https://example.org/linked-text",
    ))["graph"]
    # Transient: a display artifact, never searched, exported or written.
    rendered = next(n for n in graph["nodes"] if n["alias"] == "@body")
    assert rendered["datatype"] == "string"
    assert (rendered["issearchable"], rendered["exportable"]) == (False, False)
    assert len([f for f in graph["functions_x_graphs"] if f["function_id"] == COMPUTE_TILES]) == 1

    gm = GraphManager(default_allow_all_nodegroups=True)
    gm.register_graph(graph)
    tree = {
        "resourceinstanceid": "1e77e400-0000-4000-8000-000000000002",
        "body": {"_": {"en": "Walled in {{#.year}} around [[place/derry|Derry]] by [[The Irish Society]]; "
                             "gates: {{#.gate}}"},
                 "year": 1613, "gate": ["Bishop's", "Ferryquay"]},
    }
    resource = alizarin.tree_to_tiles(json.dumps(tree), graph["graphid"])["business_data"]["resources"][0]
    gm.register_resource(resource)
    viewContext.graphManager = gm
    try:
        display = await _display(gm, graph, resource, "en")
        asset = await gm.getResource(resource["resourceinstance"]["resourceinstanceid"], lazy=False)
        data = (await asset.for_json(cascade=True))["root"]
        body = next(n for n in graph["nodes"] if n["alias"] == "body")
        aliases = asset._i.model.get_child_node_aliases(body["nodeid"])
    finally:
        viewContext.graphManager = None
    assert display["body"]["@body"] == "Walled in 1613 around Derry by The Irish Society; gates: Bishop's, Ferryquay"

    # Not in the data, not a field of the ORM's, and not written.
    assert "@body" not in data["body"]
    assert aliases == ["gate", "year"]
    written = {**tree, "body": {**tree["body"], "@body": {"en": "Written"}}}
    with pytest.raises(Exception, match="@body is transient"):
        alizarin.tree_to_tiles(json.dumps(written), graph["graphid"], strict=True)
    # Nor can a model CSV give an `@` alias of its own.
    with pytest.raises(Exception, match="only a generated node is"):
        alizarin.build_graph_from_model_csvs(
            f"name,ontology_class,author,description,is_resource\nLetter,{crm}E31_Document,,,true",
            "\n".join([
                "parent_alias,alias,name,datatype,cardinality,ontology_class,parent_property,config",
                row("", "@note", "string", "1"),
            ]),
            None,
            "https://example.org/linked-text",
        )


def test_a_layered_graph_runs_its_render_function_with_every_layers_sources():
    from alizarin.instance_wrapper import RustResourceInstanceWrapperCore
    from alizarin.model_wrapper import ResourceModelWrapper

    # Its own id: the registries are process-wide.
    base = _graph()
    base["graphid"] = "d0c00000-0000-4000-8000-0000000000a1"
    nodegroup = {n["alias"]: n["nodegroup_id"] for n in base["nodes"] if n.get("alias")}

    def overlay(change=lambda config: None):
        """An overlay declaring the description's function again, its text
        embedding the title, so with the title as a source."""
        layer = json.loads(json.dumps(base))
        layer["graphid"] = "d0c00000-0000-4000-8000-0000000000a2"
        declaration = next(f for f in layer["functions_x_graphs"] if f["id"] == "fxg-description")
        declaration["config"]["sources"] = [nodegroup["title"]]
        change(declaration["config"])
        layer["functions_x_graphs"] = [declaration]
        return layer

    def to_fetch():
        """What a lazy resource fetches before rendering the description."""
        model = ResourceModelWrapper.from_graph_id(base["graphid"], True)
        wrapper = RustResourceInstanceWrapperCore(model.model_id)
        wrapper.set_lazy(True)
        return wrapper.nodegroups_to_fetch(nodegroup["description_rendered"])

    # A source under the description is every nodegroup under it in the
    # composed graph: a field an overlay adds there among them.
    under = json.loads(json.dumps(base))
    next(f for f in under["functions_x_graphs"] if f["id"] == "fxg-description")["config"]["sources"] = [
        {"under": "description"}
    ]
    added = json.loads(json.dumps(under))
    added["graphid"] = "d0c00000-0000-4000-8000-0000000000a2"
    caption = next(n for n in added["nodes"] if n["alias"] == "caption")
    gm_note = {**caption, "nodeid": "d0c00000-0000-4000-8000-0000000000c1",
               "nodegroup_id": "d0c00000-0000-4000-8000-0000000000c1", "alias": "gm_note", "name": "GM note"}
    added["nodes"].append(gm_note)
    added["nodegroups"].append({
        **next(ng for ng in added["nodegroups"] if ng["nodegroupid"] == nodegroup["caption"]),
        "nodegroupid": gm_note["nodeid"], "parentnodegroup_id": nodegroup["description"],
    })
    added["edges"].append({
        **next(e for e in added["edges"] if e["rangenode_id"] == caption["nodeid"]),
        "edgeid": "d0c00000-0000-4000-8000-0000000000c2", "rangenode_id": gm_note["nodeid"],
    })
    added["functions_x_graphs"] = []
    alizarin.register_layered_graph(json.dumps(under), json.dumps([added]))
    fetched = to_fetch()
    assert nodegroup["description"] in fetched and gm_note["nodeid"] in fetched
    assert nodegroup["title"] not in fetched

    alizarin.register_layered_graph(json.dumps(base), json.dumps([overlay()]))
    fetched = to_fetch()
    for source in ("title", "description", "caption"):
        assert nodegroup[source] in fetched, source
    # The overlay toggled off: the base's own.
    alizarin.register_layered_graph(json.dumps(base), "[]")
    assert nodegroup["title"] not in to_fetch()

    # Declarations that disagree on more than their sources don't register.
    def disagree(config):
        config["nodes"]["source"] = "note_text"

    with pytest.raises(Exception, match="fxg-description.*differ in `nodes`"):
        alizarin.register_layered_graph(json.dumps(base), json.dumps([overlay(disagree)]))


def test_sibling_layers_each_add_the_models_a_text_links_to():
    # Its own id: the registries are process-wide.
    base = _graph()
    base["graphid"] = "d0c00000-0000-4000-8000-0000000000a3"
    base["functions_x_graphs"] = []

    def overlay(layer_id, slug, graph_id):
        """The text node re-described, mapping one more model."""
        layer = json.loads(json.dumps(base))
        layer["graphid"] = layer_id
        node = next(n for n in layer["nodes"] if n.get("alias") == "description")
        node["config"] = {"models": {slug: graph_id}}
        return layer

    person = overlay("d0c00000-0000-4000-8000-0000000000a4", "person", "9e750000-0000-4000-8000-000000000001")
    ship = overlay("d0c00000-0000-4000-8000-0000000000a5", "ship", "5e190000-0000-4000-8000-000000000001")
    alizarin.register_layered_graph(json.dumps(base), json.dumps([person, ship]))
    from alizarin.model_wrapper import ResourceModelWrapper

    model = ResourceModelWrapper.from_graph_id(base["graphid"], True)
    config = model.get_node_objects_by_alias()["description"].config
    assert sorted(config["models"]) == ["company", "person", "place", "ship"]

    # Two layers mapping one model to different graphs don't register.
    rival = overlay("d0c00000-0000-4000-8000-0000000000a6", "place", "9e750000-0000-4000-8000-000000000002")
    with pytest.raises(Exception, match="node description.*model 'place' to different graphs"):
        alizarin.register_layered_graph(json.dumps(base), json.dumps([rival]), strict=False)
