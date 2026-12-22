"""
The type stub of alizarin's native module (PARITY-RESEARCH.md, C-2).

pyo3-stub-gen writes the stub from the `gen_stub_*` attributes on the Rust
side, with the real Python types of every parameter and return
(crates/alizarin-python/src/bin/stub_gen.rs). This runs that binary against
the interpreter running this script, and checks the committed stub names
exactly what the built module exports.

Usage: python3 scripts/guards/python_stubs.py [--check]
  regenerates crates/alizarin-python/python/alizarin/alizarin.pyi in place
  (cargo run --bin stub_gen); review its diff
  --check  exit 1 if the committed stub's classes, methods and functions
           differ from the built module's (needs `maturin develop`; no cargo).
           crates/alizarin-python/tests/test_native_stub.py runs the same check
"""

import ast
import inspect
import os
import pathlib
import subprocess
import sys
import sysconfig

ROOT = pathlib.Path(__file__).resolve().parents[2]
CRATE = ROOT / "crates/alizarin-python"
STUB = CRATE / "python/alizarin/alizarin.pyi"


def generate() -> None:
    """Run stub_gen against this interpreter. The binary links libpython, so
    the interpreter's library directory goes on the loader's path."""
    env = dict(os.environ, PYO3_PYTHON=sys.executable)
    libdir = sysconfig.get_config_var("LIBDIR")
    if libdir:
        var = "DYLD_LIBRARY_PATH" if sys.platform == "darwin" else "LD_LIBRARY_PATH"
        env[var] = os.pathsep.join(p for p in (libdir, env.get(var)) if p)
    subprocess.run(["cargo", "run", "-q", "--bin", "stub_gen"], cwd=CRATE, env=env, check=True)


def _public(names) -> set:
    return {n for n in names if not n.startswith("_")}


def module_surface() -> dict:
    """{name: set of member names} for each class the built module exports,
    and {name: None} for each free function. Dunders aside."""
    from alizarin import alizarin as native

    surface: dict = {}
    for name in _public(vars(native)):
        obj = getattr(native, name)
        if inspect.isclass(obj):
            surface[name] = _public(dir(obj)) - _public(dir(object))
        elif callable(obj):
            surface[name] = None
    return surface


def stub_surface() -> dict:
    """The same, read from the committed stub."""
    surface: dict = {}
    for node in ast.parse(STUB.read_text()).body:
        if isinstance(node, ast.ClassDef):
            surface[node.name] = _public(
                m.name for m in node.body if isinstance(m, (ast.FunctionDef, ast.AsyncFunctionDef))
            ) | _public(
                m.target.id for m in node.body if isinstance(m, ast.AnnAssign) and isinstance(m.target, ast.Name)
            )
        elif isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            surface[node.name] = None
    return surface


def differences() -> list:
    """What the stub and the built module disagree on, one line each."""
    built, stub = module_surface(), stub_surface()
    out = [f"{n}: in the module, not the stub" for n in sorted(built.keys() - stub.keys())]
    out += [f"{n}: in the stub, not the module" for n in sorted(stub.keys() - built.keys())]
    for name in sorted(built.keys() & stub.keys()):
        if built[name] is None or stub[name] is None:
            if (built[name] is None) != (stub[name] is None):
                out.append(f"{name}: a class in one, a function in the other")
            continue
        out += [f"{name}.{m}: in the module, not the stub" for m in sorted(built[name] - stub[name])]
        out += [f"{name}.{m}: in the stub, not the module" for m in sorted(stub[name] - built[name])]
    return out


def main(args: list) -> int:
    if "--check" in args:
        found = differences()
        if found:
            print(f"{STUB.relative_to(ROOT)} is stale: regenerate it with python3 scripts/guards/python_stubs.py")
            print("\n".join(f"  {line}" for line in found))
            return 1
        print("native stub: names what the build exports")
        return 0
    generate()
    print(f"wrote {STUB.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
