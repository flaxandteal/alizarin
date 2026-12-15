"""
Geo's validate and fold hooks, through alizarin (G-3, D-5): importing
alizarin_geo registers its handler over the C ABI, tree to tiles in strict mode
runs its validation, and fold_may_match asks its fold whether a summary may
match a bbox. As tests/dual-backend/geo.test.ts on WASM and NAPI.
"""

import json

import pytest

import alizarin
import alizarin_geo

EX = "http://example.org/"
DATATYPE = "geojson-feature-collection"
RESOURCE_ID = "eeeeeeee-1111-2222-3333-444444444444"


def point(lon, lat, properties=None):
    return {
        "type": "FeatureCollection",
        "features": [{"type": "Feature", "properties": properties or {},
                      "geometry": {"type": "Point", "coordinates": [lon, lat]}}],
    }


def line(n):
    return {
        "type": "FeatureCollection",
        "features": [{"type": "Feature", "properties": {},
                      "geometry": {"type": "LineString", "coordinates": [[i / n, i / n] for i in range(n)]}}],
    }


@pytest.fixture(scope="module")
def graph_id():
    # Built here rather than read from the repo's tests/data: CI runs these
    # tests from a copy outside the source tree.
    graph = json.loads(alizarin.apply_mutations_create(json.dumps({
        "mutations": [
            {"CreateGraph": {"name": "Place", "is_resource": True, "root_alias": "place",
                             "root_ontology_class": f"{EX}Place"}},
            {"AddNode": {
                "parent_alias": "place", "alias": "location", "name": "Location",
                "cardinality": "1", "datatype": DATATYPE,
                "ontology_class": f"{EX}Location", "parent_property": f"{EX}has_location",
                "options": {},
            }},
        ],
        "options": {"autocreate_card": True, "autocreate_widget": False},
    }), graph=None))
    alizarin.register_graph(json.dumps(graph))
    return graph["graphid"]


@pytest.fixture(autouse=True)
def default_limit():
    alizarin_geo.reset_coord_limit()
    yield
    alizarin_geo.reset_coord_limit()


def strict(graph_id, location, strict=True):
    tree = json.dumps({"resourceinstanceid": RESOURCE_ID, "location": location})
    return alizarin.tree_to_tiles(tree, graph_id, strict=strict)


def test_importing_registers_the_handler():
    assert alizarin.has_extension_handler(DATATYPE)


class TestValidation:
    def test_a_valid_feature_collection_converts(self, graph_id):
        result = strict(graph_id, point(-0.1278, 51.5074))
        result = json.loads(result) if isinstance(result, str) else result
        assert len(result["business_data"]["resources"]) == 1

    def test_an_out_of_range_coordinate_fails(self, graph_id):
        with pytest.raises(Exception, match="location"):
            strict(graph_id, point(200, 51.5))

    def test_a_bare_feature_is_the_wrong_shape(self, graph_id):
        with pytest.raises(Exception, match="FeatureCollection"):
            strict(graph_id, point(-0.1278, 51.5074)["features"][0])

    def test_more_coordinates_than_the_limit_fail(self, graph_id):
        strict(graph_id, line(1500))
        with pytest.raises(Exception, match="limit is 1500"):
            strict(graph_id, line(1501))

    def test_the_limit_can_be_changed_or_disabled(self, graph_id):
        assert alizarin_geo.get_coord_limit() == 1500
        alizarin_geo.set_coord_limit(10)
        with pytest.raises(Exception, match="limit is 10"):
            strict(graph_id, line(11))
        alizarin_geo.set_coord_limit(None)
        assert alizarin_geo.get_coord_limit() is None
        strict(graph_id, line(1501))

    def test_non_strict_conversion_does_not_validate(self, graph_id):
        result = strict(graph_id, point(200, 51.5), strict=False)
        result = json.loads(result) if isinstance(result, str) else result
        assert len(result["business_data"]["resources"]) == 1


class TestFold:
    # A summary as geo folds one: London and Paris.
    SUMMARY = {"count": 2, "bbox": [-0.1278, 48.8566, 2.3522, 51.5074], "geometry_types": ["Point"]}

    def may_match(self, summary, predicate):
        return alizarin.fold_may_match(DATATYPE, json.dumps(summary), json.dumps(predicate))

    def test_an_overlapping_bbox_may_match(self):
        assert self.may_match(self.SUMMARY, {"bbox": [0, 50, 1, 52]})

    def test_a_clear_bbox_cannot(self):
        assert not self.may_match(self.SUMMARY, {"bbox": [10, 10, 11, 11]})

    def test_a_summary_with_no_geometry_matches_no_bbox(self):
        assert not self.may_match({"count": 0}, {"bbox": [0, 0, 1, 1]})

    def test_a_summary_geo_cannot_read_may_match(self):
        assert self.may_match({"count": 0, "bbox": None}, {"bbox": [0, 0, 1, 1]})

    def test_a_predicate_without_a_bbox_constrains_nothing(self):
        assert self.may_match(self.SUMMARY, {"other": 1})
