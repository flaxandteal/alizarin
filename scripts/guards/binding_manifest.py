#!/usr/bin/env python3
"""
Build tests/binding-parity.json from the bindings' runtime surfaces
(PARITY-RESEARCH.md, A-5..A-7).

Keeps every class entry already in the manifest (hand-curated, with reasons)
and adds: every other exported class, grouped with its counterparts in the
other bindings (CLASS_GROUPS), methods matched by snake_case name or the
renames in METHOD_RENAMES; and every free function under its canonical name
(snake_case; FUNCTION_RENAMES groups the ones spelt differently per binding).
Where a binding lacks something, the reason comes from REASONS, else the
manifest's existing one, else "gap: unclassified" (to be given a rule here).
Classes outside CURATED are rebuilt on every run, so edit them here, not in
the JSON.

Usage (run with the repo's .venv, so `alizarin` imports):
  node scripts/guards/binding_surface.mjs > /tmp/js.json
  .venv/bin/python scripts/guards/binding_manifest.py /tmp/js.json > /tmp/manifest.json
Then review the diff against tests/binding-parity.json before replacing it.
"""
import fnmatch
import inspect
import json
import pathlib
import re
import sys

import alizarin.alizarin as py

ROOT = pathlib.Path(__file__).resolve().parents[2]
MANIFEST = ROOT / "tests" / "binding-parity.json"
UNCLASSIFIED = "gap: unclassified (PARITY-RESEARCH.md A-6/A-7)"
BINDINGS = ("wasm", "napi", "python")

# Counterpart classes across bindings: key -> (wasm, napi, python); None = absent.
CLASS_GROUPS = {
    "nodeConfigManager": ("WasmNodeConfigManager", "NapiNodeConfigManager", "RustNodeConfigManager"),
    "nodeConfigBoolean": ("WasmNodeConfigBoolean", "NapiNodeConfigBoolean", "RustNodeConfigBoolean"),
    "nodeConfigConcept": ("WasmNodeConfigConcept", "NapiNodeConfigConcept", "RustNodeConfigConcept"),
    "nodeConfigDomain": ("WasmNodeConfigDomain", "NapiNodeConfigDomain", "RustNodeConfigDomain"),
    "rdmCache": ("WasmRdmCache", "NapiRdmCache", "RustRdmCache"),
    "staticDomainValue": ("WasmStaticDomainValue", "NapiStaticDomainValue", "RustStaticDomainValue"),
    "populateResult": ("WasmPopulateResult", "NapiPopulateResult", "RustPopulateResult"),
    # The handles (notes/static-wrapper-design.md): one name on every binding.
    "resourceRegistry": ("RegistryHandle", "RegistryHandle", "RegistryHandle"),
    "pseudoNode": ("PseudoNode", "NapiPseudoNode", "PseudoNode"),
    "staticGraph": ("GraphHandle", "GraphHandle", None),
    "staticResource": ("ResourceHandle", "ResourceHandle", None),
    "staticTile": ("TileHandle", "TileHandle", None),
    "ontologyValidator": ("OntologyValidator", "OntologyValidator", "OntologyValidator"),
}

# Same method, different spelling: class key -> [(canonical, {binding: name})].
METHOD_RENAMES = {
    "populateResult": [
        ("get_value_aliases", {"wasm": "getValueAliases", "napi": "getValueAliases", "python": "aliases"}),
        ("get_all_values", {"wasm": "getAllValues", "napi": "getAllValues", "python": "get_values"}),
        ("all_nodegroups_map", {"wasm": "allNodegroupsMap", "napi": "allNodegroupsMap", "python": "get_nodegroups_map"}),
    ],
    "nodeConfigManager": [
        ("from_graph", {"wasm": "fromGraph", "napi": "buildFromGraph", "python": None}),
        ("from_graph_json", {"wasm": "fromGraphJson", "napi": "buildFromGraphJson", "python": "load_graph_json"}),
    ],
    # Python's take the JSON string, as the JS bindings' *Json forms.
    "resourceRegistry": [
        ("populate_caches_from_json", {"wasm": "populateCachesFromJson", "napi": "populateCachesFromJson", "python": "populate_caches"}),
        ("merge_from_resources_json", {"wasm": "mergeFromResourcesJson", "napi": "mergeFromResourcesJson", "python": "merge_from_resources"}),
    ],
    "rdmCache": [
        ("add_collections_from_skos_xml", {"wasm": "addCollectionsFromSkosXml", "napi": "addCollectionsFromSkosXml", "python": "add_from_skos_xml"}),
        ("length", {"wasm": "length", "napi": "collectionCount"}),
    ],
}

# Classes kept exactly as written in the manifest (hand-curated, with their own
# renames); every other class is rebuilt from the surfaces on each run.
CURATED = {"instanceWrapper", "modelWrapper", "pseudoList", "pseudoValue", "staticTile"}

# Extra keys for rebuilt classes. stringLike: js/_wasm.ts copies String.prototype
# onto the WASM class, so the TS test ignores those names.
CLASS_FLAGS = {"staticTranslatableString": {"stringLike": True}}

# Same function, different spelling: canonical -> {binding: name}. Canonical is
# core's name where core has one, else the majority spelling. Empty: every
# function now has one name on every binding (PARITY-RESEARCH.md A-6).
FUNCTION_RENAMES = {}

# Names a binding still exports for one release: deprecated aliases of a
# canonical function, or (None) functions going without one. Listed apart
# (`deprecated`), so the parity tests accept them without counting them as
# functions. Python's renamed aliases live in the package's __init__.py, not
# the native module, so only its going functions are listed.
DEPRECATED_ALIASES = {}

ECO_FS = "ecosystem: reads or writes the filesystem, which WASM has not"
ECO_PLAIN_JSON = ("ecosystem: core's JSON as plain objects (constructStatic); the ORM reads it through "
                  "js/static/wrappers.ts on both backends")
ECO_DATACLASS = "ecosystem: Python dataclasses in python/alizarin/static_types.py, read and written through core"
ECO_RDM_LOADER = ("ecosystem: Python's async loader callback (an awaitable per missing collection); "
                  "JS loads collections through js/rdm.ts's ReferenceDataManager.retrieveCollection")

# Why a binding lacks something (PARITY-RESEARCH.md A-6/A-7). Keys are
# "fn:<canonical>", "class:<key>" or "op:<class key>.<canonical>", with fnmatch
# wildcards; the first rule with a reason for the binding wins.
REASONS = [
    # Runtime and language differences.
    ("fn:init_sync", {"napi": "ecosystem: wasm-bindgen bootstrap; native modules initialise on import",
                      "python": "ecosystem: wasm-bindgen bootstrap; native modules initialise on import"}),
    ("fn:main", {"napi": "ecosystem: wasm-bindgen start function", "python": "ecosystem: wasm-bindgen start function"}),
    ("fn:batch_trees_to_row_sink", {
        "wasm": "ecosystem: a C-ABI row sink, for alizarin-pg, which ships for Python only (G-4)",
        "napi": "ecosystem: a C-ABI row sink, for alizarin-pg, which ships for Python only (G-4)"}),
    ("fn:*rscv_timings", {"napi": "ecosystem: WASM-only diagnostics: the WASM crate's timing instrumentation (js/tracing)",
                          "python": "ecosystem: WASM-only diagnostics: the WASM crate's timing instrumentation (js/tracing)"}),
    ("class:wasmSpan", {"napi": "ecosystem: WASM-only diagnostics: the WASM crate's timing instrumentation (js/tracing)",
                        "python": "ecosystem: WASM-only diagnostics: the WASM crate's timing instrumentation (js/tracing)"}),
    ("fn:new_wasmresource_instance_wrapper_for_*", {
        "napi": "ecosystem: WASM factory used by js/backend.ts; NAPI constructs NapiResourceInstanceWrapper directly",
        "python": "ecosystem: WASM factory used by js/backend.ts; Python constructs its wrapper class directly"}),
    ("class:pyPseudoListIterator", {"wasm": "ecosystem: Python iterator protocol object", "napi": "ecosystem: Python iterator protocol object"}),
    ("class:treeToTilesIterator", {"wasm": "ecosystem: Python iterator protocol object", "napi": "ecosystem: Python iterator protocol object"}),
    ("op:pseudoNode.to_json", {"wasm": "ecosystem: spelt toJSON, the JSON.stringify protocol (filtered as plumbing)",
                               "napi": "ecosystem: spelt toJSON, the JSON.stringify protocol (filtered as plumbing)"}),
    ("op:rdmCache.length", {"python": "ecosystem: len(cache)"}),
    ("op:nodeConfigManager.length", {"python": "ecosystem: len(manager)"}),
    ("fn:*_to_dir", {"wasm": ECO_FS}),
    ("fn:streamed_merge_from_files", {"wasm": ECO_FS}),
    ("fn:export_prebuild", {"wasm": ECO_FS + " (build_prebuild_export returns it instead)"}),
    ("fn:import_prebuild", {"wasm": ECO_FS}),
    ("fn:apply_aggregate_functions_from_file", {"wasm": ECO_FS}),
    # Static types: core classes on WASM, plain JSON on NAPI, dataclasses in Python.
    ("class:static*", {"napi": ECO_PLAIN_JSON, "python": ECO_DATACLASS}),
    ("class:wKRM", {"napi": ECO_PLAIN_JSON, "python": ECO_DATACLASS}),
    ("fn:canonical_static", {"wasm": "ecosystem: WASM's static classes already serialise through core",
                             "napi": "ecosystem: NAPI's static types are core's JSON already, built by constructStatic"}),
    ("fn:resources_from_business_data_json",
     {"wasm": "ecosystem: a static method on WASM's resource class, StaticResource.fromBusinessDataJsonString"}),
    ("op:staticResource.from_business_data_json_string",
     {"napi": "ecosystem: the free function resourcesFromBusinessDataJson, as Python's"}),
    ("op:staticResource.from_summary",
     {"napi": "ecosystem: the free function staticResourceFromSummary, as Python's"}),
    ("fn:number_display", {"wasm": "ecosystem: JavaScript's own String(n), which core's display matches",
                           "napi": "ecosystem: JavaScript's own String(n), which core's display matches"}),
    ("fn:compare_nodes", {"wasm": "ecosystem: a static method on WASM's node class, StaticNode.compare"}),
    ("fn:summary_to_metadata", {"wasm": "ecosystem: a method on WASM's summary class, StaticResourceSummary.toMetadata"}),
    ("fn:static_resource_from_summary", {"wasm": "ecosystem: a static method on WASM's resource class, StaticResource.fromSummary"}),
    ("class:rustRdmCollection", {"wasm": "ecosystem: JS gets RDM collections as plain JSON", "napi": "ecosystem: JS gets RDM collections as plain JSON"}),
    ("class:rustRdmConcept", {"wasm": "ecosystem: JS gets RDM concepts as plain JSON", "napi": "ecosystem: JS gets RDM concepts as plain JSON"}),
    ("fn:build_graph_from_csv_with_ontology", {
        "python": "ecosystem: build_graph_from_csv's ontology_validator keyword (wasm-bindgen can't take an "
                  "optional object, so JS has a function of its own)"}),
    ("fn:apply_mutations_with_ontology", {
        "python": "ecosystem: apply_mutations_with_extensions' ontology_validator keyword (wasm-bindgen can't "
                  "take an optional object, so JS has a function of its own)"}),
    ("fn:plan_realignment_with_ontology", {
        "python": "ecosystem: plan_realignment's ontology_validator keyword (wasm-bindgen can't take an "
                  "optional object, so JS has a function of its own)"}),
    # Methods per class.
    ("op:nodeConfigManager.from_graph", {"python": "ecosystem: Python has no graph object (static types are "
                                                   "dataclasses); it builds from graph JSON (load_graph_json)"}),
    ("op:staticDomainValue.display", {"python": "ecosystem: str(value)"}),
    ("op:staticDomainValue.to_dict", {"wasm": "ecosystem: spelt toJSON, the JSON.stringify protocol (filtered as plumbing)",
                                      "napi": "ecosystem: spelt toJSON, the JSON.stringify protocol (filtered as plumbing)"}),
    ("op:rdmCache.loader", {"wasm": ECO_RDM_LOADER, "napi": ECO_RDM_LOADER}),
    ("op:rdmCache.fetch_if_missing", {"wasm": ECO_RDM_LOADER, "napi": ECO_RDM_LOADER}),
    ("op:resourceRegistry.load_prebuild_business_data", {"wasm": "ecosystem: WASM has no filesystem"}),
    ("op:resourceRegistry.contains", {"python": "ecosystem: `resource_id in registry`"}),
    ("op:resourceRegistry.length", {"python": "ecosystem: len(registry)"}),
    ("op:resourceRegistry.insert_from_json", {"napi": "ecosystem: NAPI's insert takes JSON already",
                                              "python": "ecosystem: Python's insert takes the JSON string already"}),
    ("op:resourceRegistry.populate_caches", {"napi": "ecosystem: takes WASM ResourceHandle objects; NAPI takes JSON (populate_caches_from_json)",
                                             "python": "ecosystem: takes WASM ResourceHandle objects; Python takes JSON (populate_caches_from_json)"}),
    ("op:resourceRegistry.merge_from_resources", {"python": "ecosystem: takes resource objects; Python takes the JSON string (merge_from_resources_json)"}),
]


# Functions whose parameters differ by binding by design: the reason is
# written to the function's `params_why`. Any other difference fails the
# generator, until the signatures agree or a reason is given here.
SIGNATURE_REASONS = {
    "build_graph_from_csv": "ecosystem: Python's keyword arguments, JS's options object",
    "apply_mutations_with_extensions": "ecosystem: Python's ontology_validator keyword, JS's "
                                       "applyMutationsWithOntology",
    "plan_realignment": "ecosystem: Python's ontology_validator keyword, JS's planRealignmentWithOntology",
    "register_derive_provider": "ecosystem: WASM's JS callbacks, NAPI's pointer, Python's capsule",
    "register_extension_handler": "ecosystem: WASM's JS callbacks, NAPI's pointer, Python's capsule",
    "register_extension_mutation": "ecosystem: JS callbacks and Python callables, NAPI's pointer",
    "render_resource": (
        "ecosystem: as the instance render methods, wasm-bindgen can't take an optional "
        "object (no Option<&T>; checked at 0.2.104), so WASM's registry is required, and "
        "the options before it; NAPI takes the registry optional; Python takes both optional"
    ),
    "resource_links": (
        "ecosystem: wasm-bindgen can't take an optional object (no Option<&T>; checked at "
        "0.2.104), so WASM's registry is required (the TS wrapper gives an empty one); NAPI "
        "and Python take it optional"
    ),
}


# Methods whose parameters differ by binding by design, as SIGNATURE_REASONS
# for functions: "<class key>.<canonical>" -> reason. Any other difference is
# written as a `gap:` naming each binding's parameters, until they agree.
_NO_OPTIONAL_OBJECTS = (
    "ecosystem: wasm-bindgen can't take an optional object (no Option<&T>; checked "
    "at 0.2.104), so WASM's caches and registry are required, and every argument "
    "before them; NAPI takes the caches required; Python uses the global RDM cache. "
    "The ORM passes the global caches on every backend (decided 13 Dec 2026)"
)
_RENDER_NO_OPTIONAL_OBJECTS = (
    "ecosystem: as toDisplayJson, wasm-bindgen can't take an optional object, so WASM's "
    "node configs, options and registry are required; NAPI takes the node configs and "
    "options required; Python takes all optional. Every binding resolves concepts "
    "through core's global RDM cache"
)
_DISPLAY_NO_OPTIONAL_OBJECTS = (
    "ecosystem: wasm-bindgen can't take an optional object, so WASM's node configs and "
    "registry are required, and the language before them; NAPI takes the node configs "
    "required; Python takes all optional. Every binding labels concepts through core's "
    "global RDM cache (core's display_tree)"
)
METHOD_SIGNATURE_REASONS = {
    "instanceWrapper.serialize_card_display": _NO_OPTIONAL_OBJECTS,
    "instanceWrapper.serialize_root_cards_display": _NO_OPTIONAL_OBJECTS,
    "instanceWrapper.to_display_json": _DISPLAY_NO_OPTIONAL_OBJECTS,
    "instanceWrapper.to_render_json": _RENDER_NO_OPTIONAL_OBJECTS,
    "instanceWrapper.render_markdown": _RENDER_NO_OPTIONAL_OBJECTS,
    "instanceWrapper.render_flat_markdown": _RENDER_NO_OPTIONAL_OBJECTS,
    "instanceWrapper.render_elements": _RENDER_NO_OPTIONAL_OBJECTS,
    "instanceWrapper.render_value": _RENDER_NO_OPTIONAL_OBJECTS,
    "instanceWrapper.value_cache": (
        "ecosystem: wasm-bindgen can't take an optional JsValue (no OptionFromWasmAbi; "
        "checked at 0.2.104), so WASM's existing cache is required (null for none); NAPI "
        "and Python take it optional"
    ),
    "resourceRegistry.get_value_to_resources_index": (
        "ecosystem: NAPI alone takes an optional rdm_cache to resolve concept labels; "
        "wasm-bindgen can't take an optional object (no Option<&T>; checked at 0.2.104) "
        "(decided 13 Dec 2026)"
    ),
}


def python_params(name, cls=None):
    """A Python function's (or, given `cls`, method's) `[name, optional]`
    pairs, as dts_signatures.mjs gives JS's; a method's `self`/`cls` left out."""
    try:
        target = getattr(getattr(py, cls), name) if cls else getattr(py, name)
        params = list(inspect.signature(target).parameters.values())
    except (TypeError, ValueError, AttributeError):
        return None
    if cls and params and params[0].name in ("self", "cls"):
        params = params[1:]
    return [[p.name, p.default is not inspect.Parameter.empty] for p in params]


def method_signature_entry(key, names, op, surfaces):
    """An operation's `{"params": [...]}` when every binding with the method
    agrees, else `{"params_why": reason}`: METHOD_SIGNATURE_REASONS', or a
    `gap:` naming each binding's parameters."""
    per = {}
    for b in BINDINGS:
        if not op.get(b) or not names.get(b):
            continue
        if b == "python":
            params = python_params(op[b], names[b])
        else:
            params = surfaces[b]["method_signatures"].get(names[b], {}).get(op[b])
        if params is not None:
            per[b] = [list(p) for p in params]
    if not per:
        return {}
    first = next(iter(per.values()))
    if all(p == first for p in per.values()):
        return {"params": first}
    canonical = next(snake(op[b]) for b in BINDINGS if op.get(b))
    why = METHOD_SIGNATURE_REASONS.get(f"{key}.{canonical}")
    if why is None:
        detail = "; ".join(f"{b} {[n + ('?' if o else '') for n, o in per[b]]}" for b in per)
        why = f"gap: parameters differ by binding (tidyup-plan 2): {detail}"
    return {"params_why": why}


def signature_entry(canonical, entry, surfaces):
    """`{"params": [...]}` when every binding with the function agrees,
    `{"params_why": reason}` when they differ by design; a ValueError
    describing the difference otherwise."""
    per = {}
    for b in BINDINGS:
        if entry[b] is None:
            continue
        params = python_params(entry[b]) if b == "python" else surfaces[b]["signatures"].get(entry[b])
        if params is not None:
            per[b] = [list(p) for p in params]
    if not per:
        return {}
    if canonical in SIGNATURE_REASONS:
        return {"params_why": SIGNATURE_REASONS[canonical]}
    first = next(iter(per.values()))
    if all(p == first for p in per.values()):
        return {"params": first}
    detail = "; ".join(f"{b}: {per[b]}" for b in per)
    raise ValueError(f"{canonical}: parameters differ by binding ({detail})")


def reason(key, binding, fallback=UNCLASSIFIED):
    for pattern, per in REASONS:
        if fnmatch.fnmatchcase(key, pattern) and binding in per:
            return per[binding]
    return fallback


def snake(name):
    return re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "_", name).lower()


def python_surface():
    classes, functions = {}, []
    for name in dir(py):
        if name.startswith("_"):
            continue
        obj = getattr(py, name)
        if inspect.isclass(obj):
            if not issubclass(obj, BaseException):
                classes[name] = sorted(m for m in dir(obj) if not m.startswith("_"))
        elif callable(obj):
            functions.append(name)
    return {"classes": classes, "functions": sorted(functions)}


def settable_entry(names, op, surfaces):
    """A property's `{"settable": true}` when WASM and NAPI (each that has it)
    both have its setter, `{}` when neither does, else `{"settable_why":
    "gap: ..."}`. Python isn't read: pyo3's descriptors don't say."""
    per = {
        b: op[b] in surfaces[b]["settable"].get(names[b], [])
        for b in ("wasm", "napi")
        if op.get(b) and names.get(b)
    }
    if not any(per.values()):
        return {}
    if all(per.values()):
        return {"settable": True}
    only = ", ".join(b for b, s in per.items() if s)
    return {"settable_why": f"gap: settable on {only} only"}


def build_operations(key, names, surfaces):
    """Operations for a class group, matched by snake name, then renames."""
    methods = {b: (surfaces[b]["classes"].get(names[b], []) if names[b] else None) for b in BINDINGS}
    taken = {b: set() for b in BINDINGS}
    ops = []
    for canonical, per in METHOD_RENAMES.get(key, []):
        op = {b: (per.get(b) if methods[b] is not None and per.get(b) in (methods[b] or []) else None) for b in BINDINGS}
        for b in BINDINGS:
            if op[b]:
                taken[b].add(op[b])
        ops.append((canonical, op))
    by_snake = {}
    for b in BINDINGS:
        for m in methods[b] or []:
            if m not in taken[b]:
                by_snake.setdefault(snake(m), {})[b] = m
    for canonical, per in by_snake.items():
        ops.append((canonical, {b: per.get(b) for b in BINDINGS}))
    out = []
    for canonical, op in sorted(ops, key=lambda x: x[0]):
        entry = dict(op)
        missing = [b for b in BINDINGS if op[b] is None and names[b] is not None]
        if missing:
            entry["why"] = {b: reason(f"op:{key}.{canonical}", b) for b in missing}
        out.append(entry)
    return out


def main():
    js = json.loads(pathlib.Path(sys.argv[1]).read_text())
    surfaces = {"wasm": js["wasm"], "napi": js["napi"], "python": python_surface()}
    manifest = json.loads(MANIFEST.read_text())
    classes = {key: spec for key, spec in manifest["classes"].items() if key in CURATED}

    # Every class some binding exports, grouped; anything ungrouped stands alone.
    grouped = {(b, n) for spec in classes.values() for b in BINDINGS if (n := spec.get(b))}
    for key, names in CLASS_GROUPS.items():
        names = dict(zip(BINDINGS, names))
        grouped |= {(b, n) for b, n in names.items() if n}
        spec = {**names, "why": {b: reason(f"class:{key}", b) for b in BINDINGS if names[b] is None} or None}
        spec["operations"] = build_operations(key, names, surfaces)
        classes[key] = spec
    for b in BINDINGS:
        for cls in sorted(surfaces[b]["classes"]):
            if (b, cls) in grouped:
                continue
            key = cls[0].lower() + cls[1:]
            while key in classes:
                key += "_" + b
            names = {x: (cls if x == b else None) for x in BINDINGS}
            classes[key] = {
                **names,
                "why": {x: reason(f"class:{key}", x) for x in BINDINGS if x != b},
                **CLASS_FLAGS.get(key, {}),
                "operations": build_operations(key, names, surfaces),
            }

    # Free functions under canonical names.
    renamed = {(b, n): canonical for canonical, per in FUNCTION_RENAMES.items() for b, n in per.items()}
    functions = {}
    for b in BINDINGS:
        for fn in surfaces[b]["functions"]:
            if fn in DEPRECATED_ALIASES.get(b, {}):
                continue
            canonical = renamed.get((b, fn), snake(fn))
            functions.setdefault(canonical, {x: None for x in BINDINGS})[b] = fn
    previous = manifest.get("functions", {})
    differ = []
    for canonical, entry in functions.items():
        old_why = previous.get(canonical, {}).get("why", {})
        missing = {b: reason(f"fn:{canonical}", b, old_why.get(b, UNCLASSIFIED)) for b in BINDINGS if entry[b] is None}
        if missing:
            entry["why"] = missing
        try:
            entry.update(signature_entry(canonical, entry, surfaces))
        except ValueError as e:
            differ.append(str(e))
    if differ:
        raise SystemExit(
            "Align these, or give each a reason in SIGNATURE_REASONS:\n  " + "\n  ".join(differ)
        )

    # Every method's parameters, curated classes' too.
    for key, spec in classes.items():
        names = {b: spec.get(b) for b in BINDINGS}
        for op in spec.get("operations", []):
            op.pop("params", None)
            op.pop("params_why", None)
            op.pop("settable", None)
            op.pop("settable_why", None)
            op.update(method_signature_entry(key, names, op, surfaces))
            op.update(settable_entry(names, op, surfaces))

    manifest["classes"] = dict(sorted(classes.items()))
    manifest["functions"] = dict(sorted(functions.items()))
    manifest["deprecated"] = DEPRECATED_ALIASES
    manifest["_doc"] = (
        "Every public class, method and free function of each binding, by binding, under one canonical name "
        "(snake_case; spelt camelCase in TS). A null name must be explained in `why`: 'ecosystem: ...' for a "
        "deliberate difference, 'gap: ...' for one still to fix ('gap: unclassified' awaits a decision). "
        "A class a binding lacks is null, explained once in the class's `why`. "
        "tests/dual-backend/bindingParity.test.ts (WASM, NAPI) and crates/alizarin-python/tests/test_binding_parity.py "
        "check each binding exports exactly what is listed here, so anything added to one binding only fails until "
        "it is listed. A function's `params` are its parameters on every binding, `[name, optional]` (snake_case, "
        "optional only with a default or a TS `?`), which the same tests check; `params_why` says why a "
        "function's differ by binding instead. A method's `params` and `params_why` are the same, per operation "
        "(none for a property). A property's `settable` is true when it has a setter on WASM and NAPI; "
        "`settable_why` says why only one has it (Python's writability isn't read: pyo3's descriptors don't "
        "say). `deprecated` lists the old names a binding keeps for one release, "
        "each mapped to its canonical function. Rebuild with scripts/guards/binding_manifest.py."
    )
    print(json.dumps(manifest, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
