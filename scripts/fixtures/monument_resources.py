"""Make tests/data/monument/business_data.json: resources against the real
Monument graph (arches-her, tests/data/models/Monument.json), with made-up
values in each datatype's Arches shape (PARITY-RESEARCH.md, B-6).

  full     a tile for every nodegroup, every data node filled
  orphans  geometry and two of its children with no location_data tile
           (parenttile_id null), as in Heritage Item exports (B-13)
  sparse   names only

Ids are uuid5, so the output is the same on every run:
  python3 scripts/fixtures/monument_resources.py
"""

import json
import pathlib
import uuid

ROOT = pathlib.Path(__file__).resolve().parents[2]
GRAPH = ROOT / "tests" / "data" / "models" / "Monument.json"
OUT = ROOT / "tests" / "data" / "monument" / "business_data.json"
NS = uuid.UUID("5d0c8a7e-3f43-4c47-9a61-0e2b1a6c9f10")


def uid(*parts):
    return str(uuid.uuid5(NS, "/".join(parts)))


def value(node, resource, tile_ids):
    datatype, alias = node["datatype"], node["alias"]
    config = node.get("config") or {}
    if datatype == "string":
        return {"en": {"value": f"{alias} of {resource}", "direction": "ltr"}}
    if datatype == "number":
        return 42
    if datatype == "date":
        return "1850-06-01"
    if datatype == "edtf":
        return "1850/1900"
    if datatype == "url":
        return {"url": f"https://example.org/{alias}", "url_label": alias}
    if datatype == "domain-value":
        return config["options"][0]["id"]
    if datatype == "node-value":
        return tile_ids.get(config["nodeid"])
    if datatype == "bngcentrepoint":
        return "TQ3000080000"
    if datatype in ("resource-instance", "resource-instance-list"):
        return [
            {
                "resourceId": uid("related", alias),
                "ontologyProperty": "",
                "inverseOntologyProperty": "",
            }
        ]
    if datatype == "reference":
        item = uid("item", alias)
        return [
            {
                "uri": f"https://example.org/list-item/{item}",
                "list_id": config["controlledList"],
                "labels": [
                    {
                        "id": uid("label", alias),
                        "value": f"{alias} label",
                        "language_id": "en",
                        "valuetype_id": "prefLabel",
                        "list_item_id": item,
                    }
                ],
            }
        ]
    if datatype == "geojson-feature-collection":
        return {
            "type": "FeatureCollection",
            "features": [
                {
                    "id": uid("feature", alias),
                    "type": "Feature",
                    "properties": {},
                    "geometry": {"type": "Point", "coordinates": [-0.1276, 51.5072]},
                }
            ],
        }
    if datatype == "file-list":
        return [
            {
                "name": f"{alias}.jpg",
                "file_id": uid("file", alias),
                "url": f"/files/{alias}.jpg",
                "type": "image/jpeg",
                "size": 1024,
                "status": "uploaded",
                "accepted": True,
                "index": 0,
                "altText": {"en": {"value": alias, "direction": "ltr"}},
            }
        ]
    raise ValueError(f"no value for {datatype} ({alias})")


def resource(graph, name, nodegroup_aliases, parents):
    """Tiles for the named nodegroups; parents maps a nodegroup alias to its
    parent tile's nodegroup alias, or None for an orphan."""
    nodes = {n["nodeid"]: n for n in graph["nodes"]}
    nodegroups = {n["nodegroupid"]: n for n in graph["nodegroups"]}
    by_alias = {nodes[ng]["alias"]: ng for ng in nodegroups}
    resource_id = uid("resource", name)
    tile_ids = {ng: uid("tile", name, nodes[ng]["alias"]) for ng in nodegroups}
    # node-value points at the tile holding the named node
    node_tiles = {n["nodeid"]: tile_ids.get(n["nodegroup_id"]) for n in graph["nodes"]}
    tiles = []
    for alias in nodegroup_aliases:
        ng = by_alias[alias]
        parent = parents.get(alias, "auto")
        if parent == "auto":
            parent_ng = nodegroups[ng].get("parentnodegroup_id")
            parent_tile = tile_ids[parent_ng] if parent_ng else None
        else:
            parent_tile = tile_ids[by_alias[parent]] if parent else None
        data = {
            n["nodeid"]: value(n, name, node_tiles)
            for n in graph["nodes"]
            if n["nodegroup_id"] == ng and n["datatype"] != "semantic"
        }
        tiles.append(
            {
                "tileid": tile_ids[ng],
                "resourceinstance_id": resource_id,
                "nodegroup_id": ng,
                "parenttile_id": parent_tile,
                "sortorder": 0,
                "provisionaledits": None,
                "data": data,
            }
        )
    # As Arches' primary descriptors function writes them: Monument's
    # templates are <Monument Name> and <Description>, and a nodegroup with
    # no tile gives "", which is then "Undefined"
    node = {n["alias"]: n for n in graph["nodes"]}
    title = value(node["monument_name"], name, {})["en"]["value"]
    if "descriptions" in nodegroup_aliases:
        description = value(node["description"], name, {})["en"]["value"]
    else:
        description = "Undefined"
    return {
        "resourceinstance": {
            "resourceinstanceid": resource_id,
            "graph_id": graph["graphid"],
            "name": title,
            "descriptors": {"en": {"name": title, "description": description, "map_popup": description}},
            "legacyid": None,
            "createdtime": "2026-12-05T00:00:00Z",
            "graph_publication_id": graph.get("publication", {}).get("publicationid"),
            "principaluser_id": None,
        },
        "tiles": tiles,
    }


def depth(nodegroups, ng):
    parent = nodegroups[ng].get("parentnodegroup_id")
    return 0 if not parent else 1 + depth(nodegroups, parent)


def main():
    graph = json.loads(GRAPH.read_text())["graph"][0]
    nodes = {n["nodeid"]: n for n in graph["nodes"]}
    nodegroups = {n["nodegroupid"]: n for n in graph["nodegroups"]}
    # parents before children, as Arches exports them
    every = [nodes[ng]["alias"] for ng in sorted(nodegroups, key=lambda ng: (depth(nodegroups, ng), nodes[ng]["alias"]))]
    resources = [
        resource(graph, "full", every, {}),
        resource(
            graph,
            "orphans",
            ["monument_names", "geometry", "capture_scale", "spatial_record_update"],
            {"geometry": None},
        ),
        resource(graph, "sparse", ["monument_names"], {}),
    ]
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps({"business_data": {"resources": resources}}, indent=2, sort_keys=True) + "\n")
    print(f"{OUT.relative_to(ROOT)}: {sum(len(r['tiles']) for r in resources)} tiles")


if __name__ == "__main__":
    main()
