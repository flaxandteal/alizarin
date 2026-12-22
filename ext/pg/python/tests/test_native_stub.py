"""The package's `_rust.pyi` names what the built native module exports.

The same file in every extension: it finds its own package from where it
sits, and the check is scripts/guards/ext_python_stubs.py.
"""

import importlib.util
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]


def _guard():
    spec = importlib.util.spec_from_file_location(
        "ext_python_stubs", ROOT / "scripts" / "guards" / "ext_python_stubs.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_the_stub_names_what_the_build_exports():
    (package,) = [p.parent.name for p in (HERE.parent / "python").glob("*/__init__.py")]
    assert _guard().differences(package) == []
