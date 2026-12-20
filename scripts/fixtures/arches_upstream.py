"""Make tests/data/arches-upstream/: Arches' own test exports, graph and
business data, as fixtures for real exports (PARITY-RESEARCH.md, B-6).

The files are from an Arches checkout's tests/fixtures (AGPL-3.0, as
alizarin is). A graph with a node, other than its root, that has no alias
can't be registered, so the graph is given aliases as Arches gives them when
it saves a graph (`Graph.create_node_alias`): the node's name through
`__arches_slugify`, made unique with `_n1`, `_n2`... (`make_name_unique`),
in node order. Every unaliased node gets one, the root included. Such a graph
is written as compact JSON; every other file is copied byte for byte.

`unaccent` is approximated by NFKD without combining marks, which leaves
ligatures (æ, ß) to become "_"; no name in these graphs has one.

  python3 scripts/fixtures/arches_upstream.py ARCHES_CHECKOUT
"""

import json
import pathlib
import re
import shutil
import sys
import unicodedata
from typing import Any

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "tests" / "data" / "arches-upstream"

# name: (graph, business data), under the checkout's tests/fixtures
PAIRS = {
    "resource_export": (
        "resource_graphs/resource_export_test.json",
        "data/json/resource_export_business_data_truth.json",
    ),
    "data_types": (
        "testing_prj/testing_prj/pkg/graphs/resource_models/Data_Type_Model.json",
        "testing_prj/testing_prj/pkg/business_data/Data_Type_Testing_Model_2019-08-15_18-40-35.json",
    ),
    "spatial_views": (
        "resource_graphs/SpatialViews_Test_Model.json",
        "data/json/SpatialViews_Test_Model_Data.json",
    ),
    "jsonld": (
        "jsonld_base/models/test_2_complex_object.json",
        "jsonld_base/data/test_2_instances.json",
    ),
}


def arches_slugify(value: str) -> str:
    """`__arches_slugify` (Arches migration 7787), step for step."""
    value = "".join(
        c for c in unicodedata.normalize("NFKD", value) if not unicodedata.combining(c)
    )
    value = value.lower()
    value = re.sub(r"['\"]+", "", value)
    value = re.sub(r"[^a-z0-9_-]+", "_", value)
    value = re.sub(r"-+$", "", value, count=1)
    return re.sub(r"^-", "", value, count=1)


def make_name_unique(name: str, names_to_check: list[Any], suffix_delimiter: str) -> str:
    """`arches.app.models.utils.make_name_unique`."""
    i = 1
    temp_name = name
    while temp_name in names_to_check:
        temp_name = f"{name}{suffix_delimiter}{i}"
        i += 1
    return temp_name


def add_aliases(graph: dict[str, Any]) -> bool:
    """Alias the graph's unaliased nodes if one but the root has none:
    whether it did."""
    nodes = graph["nodes"]
    root_id = graph["root"]["nodeid"]
    if all(node.get("alias") or node["nodeid"] == root_id for node in nodes):
        return False
    for node in nodes:
        if node.get("alias"):
            continue
        others = [n.get("alias") for n in nodes if n is not node]
        node["alias"] = make_name_unique(arches_slugify(node["name"]), others, "_n")
        node["hascustomalias"] = False
        if node["nodeid"] == root_id:
            graph["root"]["alias"] = node["alias"]
            graph["root"]["hascustomalias"] = False
    return True


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    fixtures = pathlib.Path(sys.argv[1]) / "tests" / "fixtures"
    for name, (graph_path, data_path) in PAIRS.items():
        out = OUT / name
        out.mkdir(parents=True, exist_ok=True)
        exported = json.loads((fixtures / graph_path).read_text(encoding="utf-8"))
        if add_aliases(exported["graph"][0]):
            text = json.dumps(exported, ensure_ascii=False, separators=(",", ":"))
            (out / "graph.json").write_text(text + "\n", encoding="utf-8")
            print(f"{name}: graph aliased")
        else:
            shutil.copyfile(fixtures / graph_path, out / "graph.json")
            print(f"{name}: graph copied")
        shutil.copyfile(fixtures / data_path, out / "business_data.json")


if __name__ == "__main__":
    main()
