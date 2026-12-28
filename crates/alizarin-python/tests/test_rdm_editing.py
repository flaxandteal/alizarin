"""
RDM collection editing: core's errors, on a cache and the global cache, as on
WASM and NAPI (tests/dual-backend/rdmEditing.test.ts). The outputs are golden
routes rdm:editing and rdm:globalEditing.
"""

import json

import pytest

import alizarin

COLOURS = "c0c0c0c0-0000-4000-8000-000000000001"


@pytest.fixture(autouse=True)
def no_global_cache():
    yield
    alizarin.clear_global_rdm_cache()


def test_an_edit_fails_changing_nothing_without_its_collection_a_uuid_id_or_a_label():
    cache = alizarin.RustRdmCache()
    with pytest.raises(ValueError, match="Collection 'nope' not found in cache"):
        cache.update_collection("nope", ["Red"])

    cache.add_collection({"id": "not-a-uuid", "concepts": []})
    with pytest.raises(ValueError, match="must be a valid UUID"):
        cache.update_collection("not-a-uuid", ["Red"])
    assert cache.get_collection("not-a-uuid").to_dict()["concepts"] == []

    cache.add_collection({"id": COLOURS, "concepts": []})
    with pytest.raises(TypeError, match="label must be a string or dict"):
        cache.update_collection(COLOURS, [7])
    assert cache.get_collection(COLOURS).to_dict()["concepts"] == []


def test_a_collection_is_added_to_the_global_cache_as_to_a_cache():
    # As tests/dual-backend/rdmEditing.test.ts's, on WASM and NAPI.
    alizarin.add_collection_to_global_rdm_cache({"id": COLOURS, "name": "Colours", "concepts": []})
    assert alizarin.global_rdm_has_collection(COLOURS)
    assert alizarin.get_global_rdm_cache().get_collection(COLOURS).to_dict()["name"] == "Colours"


def test_the_global_caches_edits_need_it_to_hold_the_collection():
    with pytest.raises(ValueError, match=f"Collection '{COLOURS}' not found in global cache"):
        alizarin.update_collection_in_global_rdm_cache(COLOURS, ["Red"])
    assert alizarin.get_global_rdm_cache() is None
    assert alizarin.global_rdm_lookup_value(COLOURS, "nope") is None


def test_a_collection_round_trips_through_its_dict():
    cache = alizarin.RustRdmCache()
    cache.add_collection({"id": COLOURS, "name": "Colours", "concepts": []})
    cache.update_collection_nested(COLOURS, {"Zebra": {"Stripes": None, "Mane": None}})
    as_dict = cache.get_collection(COLOURS).to_dict()

    copy = alizarin.RustRdmCache()
    copy.add_collection(as_dict)
    assert copy.get_collection(COLOURS).to_dict() == as_dict
    zebra = copy.lookup_by_label(COLOURS, "zebra")
    assert [copy.lookup_concept(COLOURS, c).get_label("en") for c in zebra.narrower] == ["Stripes", "Mane"]


def test_a_concepts_every_scope_note_and_its_definitions_are_kept_apart():
    # SKOS JSON in the shapes found in the wild (strings, Arches' string), as
    # the golden route rdm:editing's "skos".
    cache = alizarin.RustRdmCache()
    cache.load_collection_json(json.dumps({
        "id": "c1c1c1c1-0000-4000-8000-000000000001",
        "prefLabels": {"en": {"id": "p", "value": "Materials"}},
        "concepts": {"k": {
            "id": "k",
            "prefLabels": {"en": {"id": "kp", "value": "Stone"}},
            "scopeNotes": {"en": ["Mineral matter.", {"value": "Not worked stone.", "direction": "ltr"}]},
            "definitions": "Hard, solid mineral matter.",
        }},
    }))
    stone = cache.lookup_concept("c1c1c1c1-0000-4000-8000-000000000001", "k")
    assert stone.scope_notes == {"en": ["Mineral matter.", "Not worked stone."]}
    assert stone.definitions == {"en": ["Hard, solid mineral matter."]}
