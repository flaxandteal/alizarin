# ORM scenarios

Each `*.json` here is a sequence of ORM steps, played and checked step by step
by every backend:

- TypeScript on WASM and NAPI: `tests/dual-backend/scenarios.test.ts`
- Python: `crates/alizarin-python/tests/test_scenarios.py`

So the ORMs cannot drift on anything a scenario covers. A new scenario is a new
file; both runners pick it up.

## Format

```json
{
  "_doc": "What it shows.",
  "fixture": "view-models",
  "steps": [ ... ]
}
```

`fixture` is a directory under `tests/data/` holding `graph.json` (one graph,
or a `{"graph": [graph]}` file),
`resource.json` (the resource the steps act on) and, optionally,
`collection.json` (its concepts' collection).

## Steps

A step's first key is its kind; each runner has one handler per kind, and an
unknown kind fails.

| Step | Meaning |
|---|---|
| `{"read": path, "forJson": v, "str": s}` | Read the attribute, a view model: its JSON form is `v` and its string form `s` (each checked only when given). `path` is an alias, or aliases through nested groups with a number for one item of a list (`location.address.0.full_address`). |
| `{"unawaited": path, "error": text}` | The attribute chain for `path`, not awaited, used as a string (a template literal, an f-string) must raise, its message containing `text`; it is awaited after. |
| `{"pending": alias, "value": v}` | Read an attribute assigned since the last commit: the value as given, `v` (coercion happens at commit). |
| `{"assign": alias, "value": v}` | Assign `v` (TypeScript `resource[alias] = v`, Python `setattr`). |
| `{"assign_fails": alias, "value": v, "error": text}` | The assignment must raise where it is made, its message containing `text` (an edit the graph rules out). |
| `{"commit": {"upserted": {alias: v}, "removed": [ids]}}` | Commit (`$commit()` / `commit()`): exactly one upserted tile per alias listed, holding `v` for that alias's node, and these tile ids removed. |
| `{"commit_fails": text}` | The commit must raise, its message containing `text`; nothing is applied. |
| `{"describe": alias, "field": f, "group": g}` | The attribute's view model names its field `f` (`describeField()`, Python's `describe_field()`) and its group `g` (`describeFieldGroup()`, `describe_field_group()`). |
| `{"card_read": path, "forJson": v, "str": s}` | As `read`, by card traversal: `path` is card slugs, a number for one instance of a multi-valued card, then a widget's node alias (`part.0.part_label`). |
| `{"card_count": path, "count": n}` | The multi-valued card at `path` has `n` instances. |
| `{"card_pending": path, "value": v}` | As `pending`, by card traversal. |
| `{"card_assign": path, "value": v}` | As `assign`, by card traversal (`card[widget] = v`, Python `setattr`). |

The model the fixture's graph defines is named as the graph (`graph.json`'s
`name`), on every runner.
