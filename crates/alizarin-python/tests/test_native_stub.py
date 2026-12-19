"""
The native module's type stub (python/alizarin/alizarin.pyi) is the one
scripts/guards/python_stubs.py generates from the build, so mypy checks calls
across the Rust boundary against what the module really exports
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


def test_the_committed_stub_is_the_one_the_build_gives():
    stubs = _generator()
    assert stubs.STUB.read_text() == stubs.render(), (
        "alizarin.pyi is stale: python3 scripts/guards/python_stubs.py > "
        "crates/alizarin-python/python/alizarin/alizarin.pyi, and review the diff"
    )
