"""
The Python ORM's surface: each class in crates/alizarin-python/python/alizarin
and its public members (methods, properties, class-level fields, `__slots__`
and the attributes `__init__` sets), read from the source as the TypeScript
side's are (orm_surface.mjs), so a member inherited from a builtin (`list`)
isn't counted. `__str__` counts, as `toString`'s counterpart.

Used by orm_manifest.py (which writes tests/orm-parity.json) and
crates/alizarin-python/tests/test_orm_parity.py.
"""
import ast
import pathlib

ORM_DIR = pathlib.Path(__file__).resolve().parents[2] / "crates/alizarin-python/python/alizarin"


def _public(name):
    return not name.startswith("_") or name == "__str__"


def _class_members(node):
    members = set()
    for item in node.body:
        if isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef)):
            if _public(item.name):
                members.add(item.name)
            if item.name == "__init__":
                for statement in ast.walk(item):
                    targets = (
                        statement.targets
                        if isinstance(statement, ast.Assign)
                        else [statement.target] if isinstance(statement, ast.AnnAssign) else []
                    )
                    for target in targets:
                        if (
                            isinstance(target, ast.Attribute)
                            and isinstance(target.value, ast.Name)
                            and target.value.id == "self"
                            and _public(target.attr)
                        ):
                            members.add(target.attr)
        elif isinstance(item, ast.AnnAssign) and isinstance(item.target, ast.Name) and _public(item.target.id):
            members.add(item.target.id)
        elif isinstance(item, ast.Assign):
            for target in item.targets:
                if isinstance(target, ast.Name) and target.id == "__slots__" and isinstance(item.value, (ast.Tuple, ast.List)):
                    members |= {e.value for e in item.value.elts if isinstance(e, ast.Constant) and _public(e.value)}
    return members


def python_orm_surface():
    """{class name: sorted public members}, over every module of the ORM."""
    surface = {}
    for path in sorted(ORM_DIR.glob("*.py")):
        for node in ast.parse(path.read_text(encoding="utf-8")).body:
            if isinstance(node, ast.ClassDef):
                surface[node.name] = sorted(_class_members(node))
    return surface
