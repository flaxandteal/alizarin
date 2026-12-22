"""
The native module's type stub (python/alizarin/alizarin.pyi), written by
pyo3-stub-gen from the Rust side, names exactly what the built module exports,
so mypy checks calls across the Rust boundary against the real module
(PARITY-RESEARCH.md, C-2). Regenerate it when the module's surface changes.
"""

import importlib.util
import os

SCRIPT = os.path.join(os.path.dirname(__file__), "../../../scripts/guards/python_stubs.py")


def _generator():
    spec = importlib.util.spec_from_file_location("python_stubs", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_the_committed_stub_names_what_the_build_exports():
    found = _generator().differences()
    assert not found, (
        "alizarin.pyi is stale: regenerate it with python3 scripts/guards/python_stubs.py, "
        "and review the diff:\n" + "\n".join(found)
    )
