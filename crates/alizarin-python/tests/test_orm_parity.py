"""
ORM parity: the Python ORM (python/alizarin) has exactly the classes and
public members tests/orm-parity.json lists for it, so a member added on one
side only fails until it is paired or given a reason. TypeScript checks the
same manifest in tests/ormParity.test.ts; scripts/guards/orm_manifest.py
rebuilds it. The surface is read from the source by orm_surface.py, as the
manifest generator reads it.
"""

import json
import os
import sys

ROOT = os.path.join(os.path.dirname(__file__), "../../..")
sys.path.insert(0, os.path.join(ROOT, "scripts/guards"))

from orm_surface import python_orm_surface  # noqa: E402

with open(os.path.join(ROOT, "tests/orm-parity.json"), encoding="utf-8") as f:
    CLASSES = json.load(f)["classes"]

SURFACE = python_orm_surface()


def test_exactly_the_listed_classes():
    listed = sorted(spec["python"] for spec in CLASSES.values() if spec["python"] is not None)
    assert sorted(SURFACE) == listed


def test_each_class_both_sides_have_has_exactly_the_listed_members():
    # A class one side lacks is explained once, as a whole: its members aren't listed.
    wrong = []
    for key, spec in sorted(CLASSES.items()):
        if spec["python"] is None or spec["ts"] is None:
            continue
        listed = sorted(m["python"] for m in spec["members"] if m["python"] is not None)
        if SURFACE[spec["python"]] != listed:
            wrong.append(f"{key}: {SURFACE[spec['python']]}, not {listed}")
    assert wrong == []
