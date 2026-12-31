"""Output parity: Python's serialisation of every static type is core's.

tests/data/output-parity/expected.json is core's serialisation of the fixture
in that directory (crates/alizarin-core/tests/output_parity_test.rs); WASM and
NAPI are held to it in tests/dual-backend/outputParity.test.ts, and Python here.

Each Python route's result is dumped as compact JSON and compared with the
golden entry, so key presence (``None`` written vs left out) and values must
match exactly. Keys are compared sorted: a Python dict's order is not part of
its value, and ``json.dumps(..., sort_keys=True)`` gives the golden's order.
"""

import json
import os

import pytest

import alizarin
from alizarin.static_types import (
    StaticGraph,
    StaticGraphMeta,
    StaticPublication,
    StaticResource,
    StaticResourceMetadata,
    StaticResourceSummary,
    StaticTile,
)

DATA_DIR = os.path.join(os.path.dirname(__file__), "../../../tests/data/output-parity")


def load(name: str):
    with open(os.path.join(DATA_DIR, name), encoding="utf-8") as f:
        return json.load(f)


GOLDEN = load("expected.json")
GRAPH = load("graph.json")["graph"][0]
RESOURCE = load("resource.json")
LAYER = load("resource-layer.json")
# Nested nodegroups: an empty group, and a tile with no parent tile (also the
# ORM scenarios' fixture).
NESTED_GRAPH = load("../nested-groups/graph.json")["graph"][0]
NESTED_RESOURCE = load("../nested-groups/resource.json")
# A real Arches 8 graph (arches-her's Monument) and resources made against it:
# every nodegroup filled, orphans, names only.
MONUMENT_GRAPH = load("../models/Monument.json")["graph"][0]
MONUMENT_RESOURCES = load("../monument/business_data.json")["business_data"]["resources"]
# Arches' own test exports (scripts/fixtures/arches_upstream.py).
UPSTREAM_CASES = ["data_types", "jsonld", "resource_export", "spatial_views"]
# A tree whose `name` (a string node) can't be coerced, as in output_parity_test.rs.
DROPPED_TREES = '[{"resourceinstanceid": "0e0e0e0e-0000-4000-8000-000000000001", "name": true}]'
# resource.json with its descriptors in Arches' per-language form: its own
# (flat, so "en") under "en", the slug beside, and a name under "de"; every
# language is kept (the golden's "resource:by_language", as output_parity_test.rs
# makes it).
_FLAT_DESCRIPTORS = RESOURCE["resourceinstance"]["descriptors"]
RESOURCE_BY_LANGUAGE = {
    **RESOURCE,
    "resourceinstance": {
        **RESOURCE["resourceinstance"],
        "descriptors": {
            "de": {"name": "Parität eins"},
            "en": {k: v for k, v in _FLAT_DESCRIPTORS.items() if k not in ("slug", "point")},
            **{k: v for k, v in _FLAT_DESCRIPTORS.items() if k in ("slug", "point")},
        },
    },
}

# Arches' Standard lifecycle, as in graph.json.
ACTIVE = "f75bb034-36e3-4ab4-8167-f520cf0b4c58"
RETIRED = "d95d9c0e-0e2c-4450-93a3-d788b91abcc8"


def dumped(value) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


def routes():
    graph = StaticGraph.from_dict(GRAPH)
    out = [
        ("StaticGraph.to_dict", "graph", lambda: graph.to_dict()),
        ("graph.name", "graph.name", lambda: graph.name),
        ("graph.root.to_dict", "graph.root", lambda: graph.root.to_dict()),
    ]
    for i, node in enumerate(GRAPH["nodes"]):
        out.append((f"graph.nodes[{i}]", f"node:{node['alias']}", lambda i=i: graph.nodes[i].to_dict()))
    for i, ng in enumerate(GRAPH["nodegroups"]):
        out.append(
            (f"graph.nodegroups[{i}]", f"nodegroup:{ng['nodegroupid']}", lambda i=i: graph.nodegroups[i].to_dict())
        )
    for i, edge in enumerate(GRAPH["edges"]):
        out.append((f"graph.edges[{i}]", f"edge:{edge['edgeid']}", lambda i=i: graph.edges[i].to_dict()))
    for i, card in enumerate(GRAPH["cards"]):
        out.append((f"graph.cards[{i}]", f"card:{card['cardid']}", lambda i=i: graph.cards[i].to_dict()))
    for i, row in enumerate(GRAPH["cards_x_nodes_x_widgets"]):
        out.append(
            (
                f"graph.cards_x_nodes_x_widgets[{i}]",
                f"cxnxw:{row['id']}",
                lambda i=i: graph.cards_x_nodes_x_widgets[i].to_dict(),
            )
        )
    for i, row in enumerate(GRAPH["functions_x_graphs"]):
        out.append(
            (f"graph.functions_x_graphs[{i}]", f"fxg:{row['id']}", lambda i=i: graph.functions_x_graphs[i].to_dict())
        )
    out.append(
        ("StaticPublication", "publication", lambda: StaticPublication.from_dict(GRAPH["publication"]).to_dict())
    )
    # Built from input, as WASM's `new StaticResource(...)` builds it.
    out.append(("StaticResource", "resource:constructed", lambda: StaticResource.from_dict(RESOURCE).to_dict()))
    out.append(
        (
            "StaticResource(per-language descriptors)",
            "resource:by_language:constructed",
            lambda: StaticResource.from_dict(RESOURCE_BY_LANGUAGE).to_dict(),
        )
    )

    def summary():
        registry = alizarin.ResourceRegistry()
        registry.merge_from_resources(json.dumps([RESOURCE]))
        return registry.get_summary(RESOURCE["resourceinstance"]["resourceinstanceid"])

    # The dataclasses read core's JSON and write it back unchanged.
    out.append(("StaticGraphMeta", "graph_meta", lambda: StaticGraphMeta.from_dict(GRAPH).to_dict()))
    out.append(("StaticGraph.meta", "graph_meta", lambda: graph.meta.to_dict()))
    out.append(
        ("StaticResourceSummary", "resource.summary", lambda: StaticResourceSummary.from_dict(summary()).to_dict())
    )
    out.append(
        (
            "StaticResourceMetadata",
            "resource.summary.metadata",
            lambda: StaticResourceMetadata.from_dict(alizarin.summary_to_metadata(summary())).to_dict(),
        )
    )
    out.append(
        (
            "StaticResourceSummary.to_metadata",
            "resource.summary.metadata",
            lambda: StaticResourceSummary.from_dict(summary()).to_metadata().to_dict(),
        )
    )

    alizarin.register_graph(json.dumps(GRAPH))
    resource_text = json.dumps(RESOURCE)
    out.append(("tiles_to_tree", "tree", lambda: alizarin.tiles_to_tree(resource_text)))
    out.append(("cards_to_tree", "tree:cards", lambda: alizarin.cards_to_tree(resource_text)))
    out.append(
        ("batch_tiles_to_trees", "trees:batch", lambda: alizarin.batch_tiles_to_trees(f"[{resource_text}]", True))
    )
    def business_data_refs():
        with open(os.path.join(DATA_DIR, "business-data.json"), "rb") as f:
            return alizarin.ResourceRegistry().load_from_business_data_bytes(f.read())

    out.append(("load_from_business_data_bytes", "business_data:refs", business_data_refs))

    def registry_reads():
        registry = alizarin.ResourceRegistry()
        for name in ["business-data.json", "resource.json"]:
            with open(os.path.join(DATA_DIR, name), "rb") as f:
                registry.load_from_business_data_bytes(f.read())
        public = "0b0b0b0b-0000-4000-8000-000000000003"
        gid = GRAPH["graphid"]
        return {
            "allFull": sorted(r["resourceinstance"]["resourceinstanceid"] for r in registry.get_all_full()),
            # Python spells contains and length `in` and len().
            "contains": [public in registry, "nope" in registry],
            "filtered": registry.get_filtered_tile_values(gid, "name", ["Fort"], "name"),
            "filteredPublic": registry.get_filtered_tile_values(gid, "name", ["Fort"], "name", required_scope="public"),
            "fullIdsForGraph": registry.get_full_ids_for_graph(gid),
            "graphId": registry.get_graph_id(public),
            "isEmpty": registry.is_empty,
            "length": len(registry),
            "memoryStats": registry.memory_stats(),
            "valueIndex": registry.get_value_to_resources_index(gid, "name", True),
        }

    out.append(("registry reads", "registry:reads", registry_reads))

    def populate_caches():
        registry = alizarin.ResourceRegistry()
        registry.merge_from_resources(json.dumps([RESOURCE]), True)
        return registry.populate_caches(json.dumps([RESOURCE]), GRAPH["graphid"])

    def resolve_path():
        from alizarin.instance_wrapper import RustResourceInstanceWrapperCore

        alizarin.PyResourceModelWrapper(GRAPH["graphid"], True)
        return RustResourceInstanceWrapperCore(GRAPH["graphid"]).resolve_path("part")

    out.append(("ResourceRegistry.populate_caches", "populate_caches", populate_caches))
    out.append(("resolve_path", "resolve_path:part", resolve_path))

    def populate_maps():
        from alizarin.instance_wrapper import RustResourceInstanceWrapperCore

        alizarin.PyResourceModelWrapper(GRAPH["graphid"], True)
        core = RustResourceInstanceWrapperCore(GRAPH["graphid"])
        core.load_tiles_from_resource(json.dumps(RESOURCE))
        ids = sorted({tile["nodegroup_id"] for tile in RESOURCE["tiles"]})
        result = core.populate(False, ids, GRAPH["root"]["alias"])
        return {"allNodegroupsMap": result.get_nodegroups_map(), "allValuesMap": result.all_values_map}

    out.append(("populate maps", "populate:maps", populate_maps))

    def instance_to_json():
        from alizarin.instance_wrapper import RustResourceInstanceWrapperCore

        alizarin.PyResourceModelWrapper(GRAPH["graphid"], True)
        core = RustResourceInstanceWrapperCore(GRAPH["graphid"])
        core.load_tiles_from_resource(json.dumps(RESOURCE))
        return core.to_json()

    out.append(("instance wrapper to_json", "instance:toJson", instance_to_json))

    alizarin.register_graph(json.dumps(NESTED_GRAPH))
    nested_text = json.dumps(NESTED_RESOURCE)
    out.append(("tiles_to_tree (nested)", "nested:tree", lambda: alizarin.tiles_to_tree(nested_text)))

    def nested_instance_to_json():
        from alizarin.instance_wrapper import RustResourceInstanceWrapperCore

        alizarin.PyResourceModelWrapper(NESTED_GRAPH["graphid"], True)
        core = RustResourceInstanceWrapperCore(NESTED_GRAPH["graphid"])
        core.load_tiles_from_resource(nested_text)
        return core.to_json()

    out.append(("instance wrapper to_json (nested)", "nested:instance:toJson", nested_instance_to_json))

    alizarin.register_graph(json.dumps(MONUMENT_GRAPH))
    out.append(
        (
            "tiles_to_tree (Monument)",
            "monument:tree",
            lambda: [alizarin.tiles_to_tree(json.dumps(r)) for r in MONUMENT_RESOURCES],
        )
    )

    def monument_orphans_to_json():
        from alizarin.instance_wrapper import RustResourceInstanceWrapperCore

        alizarin.PyResourceModelWrapper(MONUMENT_GRAPH["graphid"], True)
        core = RustResourceInstanceWrapperCore(MONUMENT_GRAPH["graphid"])
        core.load_tiles_from_resource(json.dumps(MONUMENT_RESOURCES[1]))
        return core.to_json()

    out.append(("instance wrapper to_json (Monument's orphans)", "monument:instance:toJson", monument_orphans_to_json))

    # Arches' own test exports, by case: each resource's tree, and its
    # descriptors as a batch merge recomputes them.
    def upstream(route):
        by_case = {}
        for name in UPSTREAM_CASES:
            graph = load(f"../arches-upstream/{name}/graph.json")["graph"][0]
            alizarin.register_graph(json.dumps(graph))
            with open(os.path.join(DATA_DIR, f"../arches-upstream/{name}/business_data.json"), encoding="utf-8") as f:
                by_case[name] = route(f.read())
        return by_case

    def upstream_trees(data):
        return [alizarin.tiles_to_tree(json.dumps(r)) for r in json.loads(data)["business_data"]["resources"]]

    def upstream_descriptors(data):
        merged = alizarin.batch_merge_resources([data], True, False)
        return [r["resourceinstance"]["descriptors"] for r in merged["resources"]]

    out.append(("tiles_to_tree (Arches' exports)", "upstream:tree", lambda: upstream(upstream_trees)))
    out.append(
        ("batch_merge_resources descriptors (Arches' exports)", "upstream:descriptors", lambda: upstream(upstream_descriptors))
    )

    def model_lookups():
        # Through the ORM's model wrapper, which takes its rules from core.
        from alizarin.model_wrapper import ResourceModelWrapper

        model = ResourceModelWrapper.from_graph_id(GRAPH["graphid"], True)
        native = model._rust_model
        nodes = GRAPH["nodes"]
        ids = model.get_nodegroup_ids()
        assert native.get_nodegroup_ids() == ids
        return {
            "childNodeAliases": {n["nodeid"]: list(model.get_child_nodes(n["nodeid"])) for n in nodes},
            "nodeIdFromAlias": {n["alias"]: native.get_node_id_from_alias(n["alias"]) for n in nodes},
            "nodegroupIds": ids,
            "nodegroupNames": {i: model.get_nodegroup_name(i) for i in ids},
            "rootNode": model.get_root_node().nodeid,
        }

    out.append(("ResourceModelWrapper lookups", "model:lookups", model_lookups))

    def model_as_tree():
        from alizarin.model_wrapper import ResourceModelWrapper

        return ResourceModelWrapper.from_graph_id(GRAPH["graphid"], True).as_tree()

    out.append(("ResourceModelWrapper.as_tree", "model:asTree", model_as_tree))

    def markdown_fragments():
        from alizarin.alizarin import render_markdown_fragment

        return [render_markdown_fragment(json.dumps(i)) for i in load("markdown-fragments.json")]

    out.append(("render_markdown_fragment", "markdown:fragments", markdown_fragments))

    # A render tree with every leaf kind, against the registered graph, as
    # core's test: a template per kind, a leaf with its own url (it wins)
    # and a markup leaf.
    render_options = {
        "templates": {
            "resource": {"*": "/resource/{id}"}, "node": "/node/{alias}",
            "concept": "/concept", "domainValue": "/domain_value", "geojson": "/geojson",
        },
        "resourceId": "eeeeeeee-1111-2222-3333-444444444444",
    }

    def markdown_tree():
        from alizarin.alizarin import render_markdown_tree

        tree = json.dumps(load("render-tree.json"))
        return render_markdown_tree(tree, GRAPH["graphid"], render_options)

    def flat_markdown_tree():
        from alizarin.alizarin import render_flat_markdown_tree

        tree = json.dumps(load("render-tree.json"))
        return render_flat_markdown_tree(tree, GRAPH["graphid"], render_options)

    out.append(("render_markdown_tree", "render:markdown_tree", markdown_tree))
    out.append(("render_flat_markdown_tree", "render:flat_markdown_tree", flat_markdown_tree))

    def elements_tree():
        from alizarin.alizarin import render_elements_tree

        tree = json.dumps(load("render-tree.json"))
        return render_elements_tree(tree, GRAPH["graphid"], render_options)

    out.append(("render_elements_tree", "render:elements_tree", elements_tree))

    # A resource's JSON with no model wrapper, as core's test.
    def rendered_resource(options):
        from alizarin.alizarin import render_resource

        return lambda: render_resource(json.dumps(load("resource.json")), GRAPH["graphid"], options)

    out.append(("render_resource", "render:resource", rendered_resource(None)))
    out.append(("render_resource", "render:resource_flat_markdown", rendered_resource({
        "format": "flat_markdown", "language": "ga", "templates": {"node": "/node/{alias}"},
    })))
    out.append(("render_resource", "render:resource_elements", rendered_resource({
        "format": "elements", "language": "ga", "element_prefix": "her",
    })))

    def id_for_key():
        from alizarin.alizarin import resource_id_for_key

        return resource_id_for_key(GRAPH["graphid"], "ráth-mór")

    out.append(("resource_id_for_key", "resource:id_for_key", id_for_key))

    def reference():
        from alizarin.alizarin import RegistryHandle, resource_reference

        entry = load("reference-entry.json")
        return [resource_reference(entry, language, RegistryHandle()) for language in ("ga", "en")]

    out.append(("resource_reference", "resource:reference", reference))

    def links():
        from alizarin.alizarin import resource_links

        graph_id = alizarin.register_graph(json.dumps(load("links-graph.json")))
        return resource_links(json.dumps(load("links-resource.json")), graph_id)

    out.append(("resource_links", "resource:links", links))

    def edtf_bounds():
        from alizarin.alizarin import quantize_edtf

        return [quantize_edtf(value) for value in load("edtf-values.json")]

    out.append(("quantize_edtf", "edtf:bounds", edtf_bounds))

    def model_permissions():
        # Deny by default, a grouping node's alias and the root, as core's;
        # then back to allow-all for the routes after.
        from alizarin.model_wrapper import ResourceModelWrapper

        model = ResourceModelWrapper.from_graph_id(GRAPH["graphid"], True)
        model.set_default_allow_all_nodegroups(False)
        model.set_permitted_nodegroups(
            {"": True, "part": {"path": ".data.0a0a0a0a-0000-4000-8000-000000000022", "allowed": ["b", "a"]}}
        )
        try:
            return model.get_permitted_nodegroups()
        finally:
            model.set_permitted_nodegroups({})
            model.set_default_allow_all_nodegroups(True)

    out.append(("ResourceModelWrapper permissions", "model:permissions", model_permissions))
    out.append(
        (
            "build_prebuild_export",
            "export:prebuild",
            lambda: alizarin.build_prebuild_export("http://localhost/", [GRAPH["graphid"]]),
        )
    )

    # Built from input, as the WASM constructors and NAPI's createStatic* build them.
    for node in GRAPH["nodes"]:
        out.append(
            ("construct_static(node)", f"node:{node['alias']}", lambda node=node: alizarin.construct_static("node", node))
        )
    out.append(("construct_static(resource)", "resource:constructed", lambda: alizarin.construct_static("resource", RESOURCE)))
    with open(os.path.join(DATA_DIR, "business-data.json"), encoding="utf-8") as f:
        business_data_text = f.read()
    out.append(
        (
            "summaries_from_business_data_json",
            "business_data:summaries",
            lambda: alizarin.summaries_from_business_data_json(business_data_text),
        )
    )
    out.append(
        (
            "resources_from_business_data_json",
            "business_data:resources",
            lambda: alizarin.resources_from_business_data_json(business_data_text),
        )
    )
    # Trees back to tiles (a tile namespace fixes the ids), and merging.
    tile_namespace = "0d0d0d0d-0000-4000-8000-000000000001"
    resource_id = RESOURCE["resourceinstance"]["resourceinstanceid"]
    tree_text = lambda: json.dumps(alizarin.tiles_to_tree(resource_text))  # noqa: E731
    out.append(
        (
            "tree_to_tiles",
            "tiles:tree",
            lambda: alizarin.tree_to_tiles(
                tree_text(), GRAPH["graphid"], resource_id, strict=True, tile_namespace=tile_namespace
            ),
        )
    )
    out.append(
        (
            "batch_trees_to_tiles",
            "tiles:batch",
            lambda: alizarin.batch_trees_to_tiles(
                f"[{tree_text()}]", GRAPH["graphid"], strict=True, resolve_markers=False, tile_namespace=tile_namespace
            ),
        )
    )
    # Not strict, a value that can't be coerced is left out, with a warning.
    out.append(
        (
            "batch_trees_to_tiles (not strict)",
            "tiles:batch:dropped",
            lambda: alizarin.batch_trees_to_tiles(
                DROPPED_TREES, GRAPH["graphid"], strict=False, resolve_markers=False, tile_namespace=tile_namespace
            ),
        )
    )
    def iterated():
        # Python's iterator converts each tree as tree_to_tiles does.
        items = list(alizarin.TreeToTilesIterator([tree_text()], GRAPH["graphid"], tile_namespace=tile_namespace))
        assert [item["error"] for item in items] == [None]
        return {"business_data": {"resources": [items[0]["resource"]]}}

    out.append(("TreeToTilesIterator", "tiles:tree", iterated))
    def ids():
        # Deterministic ids from fixed inputs, in the CSV fixtures' namespace.
        alizarin.set_rdm_namespace("https://example.org/parity")
        try:
            collection = alizarin.generate_collection_uuid("Name Types")
            concept = alizarin.generate_concept_uuid(collection, "Preferred Name")
            return {
                "collection": collection,
                "concept": concept,
                "labels": alizarin.labels_to_deterministic_string({"en": "Fort", "ga": "Ráth"}),
                "namespace": alizarin.parse_rdm_namespace("https://example.org/parity"),
                "uuidV5": alizarin.generate_uuid_v5("node", "g1", "name"),
                "value": alizarin.generate_value_uuid(concept, "Preferred Name", "en"),
            }
        finally:
            alizarin.clear_rdm_namespace()

    out.append(("rdm namespace ids", "ids", ids))
    # RDM cache lookups over collection.json, on a cache and the global cache.
    with open(os.path.join(DATA_DIR, "collection.json"), encoding="utf-8") as f:
        collection = json.load(f)
    cid, monument, fort = (
        "parity-collection",
        "c0000000-0000-4000-8000-000000000001",
        "c0000000-0000-4000-8000-000000000002",
    )

    def rdm_cache():
        cache = alizarin.RustRdmCache()
        cache.add_collection_from_json(cid, json.dumps(collection["concepts"]))
        return cache

    def rdm():
        cache = rdm_cache()
        return {
            "collectionIds": cache.get_collection_ids(),
            # Python gives a concept object; its dict is core's serialisation.
            "concept": cache.lookup_concept(cid, fort).to_dict(),
            "conceptIdForValue": cache.get_concept_id_for_value(cid, "v0000000-0000-4000-8000-000000000004"),
            "invalidValue": cache.validate_value(cid, "nope"),
            "labelEn": cache.lookup_label(cid, fort, "en"),
            "labelGa": cache.lookup_label(cid, fort, "ga"),
            "labelMissing": cache.lookup_label(cid, "nope", "en"),
            "parent": cache.get_parent_id(cid, fort),
            "topParent": cache.get_parent_id(cid, monument),
            "validValue": cache.validate_value(cid, "v0000000-0000-4000-8000-000000000003"),
            "value": cache.lookup_value(cid, "v0000000-0000-4000-8000-000000000004"),
        }

    def rdm_global():
        alizarin.set_global_rdm_cache(rdm_cache())
        try:
            return {
                "has": alizarin.has_global_rdm_cache(),
                "collectionIds": alizarin.global_rdm_get_collection_ids(),
                "hasCollection": alizarin.global_rdm_has_collection(cid),
                "label": alizarin.global_rdm_lookup_label(cid, fort, "ga"),
                "parent": alizarin.global_rdm_get_parent_id(cid, fort),
                "removed": alizarin.remove_from_global_rdm_cache(cid),
                "removedAgain": alizarin.remove_from_global_rdm_cache(cid),
                "hasCollectionAfter": alizarin.global_rdm_has_collection(cid),
            }
        finally:
            alizarin.clear_global_rdm_cache()

    out.append(("RdmCache lookups", "rdm", rdm))
    out.append(("global RDM cache", "rdm:global", rdm_global))

    # Collection editing, on a cache and then the global cache, as core's.
    colours, skos_id = "c0c0c0c0-0000-4000-8000-000000000001", "c1c1c1c1-0000-4000-8000-000000000001"
    with open(os.path.join(DATA_DIR, "skos-collection.json"), encoding="utf-8") as f:
        skos_json = f.read()

    def edited_cache():
        cache = alizarin.RustRdmCache()
        cache.add_collection({"id": colours, "name": "Colours", "concepts": []})
        added = cache.update_collection(colours, ["Red", {"en": "Green", "ga": "Glas"}, " Red "])
        added_nested = cache.update_collection_nested(colours, {"Zebra": {"Stripes": None, "Mane": None}, "Ant": None})
        red = cache.lookup_by_label(colours, "red")
        skos_dropped = cache.load_collection_json(skos_json)
        return cache, added, added_nested, red, skos_dropped

    out.append(("SKOS collection JSON read", "skos:read", lambda: alizarin.read_skos_collection_json(skos_json)))

    def rdm_editing():
        cache, added, added_nested, red, skos_dropped = edited_cache()
        # Python gives collection and concept objects; their dicts are core's
        # serialisation, and search's pairs are tuples.
        return {
            "added": added,
            "addedNested": added_nested,
            "skosDropped": skos_dropped,
            "allByLabel": [c.to_dict() for c in cache.lookup_all_by_label(colours, "Red")],
            "byLabel": cache.lookup_by_label(colours, "glas").to_dict(),
            "collection": cache.get_collection(colours).to_dict(),
            "collectionIds": cache.get_collection_ids(),
            "search": [[cid, c.to_dict()] for cid, c in cache.search_all("an", None)],
            "skos": cache.get_collection(skos_id).to_dict(),
            "validConcept": [cache.validate_concept(colours, red.id), cache.validate_concept(colours, "nope")],
        }

    def rdm_global_editing():
        cache, _, _, red, _ = edited_cache()
        alizarin.set_global_rdm_cache(cache)
        try:
            return {
                "updated": alizarin.update_collection_in_global_rdm_cache(colours, ["Blue", "Red"]),
                "updatedNested": alizarin.update_collection_nested_in_global_rdm_cache(colours, {"Zebra": {"Hooves": None}}),
                "value": alizarin.global_rdm_lookup_value(colours, red.to_dict()["pref_label"]["en"]["id"]),
                "prefLabel": alizarin.global_rdm_concept_pref_label(colours, red.id, "ga"),
                "skosAdded": alizarin.add_to_global_rdm_cache_from_skos_json(skos_json),
                "composed": alizarin.compose_collections_in_global_rdm_cache(
                    "c2c2c2c2-0000-4000-8000-000000000001", [colours, skos_id], "Composed"
                ),
                "composedFromCsv": alizarin.compose_collections_from_csv_in_global_rdm_cache(
                    "target,sources,name\n"
                    "c3c3c3c3-0000-4000-8000-000000000001,c2c2c2c2-0000-4000-8000-000000000001,Again\n"
                ),
                "collectionIds": alizarin.get_global_rdm_cache().get_collection_ids(),
            }
        finally:
            alizarin.clear_global_rdm_cache()

    out.append(("RdmCache editing", "rdm:editing", rdm_editing))
    out.append(("global RDM cache editing", "rdm:globalEditing", rdm_global_editing))
    # A graph and its business data built from CSVs.
    def csv(name):
        with open(os.path.join(DATA_DIR, "csv", name), encoding="utf-8") as f:
            return f.read()

    def csv_graph():
        return json.loads(
            alizarin.build_graph_from_model_csvs(
                csv("graph.csv"), csv("nodes.csv"), csv("collections.csv"), "https://example.org/parity"
            )
        )

    def csv_business_data():
        built = csv_graph()
        return json.loads(
            alizarin.build_resources_from_business_csv(
                csv("business.csv"),
                json.dumps(built["graph"]),
                json.dumps(built["collections"]),
                uuid_namespace=tile_namespace,
            )
        )

    out.append(("build_graph_from_model_csvs", "csv:graph", csv_graph))
    out.append(
        (
            "validate_model_csvs",
            "csv:diagnostics",
            lambda: json.loads(alizarin.validate_model_csvs(csv("graph.csv"), csv("nodes.csv"), csv("collections.csv"))),
        )
    )

    # Graphs built from instructions, unstamped; then the CSV one registered and
    # read back through the registry, as core's.
    def data(name):
        with open(os.path.join(DATA_DIR, name), encoding="utf-8") as f:
            return f.read()

    def from_csv():
        return alizarin.build_graph_from_csv(data("graph-instructions.csv"), skip_publication=True)

    def graph_registry():
        graph_id = alizarin.register_graph(from_csv())
        schema = alizarin.get_graph_schema(graph_id)
        alizarin.override_descriptor_template(graph_id, "name", "<Name>")
        return {
            "exported": alizarin.export_graphs([graph_id]),
            "id": graph_id,
            "json": alizarin.get_graph_json(graph_id),
            "registered": graph_id in alizarin.get_registered_graph_ids(),
            "schema": schema,
        }

    out.append(("build_graph_from_csv", "graph:fromCsv", lambda: json.loads(from_csv())))
    out.append(
        (
            "build_graph_from_instructions",
            "graph:fromInstructions",
            lambda: json.loads(alizarin.build_graph_from_instructions(data("graph-instructions.json"))),
        )
    )
    out.append(("graph registry", "graph:registry", graph_registry))
    out.append(
        (
            "build_tree_from_tiles",
            "tree:fromTiles",
            lambda: alizarin.build_tree_from_tiles(
                json.dumps(RESOURCE["tiles"]),
                RESOURCE["resourceinstance"]["resourceinstanceid"],
                GRAPH["graphid"],
            ),
        )
    )

    # A tree's concept labels to tiles, each datatype resolving its own in the
    # node's collection (the global RDM cache's); then the tiles loaded back as
    # JSON and checked, clean and with person_type holding name_type's value.
    def concept_tiles():
        built = csv_graph()
        graph_id = alizarin.register_graph(json.dumps(built["graph"]))
        alizarin.clear_global_rdm_cache()
        alizarin.add_to_global_rdm_cache_from_skos_json(json.dumps(built["collections"]))
        try:
            tree = {
                "resourceinstanceid": "0c0c0c0c-0000-4000-8000-000000000001",
                "person_type": "Historical Figure",
                "names": [{"name_value": "John Smith", "name_type": "Preferred Name"}],
            }
            tiles = alizarin.tree_to_tiles(
                json.dumps(tree),
                graph_id,
                tree["resourceinstanceid"],
                strict=True,
                tile_namespace=tile_namespace,
            )
            business = json.loads(json.dumps(tiles))
            clean = alizarin.validate_concept_values(json.dumps(business), graph_id)
            node_id = {n["alias"]: n["nodeid"] for n in built["graph"]["nodes"] if n.get("alias")}
            person_type, name_type = node_id["person_type"], node_id["name_type"]
            resource_tiles = business["business_data"]["resources"][0]["tiles"]
            name_value = next(t["data"][name_type] for t in resource_tiles if name_type in t["data"])
            for t in resource_tiles:
                if person_type in t["data"]:
                    t["data"][person_type] = name_value
            wrong = alizarin.validate_concept_values(json.dumps(business), graph_id)
            return tiles, {"clean": clean, "wrong": wrong}
        finally:
            alizarin.clear_global_rdm_cache()

    out.append(("tree_to_tiles (concepts)", "tree:conceptTiles", lambda: concept_tiles()[0]))

    # The value cache of a resource with concepts and related resources (the
    # fixture resource, held, and one not): populate_caches' and an instance
    # wrapper's (the ORM's get_value_cache), one table, as core's.
    def cached_resource():
        from alizarin.instance_wrapper import RustResourceInstanceWrapperCore

        built = csv_graph()
        graph_id = alizarin.register_graph(json.dumps(built["graph"]))
        alizarin.clear_global_rdm_cache()
        alizarin.add_to_global_rdm_cache_from_skos_json(json.dumps(built["collections"]))
        try:
            tree = {
                "resourceinstanceid": "0c0c0c0c-0000-4000-8000-000000000002",
                "person_type": "Historical Figure",
                "occupations": ["Fictional Character", "Historical Figure"],
                "related_place": [{"resourceId": "0b0b0b0b-0000-4000-8000-000000000001"}],
                "related_people": [
                    {"resourceId": "0b0b0b0b-0000-4000-8000-000000000001"},
                    {"resourceId": "0d0d0d0d-0000-4000-8000-000000000009"},
                ],
            }
            tiles = alizarin.tree_to_tiles(
                json.dumps(tree),
                graph_id,
                tree["resourceinstanceid"],
                strict=True,
                tile_namespace=tile_namespace,
            )
            resources = json.loads(json.dumps(tiles))["business_data"]["resources"]
            registry = alizarin.ResourceRegistry()
            registry.merge_from_resources(json.dumps([RESOURCE]), True, True)
            populated = registry.populate_caches(json.dumps(resources), graph_id, False, False, False)
            # The instance wrapper reads through the graph's model.
            alizarin.PyResourceModelWrapper(graph_id, True)
            core = RustResourceInstanceWrapperCore(graph_id)
            core.load_tiles_from_resource(json.dumps(resources[0]))
            return populated, core.value_cache(registry, None)["cache"]
        finally:
            alizarin.clear_global_rdm_cache()

    out.append(("ResourceRegistry.populate_caches (value cache)", "cache:populated", lambda: cached_resource()[0]))
    out.append(("RustResourceInstanceWrapperCore.value_cache", "cache:value", lambda: cached_resource()[1]))

    def multicard_descriptors():
        # The tree under a graph whose descriptors are a multicard function's.
        overlay = load("multicard-function.json")
        multicard = {**GRAPH, "graphid": overlay["graphid"], "functions_x_graphs": overlay["functions_x_graphs"]}
        graph_id = alizarin.register_graph(json.dumps(multicard))
        tiles = alizarin.tree_to_tiles(tree_text(), graph_id, resource_id, strict=True, tile_namespace=tile_namespace)
        return tiles["business_data"]["resources"][0]["resourceinstance"]["descriptors"]

    out.append(("tree_to_tiles (multicard descriptors)", "descriptors:multicard", multicard_descriptors))

    def multicard_descriptors_by_language():
        # In the languages the process asks for
        alizarin.set_descriptor_languages(["en", "ga"])
        try:
            return multicard_descriptors()
        finally:
            alizarin.set_descriptor_languages(["en"])

    out.append(
        (
            "tree_to_tiles (multicard descriptors, en and ga)",
            "descriptors:multicard:languages",
            multicard_descriptors_by_language,
        )
    )
    out.append(("validate_concept_values", "concepts:validation", lambda: concept_tiles()[1]))
    out.append(
        (
            "build_alias_to_collection_map",
            "labels:aliasMap",
            lambda: alizarin.build_alias_to_collection_map(json.dumps(csv_graph()["graph"])),
        )
    )

    def needed_collections():
        tree = {"person_type": "Historical Figure", "names": [{"name_value": "John Smith", "name_type": "Preferred Name"}]}
        alias_map = alizarin.build_alias_to_collection_map(json.dumps(csv_graph()["graph"]))
        return alizarin.find_needed_collections(json.dumps(tree), alias_map)

    out.append(("find_needed_collections", "labels:neededCollections", needed_collections))

    def collections_for_tree():
        tree = {"person_type": "Historical Figure", "names": [{"name_value": "John Smith", "name_type": "Preferred Name"}]}
        graph_id = alizarin.register_graph(json.dumps(csv_graph()["graph"]))
        return alizarin.collections_for_tree(json.dumps(tree), graph_id)

    out.append(("collections_for_tree", "labels:neededCollections", collections_for_tree))
    out.append(("build_resources_from_business_csv", "csv:business_data", csv_business_data))

    # A load that succeeds with warnings returns them.
    def csv_business_data_warnings():
        built = csv_graph()
        return json.loads(
            alizarin.build_resources_from_business_csv(
                csv("business-warnings.csv"),
                json.dumps(built["graph"]),
                json.dumps(built["collections"]),
                strict_concepts=False,
                uuid_namespace=tile_namespace,
            )
        )

    out.append(("build_resources_from_business_csv(warnings)", "csv:business_data:warnings", csv_business_data_warnings))
    layer_text = json.dumps(LAYER)
    out.append(("merge_resources", "merged", lambda: alizarin.merge_resources(f"[{resource_text},{layer_text}]")))
    out.append(
        (
            "batch_merge_resources",
            "merged:batch",
            lambda: alizarin.batch_merge_resources([resource_text, layer_text], False, False),
        )
    )
    out.append(
        (
            "streamed_merge_from_files",
            "merged:streamed",
            lambda: alizarin.streamed_merge_from_files(
                [os.path.join(DATA_DIR, name) for name in ("resource.json", "resource-layer.json")],
                1,
                False,
                False,
            ),
        )
    )
    out.append(("summary_to_metadata", "resource.summary.metadata", lambda: alizarin.summary_to_metadata(summary())))
    out.append(
        ("static_resource_from_summary", "resource.from_summary", lambda: alizarin.static_resource_from_summary(summary()))
    )
    for tile in RESOURCE["tiles"]:
        out.append(
            (
                f"StaticTile({tile['tileid']})",
                f"tile:{tile['tileid']}",
                lambda tile=tile: StaticTile.from_dict(tile).to_dict(),
            )
        )
    out.append(
        (
            "StaticTile(empty)",
            "tile:empty",
            lambda: StaticTile(
                tileid=None,
                nodegroup_id=RESOURCE["tiles"][0]["nodegroup_id"],
                resourceinstance_id=RESOURCE["resourceinstance"]["resourceinstanceid"],
                data={},
            ).to_dict(),
        )
    )
    out.append(
        (
            "compose_resource_layers",
            "composed",
            lambda: alizarin.compose_resource_layers(json.dumps([LAYER, RESOURCE]), json.dumps(GRAPH), "[]", False),
        )
    )
    # A single-valued group under another, across three layers with their own
    # tile ids, as in output_parity_test.rs.
    out.append(
        (
            "compose_resource_layers(nested single)",
            "composed:nestedSingle",
            lambda: alizarin.compose_resource_layers(
                json.dumps(load("nested-single-layers.json")),
                json.dumps(load("nested-single-graph.json")["graph"][0]),
                "[]",
                False,
            ),
        )
    )
    # Lifecycles: the base is Active and the layer copy Draft, so the composed
    # resource is a Conflict.
    lifecycle = json.dumps(GRAPH["resource_instance_lifecycle"])

    def composed():
        return json.dumps(
            alizarin.compose_resource_layers(json.dumps([LAYER, RESOURCE]), json.dumps(GRAPH), "[]", False)["resource"]
        )

    out += [
        (
            "resource_lifecycle_state",
            "lifecycle:state",
            lambda: alizarin.resource_lifecycle_state(json.dumps(RESOURCE), lifecycle),
        ),
        (
            "resource_lifecycle_state(composed)",
            "lifecycle:state:composed",
            lambda: alizarin.resource_lifecycle_state(composed(), lifecycle),
        ),
        (
            "resource_lifecycle_state(no lifecycle)",
            "lifecycle:state:none",
            lambda: alizarin.resource_lifecycle_state(json.dumps(RESOURCE), "null"),
        ),
        (
            "transition_resource_lifecycle",
            "lifecycle:transition",
            lambda: alizarin.transition_resource_lifecycle(json.dumps(RESOURCE), lifecycle, RETIRED),
        ),
        (
            "transition_resource_lifecycle(composed, non-strict)",
            "lifecycle:transition:resolve",
            lambda: alizarin.transition_resource_lifecycle(composed(), lifecycle, ACTIVE, strict=False),
        ),
    ]

    # Realigning: `part_label` becomes a term by a decided map and `part` one
    # tile; a partial map leaves its value undecided.
    from alizarin.alizarin import (
        apply_tile_transform,
        orphaned_tiles,
        plan_realignment,
        propose_concept_map,
        undecided_values,
    )

    requests = load("realign-request.json")

    def plan(request):
        return plan_realignment(json.dumps({"graph": [GRAPH]}), json.dumps(request))

    with open(os.path.join(DATA_DIR, "collection.json"), encoding="utf-8") as f:
        collection_json = f.read()
    collections_json = f"[{collection_json}]"
    propose_values = '["fort", {"ga": {"value": "Ráth", "direction": "ltr"}}, ["Monument", "Fort"], "Castle"]'

    def concepts():
        # Term lists in the same steps: Monument relabelled, Castle added,
        # Fort deleted and its values Castle's
        return plan_realignment(
            json.dumps({"graph": [GRAPH]}), json.dumps(requests["concepts"]), collections_json=collections_json
        )

    out += [
        ("plan_realignment", "realign:plan", lambda: plan(requests["decided"])),
        (
            "apply_tile_transform",
            "realign:apply",
            lambda: apply_tile_transform(json.dumps(RESOURCE), json.dumps(plan(requests["decided"])["transform"])),
        ),
        # A move: `name`'s group under a new `place` group (renumbered), and
        # `part_label`'s values into new `place` tiles
        ("plan_realignment(move)", "realign:move:plan", lambda: plan(requests["move"])["transform"]),
        (
            "apply_tile_transform(move)",
            "realign:move:apply",
            lambda: apply_tile_transform(json.dumps(RESOURCE), json.dumps(plan(requests["move"])["transform"])),
        ),
        (
            "apply_tile_transform(move, empty context)",
            "realign:move:apply",
            lambda: apply_tile_transform(
                json.dumps(RESOURCE), json.dumps(plan(requests["move"])["transform"]), context_json="[]"
            ),
        ),
        # A conversion: `part_label` to plain text, its English
        ("plan_realignment(convert)", "realign:convert:plan", lambda: plan(requests["convert"])["transform"]),
        (
            "apply_tile_transform(convert)",
            "realign:convert:apply",
            lambda: apply_tile_transform(json.dumps(RESOURCE), json.dumps(plan(requests["convert"])["transform"])),
        ),
        # A merge: `name` into the `part_label` list, as an entry of its own
        ("plan_realignment(merge)", "realign:merge:plan", lambda: plan(requests["merge"])["transform"]),
        (
            "apply_tile_transform(merge)",
            "realign:merge:apply",
            lambda: apply_tile_transform(json.dumps(RESOURCE), json.dumps(plan(requests["merge"])["transform"])),
        ),
        (
            "plan_realignment(concepts)",
            "realign:concepts:plan",
            lambda: {key: concepts()[key] for key in ("collections", "transform")},
        ),
        (
            "apply_tile_transform(concepts)",
            "realign:concepts:apply",
            lambda: apply_tile_transform(json.dumps(RESOURCE), json.dumps(concepts()["transform"])),
        ),
        # The check for orphans: only the child under a tile that isn't there
        ("orphaned_tiles", "orphans", lambda: orphaned_tiles(json.dumps(load("orphans.json")))),
        # A proposed Map into collection.json: by English and Irish label, a
        # list, and a term nothing matches (the same literal as the Rust test's)
        (
            "propose_concept_map",
            "realign:propose",
            lambda: propose_concept_map(propose_values, collection_json, "en"),
        ),
        (
            "undecided_values",
            "realign:undecided",
            lambda: undecided_values(json.dumps(RESOURCE), json.dumps(plan(requests["partial"])["transform"])),
        ),
    ]

    # A node's identity: its definition and fingerprint, the id `AddNode`
    # gives an alias, and the id a graft gives a branch item.
    from alizarin.alizarin import added_node_id, grafted_id, node_definition, node_definition_fingerprint

    graph_json = json.dumps({"graph": [GRAPH]})
    out += [
        ("node_definition", "identity:definition", lambda: node_definition(graph_json, "part_label")),
        ("node_definition(missing)", "identity:definition:none", lambda: node_definition(graph_json, "no_such_node")),
        (
            "node_definition_fingerprint",
            "identity:fingerprint",
            lambda: node_definition_fingerprint(json.dumps(node_definition(graph_json, "part_label"))),
        ),
        ("added_node_id", "identity:added", lambda: added_node_id(GRAPH["graphid"], "part_label")),
        (
            "grafted_id",
            "identity:grafted",
            lambda: grafted_id(
                GRAPH["graphid"],
                "card_x_node_x_widget",
                "0a0a0a0a-0000-4000-8000-000000000a22",
                "0a0a0a0a-0000-4000-8000-000000000a21",
                "copy",
            ),
        ),
    ]
    return out


@pytest.mark.parametrize("route,label,get", routes(), ids=[r[0] for r in routes()])
def test_route_gives_cores_json(route, label, get):
    assert dumped(get()) == GOLDEN[label]


def test_a_streamed_merge_written_to_a_file_holds_the_merged_resources(tmp_path):
    files = [os.path.join(DATA_DIR, name) for name in ("resource.json", "resource-layer.json")]
    out = str(tmp_path / "merged.json")
    written = alizarin.streamed_merge_from_files(files, 1, False, False, out)
    merged = json.loads(GOLDEN["merged:streamed"])
    assert written == {"warnings": merged["warnings"], "output_path": out}
    with open(out, encoding="utf-8") as f:
        assert dumped(json.load(f)["business_data"]["resources"]) == dumped(merged["resources"])


def test_a_layer_namespace_that_is_no_uuid_is_an_error():
    csv_text = "ResourceID\nfort-1"
    with pytest.raises(Exception, match="'layer-a' is not a UUID"):
        alizarin.build_resources_from_business_csv(
            csv_text, json.dumps(GRAPH), "[]", uuid_namespace="layer-a"
        )
    built = json.loads(alizarin.build_resources_from_business_csv(csv_text, json.dumps(GRAPH), "[]"))
    assert len(built["business_data"]["resources"]) == 1


def test_lifecycle_transition_is_strict_unless_asked_otherwise():
    lifecycle = json.dumps(GRAPH["resource_instance_lifecycle"])
    draft = json.loads(json.dumps(RESOURCE))
    del draft["resourceinstance"]["resource_instance_lifecycle_state_id"]  # initial: Draft
    with pytest.raises(ValueError, match="not permitted"):
        alizarin.transition_resource_lifecycle(json.dumps(draft), lifecycle, RETIRED)
    result = alizarin.transition_resource_lifecycle(json.dumps(draft), lifecycle, RETIRED, strict=False)
    assert result["event"]["to"] == RETIRED
