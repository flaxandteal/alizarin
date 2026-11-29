"""
The names renamed to each function's one name on every binding (PARITY-RESEARCH.md
A-6) still work for one release: each warns, then gives the new function. They
are kept out of `__all__` and `dir(alizarin)`, so nothing new picks them up.
"""

import pytest

import alizarin


@pytest.mark.parametrize("old, new", sorted(alizarin._DEPRECATED_NAMES.items()))
def test_an_old_name_warns_and_is_the_new_function(old, new):
    with pytest.warns(DeprecationWarning, match=f"alizarin.{old} is deprecated; use alizarin.{new}"):
        function = getattr(alizarin, old)
    assert function is getattr(alizarin, new)
    assert old not in alizarin.__all__
    assert new in alizarin.__all__


def test_matches_semantic_child_warns_that_it_goes():
    # No binding's ORM calls it; core's own tests (semantic_children_test.rs)
    # cover the cases its Python tests did.
    with pytest.warns(DeprecationWarning, match="matches_semantic_child is deprecated"):
        matched = alizarin.alizarin.matches_semantic_child(
            "parent-tile",
            "ng-parent",
            '{"nodeid": "n", "name": "N", "datatype": "string", "nodegroup_id": "ng", "graph_id": "g"}',
            '{"tileid": "t", "nodegroup_id": "ng", "resourceinstance_id": "r",'
            ' "data": {"n": "test"}, "parenttile_id": "parent-tile"}',
        )
    # Still core's answer meanwhile: a child in another nodegroup under the
    # parent's tile matches (semantic_children_test.rs's first case).
    assert matched is True


def test_an_unknown_name_is_still_an_attribute_error():
    with pytest.raises(AttributeError):
        alizarin.no_such_function  # noqa: B018
