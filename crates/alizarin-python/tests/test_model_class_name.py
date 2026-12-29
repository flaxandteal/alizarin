"""A model's class name is core's model_class_name, and the WKRM's, as on WASM
and NAPI (tests/dual-backend/modelClassName.test.ts), over the same cases
(tests/data/model-class-name.json)."""

import json
import os

import pytest

import alizarin
from alizarin.graph_manager import WKRM
from alizarin.static_types import StaticGraphMeta

with open(os.path.join(os.path.dirname(__file__), "../../../tests/data/model-class-name.json"), encoding="utf-8") as f:
    CASES = json.load(f)["cases"]


@pytest.mark.parametrize("slug,name,expected", CASES)
def test_model_class_name(slug, name, expected):
    assert alizarin.model_class_name(slug, name) == expected


def test_the_wkrm_s_is_the_slug_s_in_studly_case():
    meta = StaticGraphMeta(
        graphid="4a4a4a4a-0000-4000-8000-000000000001", name={"en": "Monument"}, slug="heritage_asset"
    )
    assert WKRM.from_meta(meta).model_class_name == "HeritageAsset"


def test_without_a_slug_the_english_names_whatever_the_current_language():
    before = alizarin.get_current_language()
    alizarin.set_current_language("ga")
    try:
        meta = StaticGraphMeta(
            graphid="4a4a4a4a-0000-4000-8000-000000000002",
            name={"en": "Heritage asset", "ga": "Sócmhainn oidhreachta"},
        )
        wkrm = WKRM.from_meta(meta)
        assert (wkrm.model_name, wkrm.model_class_name) == ("Heritage asset", "HeritageAsset")
    finally:
        alizarin.set_current_language(before)
