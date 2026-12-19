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


def _records_constructor_signatures() -> bool:
    """Whether this build gives its classes' constructor signatures. pyo3
    0.21 leaves them out of an abi3 module built by a Python 3.9 interpreter
    (as CI's 3.9 job and the release builds are); 3.10 and later keep them."""
    from alizarin import alizarin as native

    return any(
        isinstance(obj, type) and obj.__text_signature__ is not None
        for obj in vars(native).values()
    )


def test_the_committed_stub_is_the_one_the_build_gives():
    stubs = _generator()
    committed = stubs.STUB.read_text()
    if not _records_constructor_signatures():
        # Everything else is still compared; only the constructors are absent.
        committed = "".join(
            line for line in committed.splitlines(True) if not line.startswith("    def __init__(")
        )
    assert committed == stubs.render(), (
        "alizarin.pyi is stale: python3 scripts/guards/python_stubs.py > "
        "crates/alizarin-python/python/alizarin/alizarin.pyi, and review the diff"
    )
