"""RustPseudoValue.to_snapshot: core's snapshot, as WASM's and NAPI's
toSnapshot, with NAPI's runtime state (accessed False, valueLoaded when the
value has a tile)."""

import json

from alizarin.alizarin import RustPseudoValue

NODE = {
    "alias": "name",
    "datatype": "string",
    "graph_id": "g",
    "is_collector": False,
    "isrequired": False,
    "issearchable": False,
    "istopnode": False,
    "name": "Name",
    "nodegroup_id": "ng",
    "nodeid": "n1",
    "sortorder": 3,
}
TILE = {"data": {"n1": {"en": "x"}}, "nodegroup_id": "ng", "resourceinstance_id": "r", "tileid": "t1"}


def test_a_value_with_a_tile_snapshots_core_fields_and_its_load_state():
    pv = RustPseudoValue(json.dumps(NODE), json.dumps(TILE), json.dumps({"en": "x"}))
    assert pv.to_snapshot() == {
        "nodeId": "n1",
        "name": "Name",
        "alias": "name",
        "datatype": "string",
        "nodegroupId": "ng",
        "sortorder": 3,
        "isOuter": False,
        "isInner": False,
        "isCollector": False,
        "independent": False,
        "hasTile": True,
        "tileId": "t1",
        "tileData": {"en": "x"},
        "childNodeIds": [],
        "accessed": False,
        "valueLoaded": True,
    }


def test_an_outer_value_gives_its_child_ids_to_its_inner():
    pv = RustPseudoValue(json.dumps(NODE), None, None, ["c1", "c2"])
    outer = pv.to_snapshot()
    assert (outer["isOuter"], outer["childNodeIds"], outer["valueLoaded"]) == (True, [], False)
    inner = pv.get_inner().to_snapshot()
    assert (inner["isInner"], inner["childNodeIds"]) == (True, ["c1", "c2"])
