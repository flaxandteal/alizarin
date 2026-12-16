/**
 * The wrappers over the handles (js/static/handles): a graph reads every
 * field as core's JSON has it, once, frozen; a tile and a resource read and
 * write through to their handles; the registry gives wrapped resources. The
 * same on both backends.
 *
 * Runs under both:
 *   npx vitest run tests/dual-backend/handleWrappers.test.ts
 *   npx vitest run --config vitest.napi.config.js tests/dual-backend/handleWrappers.test.ts
 */
import { readFileSync } from 'fs';
import { resolve } from 'path';
import { describe, expect, test } from 'vitest';
import { getBackend } from '../../js/backend';
import { WRAPPER_FIELD_NAMES } from '../../js/static/fields';
import { Graph, Resource, ResourceRegistry, Tile } from '../../js/static/handles';
import { GraphMeta, Node, ResourceMetadata, ResourceSummary, TranslatableString } from '../../js/static/wrappers';

const backend = getBackend();
const data = (file: string) => readFileSync(resolve(__dirname, '../data', file), 'utf8');
const MONUMENT = data('models/Monument.json');
const RESOURCES = JSON.parse(data('monument/business_data.json')).business_data.resources;
const FIELDS: Record<string, string[]> = JSON.parse(data('static-fields.json'));

/** A wrapper's value as core's JSON, to compare with the handle's. */
const asJson = (value: any): unknown =>
  Array.isArray(value) ? value.map(asJson) : value?.toJSON ? value.toJSON() : value;

describe(`Graph [${backend} backend]`, () => {
  test('every field reads as core has it', () => {
    const graph = Graph.fromJson(MONUMENT);
    const json: any = graph.handle.toJSON();
    for (const field of FIELDS.graph) {
      const name = WRAPPER_FIELD_NAMES[field]!;
      expect(asJson((graph as any)[name]), `${name} (${field})`).toEqual(json[field] ?? null);
    }
    expect(graph.name).toBeInstanceOf(TranslatableString);
    expect(graph.root).toBeInstanceOf(Node);
    expect(graph.nodes).toHaveLength(433);
  });

  test('one graph per handle, its lists read once', () => {
    const graph = Graph.fromJson(MONUMENT);
    expect(Graph.from(graph.handle)).toBe(graph);
    expect(graph.nodes).toBe(graph.nodes);
    expect(graph.nodes[0]).toBe(graph.nodes[0]);
    expect(graph.getNodeByAlias('caption')).toBe(graph.nodes.find((n) => n.alias === 'caption'));
    expect(graph.getNode(graph.root.nodeId)?.nodeId).toBe(graph.root.nodeId);
    expect(graph.getNodeByAlias('nope')).toBeNull();
    const caption = graph.getNodeByAlias('caption')!;
    expect(graph.getNodegroup(caption.nodegroupId!)?.nodegroupId).toBe(caption.nodegroupId);
    expect(graph.getChildEdges(graph.root.nodeId).length).toBeGreaterThan(0);
    expect(graph.getChildEdges(graph.root.nodeId).every((e) => e.domainNodeId === graph.root.nodeId)).toBe(true);
  });

  test('its meta, as core reads the graph as one', () => {
    const graph = Graph.fromJson(MONUMENT);
    const meta = graph.meta;
    expect(meta).toBeInstanceOf(GraphMeta);
    expect(meta.nodes).toBe(433);
    expect(meta.graphId).toBe(graph.graphId);
  });

  test('a snapshot: writing to what it read throws', () => {
    const graph = Graph.fromJson(MONUMENT);
    expect(() => { graph.nodes[0].alias = 'other'; }).toThrow(TypeError);
    expect(() => { (graph.nodes as Node[]).push(graph.root); }).toThrow(TypeError);
    expect(() => { graph.name.set('Other'); }).toThrow(TypeError);
    // A copy of a node is the caller's to change.
    const copy = graph.nodes[0].copy();
    copy.alias = 'other';
    expect(copy.alias).toBe('other');
  });

  test('overrideDescriptorTemplate changes the graph in place, read again', () => {
    const graph = Graph.fromJson(MONUMENT);
    const before = asJson(graph.functionsXGraphs);
    graph.overrideDescriptorTemplate('name', '<Caption>');
    expect(asJson(graph.functionsXGraphs)).not.toEqual(before);
    expect(asJson(graph.functionsXGraphs)).toEqual((graph.handle.toJSON() as any).functions_x_graphs);
  });

  test('a copy is a new graph', () => {
    const graph = Graph.fromJson(MONUMENT);
    const copy = graph.copy();
    expect(copy).not.toBe(graph);
    copy.overrideDescriptorTemplate('name', '<Caption>');
    expect(asJson(graph.functionsXGraphs)).not.toEqual(asJson(copy.functionsXGraphs));
  });
});

describe(`Tile [${backend} backend]`, () => {
  const TILE = { nodegroup_id: 'ng-1', resourceinstance_id: 'ri-1', tileid: 't-1', sortorder: 0, data: { n1: 'a' } };

  test('reads and writes go through to the handle', () => {
    const tile = Tile.create(TILE);
    expect(tile.tileId).toBe('t-1');
    expect(tile.parentTileId).toBeNull();
    expect(tile.provisionalEdits).toBeNull();
    tile.sortOrder = 2;
    tile.nodegroupId = 'ng-2';
    tile.data.set('n2', 'b');
    expect(tile.toJSON()).toMatchObject({ sortorder: 2, nodegroup_id: 'ng-2', data: { n1: 'a', n2: 'b' } });
  });

  test('a copy is independent', () => {
    const tile = Tile.create(TILE);
    const copy = tile.copy();
    copy.tileId = 't-2';
    expect(tile.tileId).toBe('t-1');
  });
});

describe(`Resource [${backend} backend]`, () => {
  test('its fields, and its tiles written back', () => {
    const resource = Resource.create(structuredClone(RESOURCES[0]));
    expect(resource.resourceInstance).toBeInstanceOf(ResourceMetadata);
    expect(resource.resourceInstance.resourceInstanceId).toBe('d4f610df-3086-5072-a082-b84143d30761');
    // A copy: set it to write an edit back.
    const instance = resource.resourceInstance;
    instance.legacyId = 'legacy-1';
    expect(resource.resourceInstance.legacyId).not.toBe('legacy-1');
    resource.resourceInstance = instance;
    expect(resource.resourceInstance.legacyId).toBe('legacy-1');
    expect(() => { resource.resourceInstance = { nope: true } as any; }).toThrow(/Invalid resourceinstance/);
    expect(resource.tilesLoaded).toBe(true);
    const tiles = resource.tiles!;
    expect(tiles).toHaveLength(38);
    expect(tiles[0]).toBeInstanceOf(Tile);
    // The tiles read are copies; setting them writes the edit back.
    tiles[0].sortOrder = 99;
    expect(resource.tiles![0].sortOrder).not.toBe(99);
    resource.tiles = tiles;
    expect(resource.tiles![0].sortOrder).toBe(99);
    expect(resource.toJSON().tiles![0].sortorder).toBe(99);
    resource.tiles = null;
    expect(resource.tiles).toBeNull();
    expect(resource.tilesLoaded).toBe(false);
  });

  test('metadata reads and writes', () => {
    const resource = Resource.create(structuredClone(RESOURCES[0]));
    resource.metadata = { source: 'test' };
    expect(resource.metadata).toEqual({ source: 'test' });
  });
});

describe(`ResourceRegistry [${backend} backend]`, () => {
  test('full resources and summaries, wrapped', () => {
    const registry = new ResourceRegistry();
    expect(registry.isEmpty).toBe(true);
    registry.mergeFromResources(RESOURCES.map((r: any) => Resource.create(structuredClone(r))), true, false);
    expect(registry.length).toBe(3);
    const id = 'd4f610df-3086-5072-a082-b84143d30761';
    expect(registry.contains(id)).toBe(true);
    expect(registry.hasFull(id)).toBe(true);
    expect(registry.getFull(id)).toBeInstanceOf(Resource);
    expect(registry.getFull(id)!.resourceInstance.resourceInstanceId).toBe(id);
    expect(registry.getSummary(id)).toBeInstanceOf(ResourceSummary);
    expect(registry.getSummary(id)!.resourceInstanceId).toBe(id);
    expect(registry.getAllFull()).toHaveLength(3);
    const graphId = registry.getGraphId(id)!;
    expect(registry.getAllFullForGraph(graphId).every((r) => r instanceof Resource)).toBe(true);
    expect(registry.getFullIdsForGraph(graphId)).toContain(id);
    expect(registry.getFull('nope')).toBeNull();
    expect(registry.getSummary('nope')).toBeNull();
  });
});
