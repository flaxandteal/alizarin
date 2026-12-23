#!/usr/bin/env python3
"""Check the extensions' hand-written native stubs against their builds.

Each Python extension ships `<package>/_rust.pyi`, a stub for its native
module, written by hand (its surface is a few functions). This compares the
stub's functions, and each one's parameter names, kinds and defaults, with
what the built module exports (`inspect.signature` over pyo3's
`__text_signature__`). Types are not checked.

    python3 scripts/guards/ext_python_stubs.py            # every package under ext/*/python/python/
    python3 scripts/guards/ext_python_stubs.py alizarin_geo

CI runs it once every extension is installed (python.yml). Locally, run it
after `maturin develop` in each extension's python/ directory.
"""

from __future__ import annotations

import ast
import importlib
import importlib.util
import inspect
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def ext_packages() -> list[Path]:
    """Every extension's Python package, found in the tree (no list to keep)."""
    return sorted(p.parent for p in ROOT.glob("ext/*/python/python/*/__init__.py"))

# A parameter as (name, kind, default); `inspect.Parameter.empty` for none.
Param = tuple[str, str, object]


def module_surface(package: str) -> dict[str, list[Param]]:
    """The built native module's functions and their parameters."""
    module = importlib.import_module(f"{package}._rust")
    surface = {}
    for name in dir(module):
        obj = getattr(module, name)
        if name.startswith("_") or not callable(obj):
            continue
        params = inspect.signature(obj).parameters.values()
        surface[name] = [(p.name, p.kind.name, p.default) for p in params]
    return surface


def _stub_params(args: ast.arguments) -> list[Param]:
    positional = args.posonlyargs + args.args
    defaults = [inspect.Parameter.empty] * (len(positional) - len(args.defaults))
    defaults += [ast.literal_eval(d) for d in args.defaults]
    params: list[Param] = []
    for arg, default in zip(positional, defaults):
        kind = "POSITIONAL_ONLY" if arg in args.posonlyargs else "POSITIONAL_OR_KEYWORD"
        params.append((arg.arg, kind, default))
    for arg, kw_default in zip(args.kwonlyargs, args.kw_defaults):
        default = inspect.Parameter.empty if kw_default is None else ast.literal_eval(kw_default)
        params.append((arg.arg, "KEYWORD_ONLY", default))
    return params


def stub_path(package: str) -> Path:
    spec = importlib.util.find_spec(package)
    if spec is None or spec.origin is None:
        raise ModuleNotFoundError(package)
    return Path(spec.origin).parent / "_rust.pyi"


def stub_surface(package: str) -> dict[str, list[Param]]:
    """The functions the stub declares and their parameters."""
    tree = ast.parse(stub_path(package).read_text())
    return {
        node.name: _stub_params(node.args)
        for node in tree.body
        if isinstance(node, ast.FunctionDef) and not node.name.startswith("_")
    }


def differences(package: str) -> list[str]:
    built, stub = module_surface(package), stub_surface(package)
    found = [f"{package}: {n} is exported but not in the stub" for n in sorted(built.keys() - stub.keys())]
    found += [f"{package}: {n} is in the stub but not exported" for n in sorted(stub.keys() - built.keys())]
    for name in sorted(built.keys() & stub.keys()):
        if built[name] != stub[name]:
            found.append(f"{package}: {name} takes {built[name]}, the stub says {stub[name]}")
    return found


def main(argv: list[str]) -> int:
    found: list[str] = []
    if argv:
        packages = argv
    else:
        dirs = ext_packages()
        found += [f"{d.name}: no _rust.pyi stub ({d.relative_to(ROOT)})" for d in dirs if not (d / "_rust.pyi").exists()]
        packages = [d.name for d in dirs if (d / "_rust.pyi").exists()]
        unbuilt = [p for p in packages if importlib.util.find_spec(p) is None]
        found += [f"{p}: not installed; run maturin develop in its python/ dir" for p in unbuilt]
        packages = [p for p in packages if p not in unbuilt]
    found += [d for p in packages for d in differences(p)]
    for line in found:
        print(line)
    if found:
        return 1
    print(f"extension stubs: {len(packages)} name what the build exports")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
