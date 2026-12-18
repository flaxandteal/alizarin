"""
Binding parity: the native module exports exactly the classes and free
functions tests/binding-parity.json lists for Python, and each class has
exactly the listed methods, so anything added to one binding only fails
until it is listed (with its reason, if another binding lacks it). The
TypeScript side checks WASM and NAPI against the same manifest in
tests/dual-backend/bindingParity.test.ts.
"""

import inspect
import json
import os

import pytest

import alizarin.alizarin as rust

MANIFEST = os.path.join(os.path.dirname(__file__), "../../../tests/binding-parity.json")

with open(MANIFEST) as f:
    _MANIFEST = json.load(f)
CLASSES = _MANIFEST["classes"]
FUNCTIONS = _MANIFEST.get("functions", {})


def public_methods(cls) -> list:
    return sorted(name for name in dir(cls) if not name.startswith("_"))


# Classes Python lacks are checked for a reason by the TypeScript side's
# "every missing method is explained", not skipped one by one here.
@pytest.mark.parametrize("name", sorted(n for n, spec in CLASSES.items() if spec["python"] is not None))
def test_exactly_the_listed_methods(name):
    spec = CLASSES[name]
    cls = getattr(rust, spec["python"])
    expected = sorted(op["python"] for op in spec["operations"] if op["python"] is not None)
    assert public_methods(cls) == expected


def test_every_listed_function_is_exported_and_every_missing_one_explained():
    problems = []
    for canonical, spec in sorted(FUNCTIONS.items()):
        name = spec["python"]
        if name is None:
            if not (spec.get("why") or {}).get("python"):
                problems.append(f"{canonical}: missing on python, with no why")
        elif not callable(getattr(rust, name, None)):
            problems.append(f"{canonical}: {name} is not exported")
    assert problems == []


def test_every_listed_functions_parameters_are_the_manifests():
    # [name, optional], optional with a default, as the manifest generator reads them.
    problems = []
    for canonical, spec in sorted(FUNCTIONS.items()):
        name = spec["python"]
        if name is None or "params" not in spec:
            continue
        params = [
            [p.name, p.default is not inspect.Parameter.empty]
            for p in inspect.signature(getattr(rust, name)).parameters.values()
        ]
        if params != spec["params"]:
            problems.append(f"{canonical}: {params}, not {spec['params']}")
    assert problems == []


def test_every_methods_parameters_are_the_manifests_or_its_params_why_says_why():
    # As the manifest generator reads them: `self`/`cls` left out; properties have none.
    problems = []
    for key, spec in sorted(CLASSES.items()):
        if spec["python"] is None:
            continue
        cls = getattr(rust, spec["python"])
        for op in spec["operations"]:
            name = op["python"]
            if name is None or "params_why" in op:
                continue
            if inspect.isgetsetdescriptor(inspect.getattr_static(cls, name)):
                continue
            params = list(inspect.signature(getattr(cls, name)).parameters.values())
            if params and params[0].name in ("self", "cls"):
                params = params[1:]
            params = [[p.name, p.default is not inspect.Parameter.empty] for p in params]
            if "params" not in op:
                problems.append(f"{key}.{name}: {params}, not listed")
            elif params != op["params"]:
                problems.append(f"{key}.{name}: {params}, not {op['params']}")
    assert problems == []


def test_nothing_is_exported_that_the_manifest_does_not_list():
    listed = {spec["python"] for spec in CLASSES.values()} | {spec["python"] for spec in FUNCTIONS.values()}
    # Names kept for one release (an alias, or a function going): accepted, listed apart.
    listed |= set(_MANIFEST.get("deprecated", {}).get("python", {}))
    exported = {
        name
        for name in dir(rust)
        if not name.startswith("_")
        and callable(getattr(rust, name))
        and not (inspect.isclass(getattr(rust, name)) and issubclass(getattr(rust, name), BaseException))
    }
    assert sorted(exported - listed) == []


def test_the_registry_handle_is_named_as_on_wasm_and_napi_and_public_as_resource_registry():
    # The handle takes JS's handle name; Python's public name for it is
    # JS's wrapper's (notes/static-wrapper-design.md, phase 4).
    import alizarin

    assert rust.RegistryHandle.__name__ == "RegistryHandle"
    assert alizarin.ResourceRegistry is alizarin.RegistryHandle is rust.RegistryHandle
