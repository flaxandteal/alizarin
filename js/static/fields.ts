/**
 * The static types' field names, core's (Arches') to the wrappers' camelCase,
 * from ./fields.json.
 *
 * A word table rather than case conversion: Arches runs words together
 * (`nodegroupid`, `istopnode`) and spells one field two ways (`graph_id`,
 * `graphid`), so each name is written out. Every field core serialises for a
 * static type (tests/data/static-fields.json, from the Rust structs) must be
 * there, and must name one wrapper field per type:
 * tests/dual-backend/staticWrappers.test.ts. The ORM manifest
 * (scripts/guards/orm_manifest.py) pairs each wrapper field with Python's
 * dataclass field by it.
 *
 * `null` marks a field the wrappers don't expose: core's internals
 * (`__cache`, `__scopes`), and input aliases, which serde introspection lists
 * beside the fields (metadata's `resource_instance_lifecycle_state`, an alias
 * of `resource_instance_lifecycle_state_id`).
 */
import fields from './fields.json';

export const WRAPPER_FIELD_NAMES: Readonly<Record<string, string | null>> = fields;
