# Association costs: edge weights for hop-budget queries — design note

Status: proposal (decided 13 Dec 2026: the cost table in alizarin, the
budgeted search in Rós Madair). No code yet.

## Why

A query that follows links between resources ("everything within two hops
of this monument") treats every hop alike. Some links bind closely (a part of
a building, `P46 is composed of`), others loosely (a document that mentions
it, `P67 refers to`). A **cost** per hop lets a query spend a **budget**
instead of counting hops: close associations are cheap, loose ones dear.

Ontologies rarely carry this. RDF/OWL edges are bare triples (a weight needs
reification or RDF-star), and Arches' `edges` hold only domain, range and
`ontologyproperty`. Weighted traversal lives in graph databases and in
semantic-similarity work. So the table is alizarin's own, carried with the
graph, and something Arches keeps but ignores.

## The split

- **Alizarin (core, every binding):** the cost table, its validation, and
  the cost of each resource link in a resource: the edge list a search
  needs. One definition, so every backend and Rós Madair agree.
- **Rós Madair:** the bounded search (Dijkstra with a budget) over its link
  index, which it already builds at emit time. Alizarin has no
  whole-dataset traversal; adding one would duplicate RM's engine.

## What a hop is

A hop is a resource link: a value of a `resource-instance` or
`resource-instance-list` node, from the resource holding the tile to the
resource it names. Its property, most specific first:

1. the value's own `ontologyProperty` (Arches writes one per link);
2. the node config's `graphs[]` entry for the target's graph;
3. the ontology property of the edge into the node.

The reverse direction uses `inverseOntologyProperty` the same way.

Steps inside one resource (node to node) are not hops: v1 prices links
between resources only.

## The table

In the graph's `config` (Arches' free JSON field on the graph, so it
survives an Arches import and export, which ignore unknown keys; to check
against a real round trip), under `association_costs`:

```json
{
  "association_costs": {
    "default": 1.0,
    "properties": {
      "http://www.cidoc-crm.org/cidoc-crm/P46_is_composed_of": 0.25,
      "http://www.cidoc-crm.org/cidoc-crm/P67_refers_to": 3.0
    }
  }
}
```

A node can override the table for its links with `association_cost` in its
config (a number, or `{"forward": n, "inverse": n}`).

A link's cost, first that applies: the node's override; the table's cost for
its property; the table's `default`; 1.0 (with no table, every hop costs 1,
so a budget of n is n hops). The inverse of a property costs what the
property does unless the table names the inverse URI itself.

Costs are finite and ≥ 0 (Dijkstra needs that); anything else is refused
when the table is read or set, naming the key.

## Core API (sketch)

- `AssociationCosts` (serde): `default`, `properties`; read from a graph
  with `association_costs(graph) -> Result<AssociationCosts>`.
- `link_cost(graph, node, value, direction) -> f64`, by the rules above.
- `resource_links_from_json(resource_json, graph) -> Vec<ResourceLink>`, where
  `ResourceLink { from, to, node, property, inverse_property, cost,
  inverse_cost }`: one per link value. Rós Madair indexes these. The
  bindings wrap the `_from_json` form.
- A mutation `SetAssociationCost { property | node, cost }`, so the table is
  edited as the rest of a graph is (and realign treats it as data-free).

Parity as for any new output: a route in `output_parity_test.rs` (a fixture
with two linked resources and a table), the same route on WASM, NAPI and
Python, the functions in `tests/binding-parity.json`.

## Rós Madair's side

Dijkstra from the seed resources over the link index, stopping at the
budget; a result carries its cost (the cheapest path), which can rank or
decay scores. Hop counts become the special case of a table with no entries.

## Open

- The table in `graph.config` or a sidecar beside the graph: the config
  travels with the graph but is per graph, while a property's cost is
  usually the same across a project's models.
- Per-instance overrides (a single link dearer than its property): not in
  v1; the value's own property already picks the cost.
- Whether steps inside a resource should ever cost (a deep nested group).
