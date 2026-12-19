"""
Generate the type stub of alizarin's native module (PARITY-RESEARCH.md, C-2).

The stub lists what the built module exports: its classes with their methods,
static methods and properties, and its free functions, each with the
parameters pyo3 records (`__text_signature__`). pyo3 0.21 records no types,
so every parameter and return is `Any`: the stub tells mypy which names exist
across the Rust boundary, which is what catches a misspelt or missing call.

Needs the module built into the interpreter running this
(`maturin develop --release` in crates/alizarin-python).

Usage: python3 scripts/guards/python_stubs.py [--check]
  prints the stub of crates/alizarin-python/python/alizarin/alizarin.pyi;
  review its diff against the committed one
  --check  exit 1 if the committed stub differs from the build
  (crates/alizarin-python/tests/test_native_stub.py runs the same check)
"""

import ctypes
import inspect
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
STUB = ROOT / "crates/alizarin-python/python/alizarin/alizarin.pyi"

HEADER = '''"""Type stub of alizarin's native module, generated from the build by
scripts/guards/python_stubs.py: regenerate it, don't edit it."""

from typing import Any

'''

# Dunders a class's stub keeps: the ones the ORM relies on.
KEPT_DUNDERS = {"__call__", "__contains__", "__getitem__", "__iter__", "__len__", "__next__",
                "__aiter__", "__anext__"}


def _params(obj, drop_first: bool) -> str:
    """The parameters as pyo3 records them, defaults as `...`."""
    try:
        sig = inspect.signature(obj)
    except (TypeError, ValueError):
        return "*args: Any, **kwargs: Any"
    out = []
    seen_kw_only = False
    params = list(sig.parameters.values())
    if drop_first and params and params[0].kind in (params[0].POSITIONAL_ONLY, params[0].POSITIONAL_OR_KEYWORD):
        params = params[1:]
    for i, p in enumerate(params):
        if p.kind is p.VAR_POSITIONAL:
            out.append(f"*{p.name}: Any")
            seen_kw_only = True
            continue
        if p.kind is p.VAR_KEYWORD:
            out.append(f"**{p.name}: Any")
            continue
        if p.kind is p.KEYWORD_ONLY and not seen_kw_only:
            out.append("*")
            seen_kw_only = True
        text = f"{p.name}: Any"
        if p.default is not p.empty:
            text += " = ..."
        out.append(text)
        is_last_positional_only = p.kind is p.POSITIONAL_ONLY and (
            i + 1 == len(params) or params[i + 1].kind is not p.POSITIONAL_ONLY
        )
        if is_last_positional_only:
            out.append("/")
    return ", ".join(out)


def _method(name: str, obj, kind: str) -> list:
    if kind == "staticmethod":
        return ["    @staticmethod", f"    def {name}({_params(obj, False)}) -> Any: ..."]
    if kind == "classmethod":
        params = _params(obj, False)
        return ["    @classmethod", f"    def {name}(cls{', ' + params if params else ''}) -> Any: ..."]
    params = _params(obj, True)
    return [f"    def {name}(self{', ' + params if params else ''}) -> Any: ..."]


def _class(name: str, cls) -> list:
    lines = [f"class {name}:"]
    if cls.__text_signature__ is not None:
        params = _params(cls, False)
        lines.append(f"    def __init__(self{', ' + params if params else ''}) -> None: ...")
    for member in sorted(dir(cls)):
        if member.startswith("__") and member not in KEPT_DUNDERS:
            continue
        raw = inspect.getattr_static(cls, member)
        if isinstance(raw, staticmethod):
            lines += _method(member, raw.__func__, "staticmethod")
        elif isinstance(raw, classmethod) or type(raw).__name__ == "classmethod_descriptor":
            lines += _method(member, getattr(cls, member), "classmethod")
        elif inspect.isdatadescriptor(raw):
            writable = type(raw).__name__ == "getset_descriptor" and _has_setter(cls, member)
            lines += ["    @property", f"    def {member}(self) -> Any: ..."]
            if writable:
                lines += [f"    @{member}.setter", f"    def {member}(self, value: Any) -> None: ..."]
        elif callable(raw):
            lines += _method(member, raw, "method")
        else:
            lines.append(f"    {member}: Any")
    if len(lines) == 1:
        lines.append("    ...")
    return lines


def _has_setter(cls, member: str) -> bool:
    """Whether a pyo3 property has a setter. Python can't tell without an
    instance (most native classes can't be made bare), so read the descriptor's
    `PyGetSetDef.set` slot: CPython's layout, stable since 3.9."""
    raw = inspect.getattr_static(cls, member)
    word = ctypes.sizeof(ctypes.c_void_p)
    # PyGetSetDescrObject: PyObject_HEAD (2 words), d_type, d_name, d_qualname, d_getset.
    getset = ctypes.c_void_p.from_address(id(raw) + 5 * word).value
    # PyGetSetDef: name, get, set, doc, closure.
    return getset is not None and ctypes.c_void_p.from_address(getset + 2 * word).value is not None


def render() -> str:
    from alizarin import alizarin as native

    classes, functions, values = [], [], []
    for name in sorted(vars(native)):
        if name.startswith("_"):
            continue
        obj = getattr(native, name)
        if inspect.isclass(obj):
            classes.append(name)
        elif callable(obj):
            functions.append(name)
        else:
            values.append(name)

    out = [HEADER.rstrip("\n"), ""]
    for name in values:
        out.append(f"{name}: Any")
    if values:
        out.append("")
    for name in classes:
        out += [""] + _class(name, getattr(native, name)) + [""]
    out.append("")
    for name in functions:
        params = _params(getattr(native, name), False)
        out.append(f"def {name}({params}) -> Any: ...")
    return "\n".join(out).rstrip("\n") + "\n"


def main(args: list) -> int:
    text = render()
    if "--check" in args:
        if not STUB.exists() or STUB.read_text() != text:
            print(f"{STUB.relative_to(ROOT)} is stale: regenerate it with python3 scripts/guards/python_stubs.py")
            return 1
        print("native stub: matches the build")
        return 0
    sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
