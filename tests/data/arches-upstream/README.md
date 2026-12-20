# Arches' own test exports

Graphs and business data from the [Arches](https://github.com/archesproject/arches)
project's `tests/fixtures`, as real exports for alizarin's tests
(PARITY-RESEARCH.md, B-6). Third-party: © the Arches project contributors,
licensed AGPL-3.0, as alizarin is. Taken from Flax & Teal's fork of Arches at
commit `687999b23ddf216e9f9032566142bb98e7505fa3` by
`scripts/fixtures/arches_upstream.py`.

| Case              | Graph (`tests/fixtures/…`)                                            | Business data (`tests/fixtures/…`)                                                   |
|-------------------|-----------------------------------------------------------------------|--------------------------------------------------------------------------------------|
| `resource_export` | `resource_graphs/resource_export_test.json`                           | `data/json/resource_export_business_data_truth.json`                                 |
| `data_types`      | `testing_prj/testing_prj/pkg/graphs/resource_models/Data_Type_Model.json` | `testing_prj/testing_prj/pkg/business_data/Data_Type_Testing_Model_2019-08-15_18-40-35.json` |
| `spatial_views`   | `resource_graphs/SpatialViews_Test_Model.json`                        | `data/json/SpatialViews_Test_Model_Data.json`                                        |
| `jsonld`          | `jsonld_base/models/test_2_complex_object.json`                       | `jsonld_base/data/test_2_instances.json`                                             |

## Changes from the originals

The business data and the `spatial_views` graph are copied byte for byte.

The `resource_export`, `data_types` and `jsonld` graphs' nodes had no
aliases, which alizarin won't register: the script gives every unaliased
node, the root included, the alias Arches gives a node when it saves a graph
(its name through `__arches_slugify`, made unique with `_n1`, `_n2`…), and
writes the graph as compact JSON. Nothing else in them changes.

## What Arches stored, and what alizarin gives

`spatial_views`' descriptors are as Arches computed them, and Oxford Area 1's
match alizarin's but for:

- concepts: Arches gives the value's label; alizarin needs the RDM loaded
  for it, and the tests load none, so gives the id;
- the url: Arches writes its JSON, alizarin its label (deliberately).

Bat Willow's stored descriptors are stale: they have `""` for its files and
its boolean, which its tile has.

`resource_export`'s are per language (`ar`, `de`, `en`, `en-gb`, `es`…);
alizarin's are "en" only for now.
