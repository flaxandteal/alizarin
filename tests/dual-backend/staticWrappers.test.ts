/**
 * The static types' wrappers (js/static, notes/static-wrapper-design.md):
 * every field core writes has its camelCase getter and setter, by the word
 * table, and the wrappers read and write core's JSON the same way on both
 * backends.
 *
 * Runs under both:
 *   npx vitest run tests/dual-backend/staticWrappers.test.ts
 *   npx vitest run --config vitest.napi.config.js tests/dual-backend/staticWrappers.test.ts
 */
import { readFileSync } from 'fs';
import { resolve } from 'path';
import { describe, expect, test } from 'vitest';
import { getBackend, summaryToMetadata } from '../../js/backend';
import { setCurrentLanguage, getCurrentLanguage } from '../../js/utils';
import { WRAPPER_FIELD_NAMES } from '../../js/static/fields';
import {
  Card,
  CardsXNodesXWidgets,
  Constraint,
  DescriptorString,
  Edge,
  FunctionsXGraphs,
  GraphMeta,
  JsonWrapper,
  Node,
  Nodegroup,
  Publication,
  ResourceDescriptors,
  ResourceMetadata,
  ResourceReference,
  ResourceSummary,
  TranslatableString,
} from '../../js/static/wrappers';
import { Graph, Resource, Tile } from '../../js/static/handles';

const backend = getBackend();

/** A card as Arches writes one: core requires each of these. */
const card = (extra: object) => Card.create({
  active: true, cardid: 'c1', component_id: 'comp', constraints: [], graph_id: 'g1', helpenabled: false,
  helptext: {}, helptitle: {}, instructions: {}, nodegroup_id: 'ng1', visible: true, name: { en: 'Card' },
  ...extra,
});
const FIELDS: Record<string, string[]> = JSON.parse(
  readFileSync(resolve(__dirname, '../data/static-fields.json'), 'utf8'),
);

/** Each type core serialises, and its wrapper. */
const WRAPPERS: Record<string, Function> = {
  card: Card,
  cards_x_nodes_x_widgets: CardsXNodesXWidgets,
  constraint: Constraint,
  edge: Edge,
  functions_x_graphs: FunctionsXGraphs,
  graph_meta: GraphMeta,
  node: Node,
  nodegroup: Nodegroup,
  publication: Publication,
  resource_descriptors: ResourceDescriptors,
  resource_metadata: ResourceMetadata,
  resource_reference: ResourceReference,
  resource_summary: ResourceSummary,
  // Over a handle (js/static/handles).
  graph: Graph,
  resource: Resource,
  tile: Tile,
};
/** A graph is a snapshot: its wrapper has getters only. */
const READ_ONLY = new Set(['graph']);
/** Fields kept by another: setting a resource's `tiles` sets `tilesLoaded`. */
const DERIVED = new Set(['resource.tiles_loaded']);

describe('every field core writes has one wrapper name', () => {
  test('every static type has a wrapper', () => {
    expect(Object.keys(WRAPPERS).sort()).toEqual(Object.keys(FIELDS).sort());
  });

  test.each(Object.keys(FIELDS))('%s: each field is in the word table, one name per field', (type) => {
    const names = FIELDS[type].map((field) => {
      expect(field in WRAPPER_FIELD_NAMES, `${type}.${field} is not in js/static/fields.ts`).toBe(true);
      return WRAPPER_FIELD_NAMES[field];
    }).filter((name) => name !== null);
    expect(new Set(names).size, `${type}: two fields share a wrapper name`).toBe(names.length);
  });

  test.each(Object.entries(WRAPPERS))(
    '%s: its wrapper reads (and, unless read-only, writes) each field',
    (type, wrapper) => {
      const proto = wrapper.prototype;
      for (const field of FIELDS[type]) {
        const name = WRAPPER_FIELD_NAMES[field];
        if (name === null) continue;
        const descriptor = Object.getOwnPropertyDescriptor(proto, name);
        expect(descriptor?.get, `${type}: no getter ${name} (for ${field})`).toBeTypeOf('function');
        const writable = !READ_ONLY.has(type) && !DERIVED.has(`${type}.${field}`);
        expect(typeof descriptor?.set, `${type}: ${name} (for ${field}) should be ${writable ? 'settable' : 'read-only'}`)
          .toBe(writable ? 'function' : 'undefined');
      }
    },
  );
});

describe(`wrappers over core's JSON [${backend} backend]`, () => {
  test('a node built by core reads camelCase, and serialises as core does', () => {
    const node = Node.create({
      nodeid: 'n1', name: 'Name', alias: 'name', datatype: 'string', graph_id: 'g1', nodegroup_id: 'ng1',
    });
    expect(node).toBeInstanceOf(Node);
    expect(node).toBeInstanceOf(JsonWrapper);
    expect(node.nodeId).toBe('n1');
    expect(node.nodegroupId).toBe('ng1');
    expect(node.isTopNode).toBe(false);
    expect(node.config).toEqual({});
    // Core omits these when empty; the wrapper reads null.
    expect(node.isImmutable).toBeNull();
    expect(node.sourceIdentifierId).toBeNull();
    expect('source_identifier_id' in node.toJSON()).toBe(false);
    expect(JSON.parse(JSON.stringify(node)).nodeid).toBe('n1');
  });

  test('writes go to the JSON; null omits an optional field again', () => {
    const node = Node.create({ nodeid: 'n1', name: 'N', datatype: 'string', graph_id: 'g1' });
    node.isImmutable = true;
    expect(node.toJSON().is_immutable).toBe(true);
    node.isImmutable = null;
    expect('is_immutable' in node.toJSON()).toBe(false);
    node.sortOrder = 3;
    expect(new Node(node.toJSON()).sortOrder).toBe(3);
  });

  test('a copy is independent', () => {
    const node = Node.create({ nodeid: 'n1', name: 'N', datatype: 'string', graph_id: 'g1' });
    const copy = node.copy();
    copy.name = 'Other';
    expect(node.name).toBe('N');
  });

  test('nested static types read as their wrappers', () => {
    const c = card({
      name: { en: 'Card', ga: 'Cárta' },
      constraints: [{ card_id: 'c1', constraintid: 'k1', nodes: ['n1'], uniquetoallinstances: true }],
    });
    expect(c.name).toBeInstanceOf(TranslatableString);
    expect(c.name.get('ga')).toBe('Cárta');
    expect(c.constraints[0]).toBeInstanceOf(Constraint);
    expect(c.constraints[0].uniqueToAllInstances).toBe(true);
    // Writes through the nested wrapper reach the card's JSON.
    c.constraints[0].nodes = ['n1', 'n2'];
    expect(c.toJSON().constraints[0].nodes).toEqual(['n1', 'n2']);
  });

  test('a plain string sets the current language, keeping the others', () => {
    const previous = getCurrentLanguage();
    try {
      setCurrentLanguage('ga');
      const c = card({});
      c.name = 'Cárta';
      expect(c.toJSON().name).toEqual({ en: 'Card', ga: 'Cárta' });
      expect(String(c.name)).toBe('Cárta');
    } finally {
      setCurrentLanguage(previous);
    }
  });

  test('Node.compare compares by ids, through core', () => {
    const a = Node.create({ nodeid: 'n1', name: 'A', datatype: 'string', graph_id: 'g1', nodegroup_id: 'ng1' });
    expect(Node.compare(a, a.copy())).toBe('same');
    const b = a.copy();
    b.nodeId = 'n2';
    expect(Node.compare(a, b)).not.toBe('same');
  });

  test('summaries from business data, by core', () => {
    const summaries = ResourceSummary.fromBusinessData(JSON.stringify({
      business_data: { resources: [{ resourceinstance: { resourceinstanceid: 'r1', graph_id: 'g1', name: '' }, tiles: [] }] },
    }));
    expect(summaries).toHaveLength(1);
    expect(summaries[0]).toBeInstanceOf(ResourceSummary);
    expect(summaries[0].resourceInstanceId).toBe('r1');
    expect(summaries[0].name).toBe('<Unnamed>');
    expect(summaries[0].lifecycleStateConflict).toEqual([]);
  });

  test("a summary's metadata, by core", () => {
    const summary = ResourceSummary.create({ resourceinstanceid: 'r1', graph_id: 'g1', name: 'One' });
    const meta = summary.toMetadata();
    expect(meta).toBeInstanceOf(ResourceMetadata);
    expect(meta.toJSON()).toEqual(summaryToMetadata(summary.toJSON()));
    expect(meta.resourceInstanceId).toBe('r1');
    expect(meta.name).toBe('One');
  });

  test('empty descriptors, as core reads them', () => {
    const descriptors = ResourceDescriptors.empty();
    expect(descriptors.isEmpty()).toBe(true);
    descriptors.mapPopup = '';
    expect(descriptors.isEmpty()).toBe(false);
    // In the current language, as core keeps them: by language
    expect(descriptors.toJSON()).toEqual({ [getCurrentLanguage()]: { map_popup: '' } });
  });

  test('descriptors are strings in the current language, holding every language', () => {
    const before = getCurrentLanguage();
    try {
      const descriptors = ResourceDescriptors.create({
        de: { name: 'Mühle' },
        ga: { name: 'Muileann', description: 'Cur síos' },
        slug: 'mill',
      });
      setCurrentLanguage('ga');
      const name = descriptors.name!;
      expect(name).toBeInstanceOf(DescriptorString);
      expect(name).toBeInstanceOf(String);
      expect(String(name)).toBe('Muileann');
      expect(name.language).toBe('ga');
      expect(name.get('de')).toBe('Mühle');
      expect(name.languages).toEqual(['de', 'ga']);
      expect(`${descriptors.description}`).toBe('Cur síos');
      expect(JSON.stringify({ name })).toBe('{"name":"Muileann"}');

      // A language it hasn't: "en", else the lowest code it has
      setCurrentLanguage('fr');
      expect(String(descriptors.name)).toBe('Mühle');
      // Among the languages that have the field
      expect(String(descriptors.description)).toBe('Cur síos');

      // A plain string sets the current language's, keeping the others'
      descriptors.name = 'Moulin';
      expect(descriptors.toJSON()).toEqual({
        de: { name: 'Mühle' },
        fr: { name: 'Moulin' },
        ga: { name: 'Muileann', description: 'Cur síos' },
        slug: 'mill',
      });
      // A map replaces every language's; null removes it in all
      descriptors.name = { en: 'Mill' };
      expect(descriptors.get('name', 'ga')!.translations).toEqual({ en: 'Mill' });
      descriptors.name = null;
      expect(descriptors.name).toBeNull();
      // The languages stay, with their other descriptors
      expect(descriptors.languages).toEqual(['de', 'en', 'fr', 'ga']);
      expect(String(descriptors.description)).toBe('Cur síos');
    } finally {
      setCurrentLanguage(before);
    }
  });
});

describe('TranslatableString', () => {
  test('falls back from the language to English to the lowest code', () => {
    expect(new TranslatableString({ ga: 'Dia duit', en: 'Hello' }).get('fr')).toBe('Hello');
    expect(new TranslatableString({ ga: 'Dia duit', de: 'Hallo' }).get('fr')).toBe('Hallo');
    expect(new TranslatableString({}).get('fr')).toBe('');
  });

  test('from text is in the current language; from a map, a copy', () => {
    expect(TranslatableString.from('Hi', 'ga').toJSON()).toEqual({ ga: 'Hi' });
    const map = { en: 'Hi' };
    const copy = TranslatableString.from(map);
    copy.set('Dia duit', 'ga');
    expect(map).toEqual({ en: 'Hi' });
  });
});
