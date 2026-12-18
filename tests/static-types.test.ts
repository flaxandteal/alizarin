import { describe, it, expect, beforeAll } from 'vitest';
import {
  Graph,
  Node,
  Edge,
  Nodegroup,
  Resource,
  Tile,
  StaticValue,
  GraphMeta,
  Constraint,
  Card,
  CardsXNodesXWidgets,
  FunctionsXGraphs,
  Publication,
  TranslatableString,
} from '../js/static-types';
import { initWasmForTests } from './wasm-init';

// The static types through their wrappers, on either backend (this file ran
// on WASM only while it built the backend's classes, G-2).
describe('Static Types', () => {
  beforeAll(async () => {
    // Initialize WASM module for tests
    await initWasmForTests();
  });
  describe('TranslatableString', () => {
    it('should create translatable string with single language', () => {
      const str = TranslatableString.from('Hello World', 'en');

      expect(str.toString()).toBe('Hello World');
      expect(str.languages).toEqual(['en']);
      expect(str.get('en')).toBe('Hello World');
    });

    it('should handle multiple languages', () => {
      const translations = {
        'en': 'Hello',
        'fr': 'Bonjour',
        'es': 'Hola'
      };

      const str = TranslatableString.from(translations);

      expect(str.toString()).toBe('Hello');
      expect(str.get('en')).toBe('Hello');
      expect(str.get('fr')).toBe('Bonjour');
    });

    it('should copy translatable string', () => {
      const original = TranslatableString.from('Test', 'en');
      const copy = TranslatableString.from(original.toJSON());

      expect(copy.toString()).toBe('Test');
      expect(copy.languages).toEqual(['en']);
      expect(copy).not.toBe(original);
      copy.set('Changed', 'en');
      expect(original.toString()).toBe('Test');
    });

    it('should convert to JSON', () => {
      const str = TranslatableString.from({
        en: 'English',
        fr: 'Français'
      });

      const json = str.toJSON();
      expect(json).toEqual({
        en: 'English',
        fr: 'Français'
      });
    });
  });

  describe('GraphMeta', () => {
    it('should create graph metadata', () => {
      const metaData = {
        graphid: 'test-graph-123',
        name: { en: 'Test Graph' },  // Core's language map
        author: 'Test Author',
        description: { en: 'Test Description' },  // Plain object
        isresource: true,
        cards: null,
        cards_x_nodes_x_widgets: null,
        color: null,
        edges: null,  // Counts, not arrays
        is_editable: null,
        nodes: null,  // Counts, not arrays
        nodegroups: null,  // Count, not array
        relatable_resource_model_ids: [],
        slug: null,
        subtitle: { en: '' },  // Plain object
        template_id: '',
        version: '',
        config: {},
        deploymentdate: null,
        deploymentfile: null,
        functions_x_graphs: null,
        iconclass: '',
        jsonldcontext: null,
        ontology_id: null,
        publication: null,
        resource_2_resource_constraints: []
      } as any;
      const meta = GraphMeta.create(metaData);

      expect(meta.graphId).toBe('test-graph-123');
      expect(meta.author).toBe('Test Author');
      expect(meta.isResource).toBe(true);
      expect(meta.name?.toString()).toBe('Test Graph');
    });

    it('should handle minimal metadata', () => {
      const meta = GraphMeta.create({ graphid: 'minimal-graph' });

      expect(meta.graphId).toBe('minimal-graph');
      expect(meta.author).toBeNull();
    });
  });

  describe('StaticValue', () => {
    it('should create basic value', () => {
      const value = new StaticValue({ id: 'test-id', value: 'Test Value' });
      
      expect(value).toBeDefined();
      expect(value.id).toBe('test-id');
      expect(value.value).toBe('Test Value');
      expect(value.toString()).toBe('Test Value');
    });

    it('should handle different value types', () => {
      const stringValue = new StaticValue({ id: 'str-id', value: 'String' });
      const numberValue = new StaticValue({ id: 'num-id', value: '42' });
      
      expect(stringValue).toBeDefined();
      expect(stringValue.value).toBe('String');
      expect(numberValue).toBeDefined();
      expect(numberValue.value).toBe('42');
    });
    
    it('should create value with static method', () => {
      const value = StaticValue.create('concept-123', 'string', 'Test Value', 'en');
      
      expect(value).toBeDefined();
      expect(value.value).toBe('Test Value');
      expect(value.id).toBeDefined();
    });
  });

  describe('Tile', () => {
    it('should create tile with basic properties', () => {
      const tile = Tile.create({
        tileid: 'tile-123',
        nodegroup_id: 'nodegroup-456',
        resourceinstance_id: 'resource-789',
        data: {},
        parenttile_id: null,
        provisionaledits: null,
        sortorder: null
      } as any);

      expect(tile.tileId).toBe('tile-123');
      expect(tile.nodegroupId).toBe('nodegroup-456');
      expect(tile.resourceInstanceId).toBe('resource-789');
      expect(tile.data).toBeInstanceOf(Map);
      expect(tile.parentTileId).toBe(null);
      expect(tile.provisionalEdits).toBe(null);
      expect(tile.sortOrder).toBe(null);
    });

    it('should convert object data to Map', () => {
      const objectData = {
        'node-1': 'value1',
        'node-2': 'value2',
        'node-3': 42
      };

      const tile = Tile.create({
        tileid: 'tile-map',
        nodegroup_id: 'ng-1',
        resourceinstance_id: 'res-1',
        data: objectData,
        parenttile_id: null,
        provisionaledits: null,
        sortorder: null
      } as any);

      expect(tile.data).toBeInstanceOf(Map);
      expect(tile.data.get('node-1')).toBe('value1');
      expect(tile.data.get('node-2')).toBe('value2');
      expect(tile.data.get('node-3')).toBe(42);
    });

    it('should handle Map data directly', () => {
      const mapData = new Map([
        ['node-a', 'valueA'],
        ['node-b', 'valueB']
      ]);

      const tile = Tile.create({
        tileid: 'tile-direct-map',
        nodegroup_id: 'ng-2',
        resourceinstance_id: 'res-2',
        data: mapData,
        parenttile_id: null,
        provisionaledits: null,
        sortorder: null
      } as any);

      expect(tile.data).toBeInstanceOf(Map);
      expect(tile.data.get('node-a')).toBe('valueA');
      expect(tile.data.get('node-b')).toBe('valueB');
    });

    it('should handle various data types in Map values', () => {
      const tile = Tile.create({
        tileid: 'tile-types',
        nodegroup_id: 'ng-3',
        resourceinstance_id: 'res-3',
        data: {
          'string-node': 'text value',
          'number-node': 123,
          'boolean-node': true,
          'null-node': null,
          'array-node': ['item1', 'item2', 'item3'],
          'object-node': { key: 'value', nested: { deep: 'data' } }
        },
        parenttile_id: null,
        provisionaledits: null,
        sortorder: null
      } as any);

      expect(tile.data.get('string-node')).toBe('text value');
      expect(tile.data.get('number-node')).toBe(123);
      expect(tile.data.get('boolean-node')).toBe(true);
      expect(tile.data.get('null-node')).toBe(null);
      expect(tile.data.get('array-node')).toEqual(['item1', 'item2', 'item3']);
      expect(tile.data.get('object-node')).toEqual({ key: 'value', nested: { deep: 'data' } });
    });

    it('should create tile without tileid and generate one with ensureId', () => {
      const tile = Tile.create({
        tileid: null,
        nodegroup_id: 'ng-4',
        resourceinstance_id: 'res-4',
        data: {},
        parenttile_id: null,
        provisionaledits: null,
        sortorder: null
      } as any);

      expect(tile.tileId).toBe(null);

      // The handle's own (core's tile has no id until one is made).
      const generatedId = tile.handle.ensureId();

      expect(generatedId).toBeDefined();
      expect(typeof generatedId).toBe('string');
      expect(generatedId.length).toBeGreaterThan(0);
      expect(tile.tileId).toBe(generatedId);
    });

    it('should not change existing tileid when calling ensureId', () => {
      const originalId = 'existing-tile-id';
      const tile = Tile.create({
        tileid: originalId,
        nodegroup_id: 'ng-5',
        resourceinstance_id: 'res-5',
        data: {},
        parenttile_id: null,
        provisionaledits: null,
        sortorder: null
      } as any);

      const returnedId = tile.handle.ensureId();

      expect(returnedId).toBe(originalId);
      expect(tile.tileId).toBe(originalId);
    });

    it('should create child tile with parenttile_id', () => {
      const parentTile = Tile.create({
        tileid: 'parent-tile-123',
        nodegroup_id: 'ng-parent',
        resourceinstance_id: 'res-1',
        data: {},
        parenttile_id: null,
        provisionaledits: null,
        sortorder: null
      } as any);

      const childTile = Tile.create({
        tileid: 'child-tile-456',
        nodegroup_id: 'ng-child',
        resourceinstance_id: 'res-1',
        data: {},
        parenttile_id: parentTile.tileId,
        provisionaledits: null,
        sortorder: 1
      } as any);

      expect(childTile.parentTileId).toBe('parent-tile-123');
      expect(childTile.sortOrder).toBe(1);
    });

    it('should handle provisionaledits', () => {
      const provisionalEdits = [
        { action: 'create', data: { some: 'data' } },
        { action: 'update', data: { other: 'data' } }
      ];

      const tile = Tile.create({
        tileid: 'tile-provisional',
        nodegroup_id: 'ng-6',
        resourceinstance_id: 'res-6',
        data: {},
        parenttile_id: null,
        provisionaledits: provisionalEdits,
        sortorder: null
      } as any);

      expect(tile.provisionalEdits).toEqual(provisionalEdits);
      expect(tile.provisionalEdits).toHaveLength(2);
    });

    it('should handle empty data map', () => {
      const tile = Tile.create({
        tileid: 'tile-empty',
        nodegroup_id: 'ng-7',
        resourceinstance_id: 'res-7',
        data: {},
        parenttile_id: null,
        provisionaledits: null,
        sortorder: null
      } as any);

      expect(tile.data).toBeInstanceOf(Map);
      expect(tile.data.size).toBe(0);
    });

    it('should handle sortorder values', () => {
      const tile1 = Tile.create({
        tileid: 'tile-sort-1',
        nodegroup_id: 'ng-8',
        resourceinstance_id: 'res-8',
        data: {},
        parenttile_id: null,
        provisionaledits: null,
        sortorder: 0
      } as any);

      const tile2 = Tile.create({
        tileid: 'tile-sort-2',
        nodegroup_id: 'ng-8',
        resourceinstance_id: 'res-8',
        data: {},
        parenttile_id: null,
        provisionaledits: null,
        sortorder: 5
      } as any);

      expect(tile1.sortOrder).toBe(0);
      expect(tile2.sortOrder).toBe(5);
    });

    it('should handle complex nested data structures', () => {
      const complexData = {
        'node-values': [
          new StaticValue({ id: 'val1', value: 'First Value' }),
          new StaticValue({ id: 'val2', value: 'Second Value' })
        ],
        'node-object': { 'nested-key': 'nested-value' },
        'node-mixed': {
          strings: ['a', 'b', 'c'],
          numbers: [1, 2, 3],
          nested: {
            deep: {
              value: 'very nested'
            }
          }
        }
      };

      const tile = Tile.create({
        tileid: 'tile-complex',
        nodegroup_id: 'ng-9',
        resourceinstance_id: 'res-9',
        data: complexData,
        parenttile_id: null,
        provisionaledits: null,
        sortorder: null
      } as any);

      expect(tile.data).toBeInstanceOf(Map);
      const values = tile.data.get('node-values') as any[];
      expect(values).toHaveLength(2);
      expect(values[0].value).toBe('First Value');

      const nestedObj = tile.data.get('node-object') as any;
      expect(nestedObj['nested-key']).toBe('nested-value');

      const mixed = tile.data.get('node-mixed') as any;
      expect(mixed.strings).toEqual(['a', 'b', 'c']);
      expect(mixed.nested.deep.value).toBe('very nested');
    });
  });

  describe('Nodegroup', () => {
    it('should create nodegroup', () => {
      const nodegroupData = {
        nodegroupid: 'ng-123',
        cardinality: 'n' as '1' | 'n',
        legacygroupid: null,
        parentnodegroup_id: null
      };

      const nodegroup = Nodegroup.create(nodegroupData);

      expect(nodegroup.nodegroupId).toBe('ng-123');
      expect(nodegroup.cardinality).toBe('n');
      expect(nodegroup.legacyGroupId).toBe(null);
    });
  });

  describe('Edge', () => {
    it('should create edge', () => {
      const edgeData = {
        edgeid: 'edge-123',
        domainnode_id: 'parent-node',
        rangenode_id: 'child-node',
        description: 'Test edge description',
        graph_id: 'test-graph',
        name: 'Test Edge',
        ontologyproperty: 'http://example.org/hasChild'
      };
      
      const edge = Edge.create(edgeData);

      expect(edge.edgeId).toBe('edge-123');
      expect(edge.domainNodeId).toBe('parent-node');
      expect(edge.rangeNodeId).toBe('child-node');
      expect(edge.description).toBe('Test edge description');
    });
  });

  describe('Node', () => {
    it('should create node with properties', () => {
      const nodeData = {
        nodeid: 'node-123',
        name: 'Test Node',
        alias: 'test_node',
        datatype: 'string',
        istopnode: true,
        description: 'Test node description',
        exportable: true,
        fieldname: 'TestField',
        graph_id: 'test-graph',
        hascustomalias: false,
        is_collector: false,
        isrequired: false,
        issearchable: true,
        nodegroup_id: 'ng-1',
        sortorder: 1,
        config: {},
        ontologyclass: null,
        parentproperty: null,
        sourcebranchpublication_id: null
      };
      
      const node = Node.create(nodeData);

      expect(node.nodeId).toBe('node-123');
      expect(node.name).toBe('Test Node');
      expect(node.alias).toBe('test_node');
      expect(node.datatype).toBe('string');
      expect(node.isTopNode).toBe(true);
      expect(node.description?.toString()).toBe('Test node description');
    });

    it('should handle node configuration', () => {
      const nodeData = {
        nodeid: 'config-node',
        name: 'Config Node',
        alias: 'config_node',
        datatype: 'string',
        istopnode: false,
        description: 'Node with config',
        exportable: true,
        fieldname: 'ConfigField',
        graph_id: 'test-graph',
        hascustomalias: false,
        is_collector: false,
        isrequired: false,
        issearchable: true,
        nodegroup_id: 'ng-1',
        sortorder: 1,
        config: { 
          placeholder: 'Enter text',
          maxlength: 255 
        },
        ontologyclass: null,
        parentproperty: null,
        sourcebranchpublication_id: null
      };
      
      const node = Node.create(nodeData);

      expect((node.config as any)?.placeholder).toBe('Enter text');
      expect((node.config as any)?.maxlength).toBe(255);
    });

    it('should compare nodes', () => {
      const nodeData1 = {
        nodeid: 'node-1',
        name: 'Node 1',
        alias: 'node1',
        datatype: 'string',
        istopnode: false,
        description: 'First node',
        exportable: true,
        fieldname: 'Field1',
        graph_id: 'test-graph',
        hascustomalias: false,
        is_collector: false,
        isrequired: false,
        issearchable: true,
        nodegroup_id: 'ng-1',
        sortorder: 1,
        config: {},
        ontologyclass: null,
        parentproperty: null,
        sourcebranchpublication_id: null
      };
      
      const nodeData2 = {
        ...nodeData1,
        nodeid: 'node-2'
      };
      
      const node1 = Node.create(nodeData1);
      const node2 = Node.create(nodeData2);

      // The same node but for its id.
      expect(Node.compare(node1, node2)).toBe('nodeid_conflict');
    });
  });

  describe('Graph.new', () => {
    it('should create graph', () => {
      const graph = Graph.new({
        name: 'Test Graph',
        rootAlias: 'test_graph',
        isResource: true,
        author: 'Test Author',
        description: 'A test graph for unit testing'
      });

      expect(graph).toBeDefined();
      expect(graph.graphId).toBeDefined();
      expect(graph.name?.toString()).toBe('Test Graph');
      expect(graph.author).toBe('Test Author');
      expect(graph.description?.toString()).toBe('A test graph for unit testing');
      expect(graph.isResource).toBe(true);
      expect(graph.publication).not.toBeNull();
    });

    it('should give the root the graph id given, and the alias', () => {
      const graph = Graph.new({
        name: 'Test Graph with Nodes',
        rootAlias: 'with_nodes',
        isResource: true,
        graphId: 'test-graph-123'
      });

      expect(graph.graphId).toBe('test-graph-123');
      expect(graph.root?.graphId).toBe('test-graph-123');
      expect(graph.root?.alias).toBe('with_nodes');
      expect(graph.root?.isTopNode).toBe(true);
      expect(graph.root?.name).toBe('Test Graph with Nodes');
    });

    it('should always create a root node, and only that', () => {
      const graph = Graph.new({ name: 'No Root Graph', rootAlias: 'no_root', isResource: true });

      expect(graph.root?.isTopNode).toBe(true);
      expect(graph.nodes).toHaveLength(1);
      expect(graph.nodes[0].nodeId).toBe(graph.root?.nodeId);
    });

    it('should make the id from the name, and a branch root a collector', () => {
      const a = Graph.new({ name: 'Same Name', rootAlias: 'same', isResource: true });
      const b = Graph.new({ name: 'Same Name', rootAlias: 'same', isResource: true });
      expect(a.graphId).toBe(b.graphId);

      const branch = Graph.new({ name: 'Same Name', rootAlias: 'same', isResource: false });
      expect(branch.graphId).not.toBe(a.graphId);
      expect(branch.root?.nodegroupId).toBe(branch.root?.nodeId);
    });

    it('should leave out the publication when not published', () => {
      const graph = Graph.new({ name: 'Draft', rootAlias: 'draft', isResource: true }, false);
      expect(graph.publication).toBeNull();
    });
  });

  describe('Resource', () => {
    it('should require proper constructor data structure', () => {
      // Core needs the resource's `resourceinstance`.
      expect(() => {
        Resource.create({} as any);
      }).toThrow();
    });

    it('should return tiles with Map data (regression test for tiles getter)', () => {
      // A resource's tiles are Tiles whose data is a Map, not a plain object
      // (bug fix: the getter was calling to_json() instead)
      const resource = Resource.create({
        resourceinstance: {
          resourceinstanceid: 'res-123',
          graph_id: 'graph-456',
          name: 'Test Resource',
          descriptors: {},
          legacyid: null,
          graph_publication_id: null,
          createdtime: null,
          editedtime: null
        },
        tiles: [
          {
            tileid: 'tile-1',
            nodegroup_id: 'ng-1',
            resourceinstance_id: 'res-123',
            data: {
              'node-a': 'value-a',
              'node-b': 42
            },
            parenttile_id: null,
            provisionaledits: null,
            sortorder: 0
          }
        ]
      } as any);

      const tiles = resource.getTiles();
      expect(Array.isArray(tiles)).toBe(true);
      expect(tiles.length).toBe(1);

      const tile = tiles[0];
      expect(tile).toBeInstanceOf(Tile);
      // The key assertion: tile.data should be a Map, not a plain object
      expect(tile.data).toBeInstanceOf(Map);
      expect(tile.data.get('node-a')).toBe('value-a');
      expect(tile.data.get('node-b')).toBe(42);
      expect(tile.data.has('node-a')).toBe(true);
    });
  });

  describe('Integration', () => {
    it('should create complete graph structure', () => {
      // Graph.new creates a simple graph with just a root node
      const graph = Graph.new({
        name: 'Integration Test Graph',
        rootAlias: 'integration',
        isResource: true,
        graphId: 'integration-graph',
        author: 'Test Author',
        description: 'A test graph'
      });

      expect(graph.nodes).toHaveLength(1);
      expect(graph.edges).toHaveLength(0);
      expect(graph.nodegroups).toHaveLength(0);
      expect(graph.root?.graphId).toBe('integration-graph');
      expect(graph.root?.name).toBe('Integration Test Graph');
      expect(graph.author).toBe('Test Author');
      
      // To create a more complex graph, build it from core's JSON
      const rootNode = {
        nodeid: 'root-node',
        name: 'Root',
        alias: 'root',
        datatype: 'semantic',
        istopnode: true,
        description: 'Root node',
        exportable: true,
        fieldname: 'Root',
        graph_id: 'complex-graph',
        hascustomalias: false,
        is_collector: false,
        isrequired: false,
        issearchable: true,
        nodegroup_id: 'ng-root',
        sortorder: 0,
        config: {},
        ontologyclass: null,
        parentproperty: null,
        sourcebranchpublication_id: null
      };

      const complexGraph = Graph.create({
        author: 'Test Author',
        cards: null,
        cards_x_nodes_x_widgets: null,
        color: null,
        config: {},
        deploymentdate: null,
        deploymentfile: null,
        description: { en: 'Complex graph' },
        edges: [],
        functions_x_graphs: null,
        graphid: 'complex-graph',
        iconclass: '',
        is_editable: null,
        isresource: false,
        jsonldcontext: null,
        name: { en: 'Complex Graph' },
        nodegroups: [],
        nodes: [rootNode],
        ontology_id: null,
        publication: null,
        relatable_resource_model_ids: [],
        resource_2_resource_constraints: null,
        root: rootNode,
        slug: null,
        subtitle: { en: '' },
        template_id: '',
        version: ''
      } as any);

      expect(complexGraph.nodes).toHaveLength(1);
      expect(complexGraph.root?.nodeId).toBe('root-node');
    });

    it('should create tile with complex structure', () => {
      const tileData = {
        'name-node': [new StaticValue({ id: 'val-1', value: 'Test Resource' })],
        'description-node': [new StaticValue({ id: 'val-2', value: 'A test resource' })],
        'date-node': [new StaticValue({ id: 'val-3', value: '2023-12-25' })]
      };

      const tile = Tile.create({
        tileid: 'complex-tile',
        nodegroup_id: 'main-nodegroup',
        resourceinstance_id: 'resource-123',
        data: tileData,
        parenttile_id: null,
        provisionaledits: null,
        sortorder: null
      } as any);

      expect(tile).toBeDefined();
      expect(tile.tileId).toBe('complex-tile');
      expect(tile.nodegroupId).toBe('main-nodegroup');
      expect(tile.resourceInstanceId).toBe('resource-123');
    });
  });

  describe('Nodegroup fields', () => {
    it('should create a nodegroup with basic properties', () => {
      const nodegroup = Nodegroup.create({
        nodegroupid: 'ng-123',
        cardinality: 'n',
        legacygroupid: null,
        parentnodegroup_id: null
      });

      expect(nodegroup.nodegroupId).toBe('ng-123');
      expect(nodegroup.cardinality).toBe('n');
      expect(nodegroup.legacyGroupId).toBe(null);
      expect(nodegroup.parentNodegroupId).toBe(null);
    });

    it('should create a nodegroup with single cardinality', () => {
      const nodegroup = Nodegroup.create({
        nodegroupid: 'ng-single',
        cardinality: '1',
        legacygroupid: null,
        parentnodegroup_id: null
      });

      expect(nodegroup.cardinality).toBe('1');
    });

    it('should create a nodegroup with parent reference', () => {
      

      const nodegroup = Nodegroup.create({
        nodegroupid: 'ng-child',
        cardinality: 'n',
        legacygroupid: null,
        parentnodegroup_id: 'ng-parent'
      });

      expect(nodegroup.parentNodegroupId).toBe('ng-parent');
    });

    it('should copy a nodegroup', () => {
      

      const original = Nodegroup.create({
        nodegroupid: 'ng-copy-test',
        cardinality: 'n',
        legacygroupid: null,
        parentnodegroup_id: 'parent-ng'
      });

      const copy = original.copy?.();

      expect(copy).toBeDefined();
      expect(copy?.nodegroupId).toBe('ng-copy-test');
      expect(copy?.cardinality).toBe('n');
      expect(copy?.parentNodegroupId).toBe('parent-ng');
      expect(copy).not.toBe(original);
    });
  });

  describe('Constraint', () => {
    it('should create a constraint with basic properties', () => {
      

      const constraint = Constraint.create({
        card_id: 'card-123',
        constraintid: 'constraint-456',
        nodes: ['node-1', 'node-2', 'node-3'],
        uniquetoallinstances: true
      });

      expect(constraint.cardId).toBe('card-123');
      expect(constraint.constraintId).toBe('constraint-456');
      expect(constraint.nodes).toEqual(['node-1', 'node-2', 'node-3']);
      expect(constraint.uniqueToAllInstances).toBe(true);
    });

    it('should create a constraint with empty nodes array', () => {
      

      const constraint = Constraint.create({
        card_id: 'card-empty',
        constraintid: 'constraint-empty',
        nodes: [],
        uniquetoallinstances: false
      });

      expect(constraint.nodes).toEqual([]);
      expect(constraint.uniqueToAllInstances).toBe(false);
    });

    it('should create a constraint not unique to all instances', () => {
      

      const constraint = Constraint.create({
        card_id: 'card-789',
        constraintid: 'constraint-789',
        nodes: ['node-a'],
        uniquetoallinstances: false
      });

      expect(constraint.uniqueToAllInstances).toBe(false);
    });
  });

  describe('Card', () => {
    it('should create a card with all properties', () => {
      

      const card = Card.create({
        active: true,
        cardid: 'card-123',
        component_id: 'component-456',
        config: { option1: true, option2: 'value' },
        constraints: [],
        cssclass: 'custom-card-class',
        description: { en: 'Test card description' },
        graph_id: 'graph-789',
        helpenabled: true,
        helptext: { en: 'Help text' },
        helptitle: { en: 'Help title' },
        instructions: { en: 'Instructions' },
        is_editable: true,
        name: { en: 'Test Card' },
        nodegroup_id: 'ng-123',
        sortorder: 1,
        visible: true
      });

      expect(card.active).toBe(true);
      expect(card.cardId).toBe('card-123');
      expect(card.componentId).toBe('component-456');
      expect(card.config).toEqual({ option1: true, option2: 'value' });
      expect(card.constraints).toEqual([]);
      expect(card.cssClass).toBe('custom-card-class');
      expect(card.description?.toString()).toBe('Test card description');
      expect(card.graphId).toBe('graph-789');
      expect(card.helpEnabled).toBe(true);
      expect(card.helpText.toString()).toBe('Help text');
      expect(card.helpTitle.toString()).toBe('Help title');
      expect(card.instructions.toString()).toBe('Instructions');
      expect(card.isEditable).toBe(true);
      expect(card.name.toString()).toBe('Test Card');
      expect(card.nodegroupId).toBe('ng-123');
      expect(card.sortOrder).toBe(1);
      expect(card.visible).toBe(true);
    });

    it('should create a card with constraints', () => {
      

      const constraint = Constraint.create({
        card_id: 'card-with-constraints',
        constraintid: 'constraint-1',
        nodes: ['node-1', 'node-2'],
        uniquetoallinstances: true
      });

      const card = Card.create({
        active: true,
        cardid: 'card-with-constraints',
        component_id: 'comp-1',
        constraints: [constraint.toJSON()],
        cssclass: null,
        description: null,
        graph_id: 'graph-1',
        helpenabled: false,
        helptext: { en: '' },
        helptitle: { en: '' },
        instructions: { en: '' },
        is_editable: true,
        name: { en: 'Card with constraints' },
        nodegroup_id: 'ng-1',
        sortorder: 0,
        visible: true
      });

      expect(card.constraints).toHaveLength(1);
      expect(card.constraints[0].constraintId).toBe('constraint-1');
      expect(card.constraints[0].nodes).toEqual(['node-1', 'node-2']);
    });

    it('should create an inactive card', () => {
      

      const card = Card.create({
        active: false,
        cardid: 'inactive-card',
        component_id: 'comp-inactive',
        constraints: [],
        cssclass: null,
        description: null,
        graph_id: 'graph-1',
        helpenabled: false,
        helptext: { en: '' },
        helptitle: { en: '' },
        instructions: { en: '' },
        is_editable: false,
        name: { en: 'Inactive Card' },
        nodegroup_id: 'ng-1',
        sortorder: 99,
        visible: false
      });

      expect(card.active).toBe(false);
      expect(card.isEditable).toBe(false);
      expect(card.visible).toBe(false);
    });
  });

  describe('CardsXNodesXWidgets', () => {
    it('should create a card-node-widget relationship', () => {
      

      const cnw = CardsXNodesXWidgets.create({
        card_id: 'card-123',
        config: { widget_option: 'value' },
        id: 'cnw-456',
        label: { en: 'Widget Label' },
        node_id: 'node-789',
        sortorder: 1,
        visible: true,
        widget_id: 'widget-abc'
      });

      expect(cnw.cardId).toBe('card-123');
      expect(cnw.config).toEqual({ widget_option: 'value' });
      expect(cnw.id).toBe('cnw-456');
      expect(cnw.label.toString()).toBe('Widget Label');
      expect(cnw.nodeId).toBe('node-789');
      expect(cnw.sortOrder).toBe(1);
      expect(cnw.visible).toBe(true);
      expect(cnw.widgetId).toBe('widget-abc');
    });

    it('should create a hidden widget', () => {
      

      const cnw = CardsXNodesXWidgets.create({
        card_id: 'card-1',
        config: {},
        id: 'cnw-hidden',
        label: { en: 'Hidden Widget' },
        node_id: 'node-1',
        sortorder: 0,
        visible: false,
        widget_id: 'widget-hidden'
      });

      expect(cnw.visible).toBe(false);
    });

    it('should create a widget with empty config', () => {
      

      const cnw = CardsXNodesXWidgets.create({
        card_id: 'card-minimal',
        config: {},
        id: 'cnw-minimal',
        label: { en: 'Minimal' },
        node_id: 'node-minimal',
        sortorder: 0,
        visible: true,
        widget_id: 'widget-minimal'
      });

      expect(cnw.config).toEqual({});
    });

    it('should handle multilingual labels', () => {
      

      const cnw = CardsXNodesXWidgets.create({
        card_id: 'card-multi',
        config: {},
        id: 'cnw-multi',
        label: { en: 'English Label', fr: 'Étiquette française', es: 'Etiqueta española' },
        node_id: 'node-multi',
        sortorder: 0,
        visible: true,
        widget_id: 'widget-multi'
      });

      expect(cnw.label.get('en')).toBe('English Label');
      expect(cnw.label.get('fr')).toBe('Étiquette française');
      expect(cnw.label.get('es')).toBe('Etiqueta española');
    });
  });

  describe('FunctionsXGraphs', () => {
    it('should create a function-graph relationship with descriptor config', () => {
      

      const fxg = FunctionsXGraphs.create({
        config: {
          descriptor_types: [
            {
              nodegroup_id: 'ng-1',
              string_template: 'Template {{value}}'
            },
            {
              nodegroup_id: 'ng-2',
              string_template: 'Another {{field}}'
            }
          ]
        },
        function_id: 'func-123',
        graph_id: 'graph-456',
        id: 'fxg-789'
      });

      expect(fxg.functionId).toBe('func-123');
      expect(fxg.graphId).toBe('graph-456');
      expect(fxg.id).toBe('fxg-789');
      expect((fxg.config as any).descriptor_types).toHaveLength(2);
      expect((fxg.config as any).descriptor_types[0].nodegroup_id).toBe('ng-1');
      expect((fxg.config as any).descriptor_types[0].string_template).toBe('Template {{value}}');
      expect((fxg.config as any).descriptor_types[1].nodegroup_id).toBe('ng-2');
      expect((fxg.config as any).descriptor_types[1].string_template).toBe('Another {{field}}');
    });

    it('should create a function with empty descriptor types', () => {
      

      const fxg = FunctionsXGraphs.create({
        config: {
          descriptor_types: []
        },
        function_id: 'func-empty',
        graph_id: 'graph-empty',
        id: 'fxg-empty'
      });

      expect((fxg.config as any).descriptor_types).toEqual([]);
    });

    it('should copy a function-graph relationship', () => {
      

      const original = FunctionsXGraphs.create({
        config: {
          descriptor_types: [
            {
              nodegroup_id: 'ng-copy',
              string_template: 'Copy test {{x}}'
            }
          ]
        },
        function_id: 'func-copy',
        graph_id: 'graph-copy',
        id: 'fxg-copy'
      });

      const copy = original.copy();

      expect(copy).toBeDefined();
      expect(copy.functionId).toBe('func-copy');
      expect(copy.graphId).toBe('graph-copy');
      expect(copy.id).toBe('fxg-copy');
      expect((copy.config as any).descriptor_types).toHaveLength(1);
      expect(copy).not.toBe(original);
    });

    it('should handle complex descriptor templates', () => {
      

      const fxg = FunctionsXGraphs.create({
        config: {
          descriptor_types: [
            {
              nodegroup_id: 'ng-complex',
              string_template: '<span class="{{class}}">{{name}}: {{value}}</span>'
            }
          ]
        },
        function_id: 'func-complex',
        graph_id: 'graph-complex',
        id: 'fxg-complex'
      });

      expect((fxg.config as any).descriptor_types[0].string_template).toContain('{{class}}');
      expect((fxg.config as any).descriptor_types[0].string_template).toContain('{{name}}');
      expect((fxg.config as any).descriptor_types[0].string_template).toContain('{{value}}');
    });
  });

  describe('Publication', () => {
    it('should create a publication with all fields', () => {
      

      const pub = Publication.create({
        graph_id: 'graph-123',
        notes: 'Publication notes here',
        publicationid: 'pub-456',
        published_time: '2024-01-15T10:30:00Z'
      });

      expect(pub.graphId).toBe('graph-123');
      expect(pub.notes).toBe('Publication notes here');
      expect(pub.publicationId).toBe('pub-456');
      expect(pub.publishedTime).toBe('2024-01-15T10:30:00Z');
    });

    it('should create a publication with null notes', () => {
      

      const pub = Publication.create({
        graph_id: 'graph-no-notes',
        notes: null,
        publicationid: 'pub-no-notes',
        published_time: '2024-02-01T14:00:00Z'
      });

      expect(pub.notes).toBe(null);
    });

    it('should copy a publication', () => {
      

      const original = Publication.create({
        graph_id: 'graph-copy',
        notes: 'Copy test',
        publicationid: 'pub-copy',
        published_time: '2024-03-01T09:00:00Z'
      });

      const copy = original.copy?.();

      expect(copy).toBeDefined();
      expect(copy?.graphId).toBe('graph-copy');
      expect(copy?.notes).toBe('Copy test');
      expect(copy?.publicationId).toBe('pub-copy');
      expect(copy?.publishedTime).toBe('2024-03-01T09:00:00Z');
      expect(copy).not.toBe(original);
    });

    it('should handle ISO timestamp formats', () => {
      

      const timestamps = [
        '2024-01-01T00:00:00Z',
        '2024-12-31T23:59:59.999Z',
        '2024-06-15T12:30:45.123456Z'
      ];

      timestamps.forEach((timestamp, index) => {
        const pub = Publication.create({
          graph_id: `graph-${index}`,
          notes: null,
          publicationid: `pub-${index}`,
          published_time: timestamp
        });

        expect(pub.publishedTime).toBe(timestamp);
      });
    });
  });

});
