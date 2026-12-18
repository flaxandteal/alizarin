import { test, beforeAll, expect } from "vitest";
import { assert } from 'chai';
import { StaticCollection, StaticConcept, StaticNode, StaticNodegroup, Graph, GraphMeta } from '../js/static-types';
import { ResourceModelWrapper, GraphMutator, createWKRM, GraphManager, StaticStore } from '../js/graphManager';
import { IWKRM } from '../js/interfaces';
import { initWasmForTests } from './wasm-init';
import * as GroupJSON from "./data/models/Group.json";

beforeAll(async () => {
  await initWasmForTests();
});

// Helper function to create a WKRM instance for testing
function createTestWKRM(graph: Graph): IWKRM {
  const meta = GraphMeta.create({
    graphid: graph.graphId,
    name: graph.name.toJSON(),
    slug: "test_graph",
    relatable_resource_model_ids: [],
    resource_2_resource_constraints: [],
  });
  return createWKRM(meta);
}

test("ResourceModelWrapper > buildNodes > should cache nodes, edges, and nodegroups", () => {
  const graph = Graph.new({
    name: "Test Graph",
    rootAlias: "test_graph",
    isResource: true,
    author: "Test Author",
  });

  // Add a node to the graph
  const mutator = new GraphMutator(graph);
  mutator.addStringNode(
    null,
    "test_field",
    "Test Field",
    "n",
    "http://www.w3.org/2000/01/rdf-schema#Literal",
    "http://www.cidoc-crm.org/cidoc-crm/P3_has_note",
    "A test field"
  );
  const mutatedGraph = mutator.apply();

  const wrapper = new ResourceModelWrapper(
    createTestWKRM(graph),
    mutatedGraph,
    undefined,
    true
  );

  // Initially caches should be empty
  // except that Rust builds them on access

  // Build nodes
  wrapper.buildNodes();

  // Caches should be populated
  assert.isDefined(wrapper.nodes);
  assert.isDefined(wrapper.edges);
  assert.isDefined(wrapper.nodegroups);
  assert.isTrue(wrapper.nodes!.size > 0);
  assert.isTrue(wrapper.edges!.size > 0);
  assert.isTrue(wrapper.nodegroups!.size > 0);
});

test("ResourceModelWrapper > getNodeObjects > should build nodes if not cached", () => {
  const graph = Graph.new({
    name: "Test Graph",
    rootAlias: "test_graph",
    isResource: true,
    author: "Test Author",
  });

  const wrapper = new ResourceModelWrapper(
    createTestWKRM(graph),
    graph,
    undefined,
    true
  );

  const nodes = wrapper.getNodeObjects();

  assert.isDefined(wrapper.nodes);
  assert.isTrue(nodes.size > 0);
  assert.isTrue(nodes.has(graph.root.nodeId));
});

test("ResourceModelWrapper > getEdges > should return edge map", () => {
  const graph = Graph.new({
    name: "Test Graph",
    rootAlias: "test_graph",
    isResource: true,
    author: "Test Author",
  });

  const mutator = new GraphMutator(graph);
  mutator.addStringNode(
    null,
    "child",
    "Child Node",
    "n",
    "http://www.w3.org/2000/01/rdf-schema#Literal",
    "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
  );
  const mutatedGraph = mutator.apply();

  const wrapper = new ResourceModelWrapper(
    createTestWKRM(graph),
    mutatedGraph,
    undefined,
    true
  );

  const edges = wrapper.getEdges();

  // Should have edge from root to child
  assert.isTrue(edges.has(mutatedGraph.root.nodeId));
  const childEdges = edges.get(mutatedGraph.root.nodeId);
  assert.isDefined(childEdges);
  assert.equal(childEdges!.length, 1);
});

test("ResourceModelWrapper > getChildNodes > should return child nodes", () => {
  const graph = Graph.new({
    name: "Test Graph",
    rootAlias: "test_graph",
    isResource: true,
    author: "Test Author",
  });

  const mutator = new GraphMutator(graph);
  mutator.addStringNode(
    null,
    "child",
    "Child Node",
    "n",
    "http://www.w3.org/2000/01/rdf-schema#Literal",
    "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
  );
  const mutatedGraph = mutator.apply();

  const wrapper = new ResourceModelWrapper(
    createTestWKRM(graph),
    mutatedGraph,
    undefined,
    true
  );

  const childNodes = wrapper.getChildNodes(mutatedGraph.root.nodeId);

  assert.equal(childNodes.size, 1);
  assert.isTrue(childNodes.has("child"));
});

test("ResourceModelWrapper > getRootNode > should return root node", () => {
  const graph = Graph.new({
    name: "Test Graph",
    rootAlias: "test_graph",
    isResource: true,
    author: "Test Author",
  });

  const wrapper = new ResourceModelWrapper(
    createTestWKRM(graph),
    graph,
    undefined,
    true
  );

  const rootNode = wrapper.getRootNode();

  assert.equal(rootNode.nodeId, graph.root.nodeId);
  assert.isFalse(!!rootNode.nodegroupId);
});

test("ResourceModelWrapper > getCollections > should return unique collection IDs", () => {
  const graph = Graph.new({
    name: "Test Graph",
    rootAlias: "test_graph",
    isResource: true,
    author: "Test Author",
  });

  const collection = StaticCollection.fromConceptScheme({
    conceptScheme: StaticConcept.fromValue(
      null,
      "Test Concept",
      ["Option A", "Option B"]
    )
  });

  const mutator = new GraphMutator(graph);
  mutator.addConceptNode(
    null,
    "concept1",
    "Concept Field 1",
    collection,
    "n",
    "http://www.w3.org/2000/01/rdf-schema#Literal",
    "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
  );
  mutator.addConceptNode(
    null,
    "concept2",
    "Concept Field 2",
    collection,
    "n",
    "http://www.w3.org/2000/01/rdf-schema#Literal",
    "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
  );
  const mutatedGraph = mutator.apply();

  const wrapper = new ResourceModelWrapper(
    createTestWKRM(graph),
    mutatedGraph,
    undefined,
    true
  );

  const collections = wrapper.getCollections();

  assert.equal(collections.length, 1);
  assert.equal(collections[0], collection.id);
});

test("ResourceModelWrapper > getCollections > should filter by accessible when specified", () => {
  const graph = Graph.new({
    name: "Test Graph",
    rootAlias: "test_graph",
    isResource: true,
    author: "Test Author",
  });

  const collection = StaticCollection.fromConceptScheme({
    conceptScheme: StaticConcept.fromValue(
      null,
      "Test Concept",
      ["Option A", "Option B"]
    )
  });

  const mutator = new GraphMutator(graph);
  mutator.addConceptNode(
    null,
    "accessible",
    "Accessible Concept",
    collection,
    "n",
    "http://www.w3.org/2000/01/rdf-schema#Literal",
    "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
  );
  mutator.addConceptNode(
    null,
    "restricted",
    "Restricted Concept",
    collection,
    "n",
    "http://www.w3.org/2000/01/rdf-schema#Literal",
    "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
  );
  const mutatedGraph = mutator.apply();

  const wrapper = new ResourceModelWrapper(
    createTestWKRM(graph),
    mutatedGraph,
    undefined,
    true
  );

  // Get nodegroup IDs
  const nodes = wrapper.getNodeObjects();
  const accessibleNode = [...nodes.values()].find(n => n.alias === "accessible");
  const restrictedNode = [...nodes.values()].find(n => n.alias === "restricted");

  // Set permissions - only allow accessible node
  const permissions = new Map<string | null, boolean>();
  permissions.set("", true); // root
  permissions.set(accessibleNode!.nodegroupId || "", true);
  permissions.set(restrictedNode!.nodegroupId || "", false);
  wrapper.setPermittedNodegroups(permissions);

  const collectionsAll = wrapper.getCollections(false);
  const collectionsAccessible = wrapper.getCollections(true);

  assert.equal(collectionsAll.length, 1);
  assert.equal(collectionsAccessible.length, 1); // Still 1 because same collection
});

test("ResourceModelWrapper > getBranchPublicationIds > should return unique branch publication IDs", () => {
  const graph = Graph.new({
    name: "Test Graph",
    rootAlias: "test_graph",
    isResource: true,
    author: "Test Author",
  });

  const mutator = new GraphMutator(graph);
  mutator.addStringNode(
    null,
    "field1",
    "Field 1",
    "n",
    "http://www.w3.org/2000/01/rdf-schema#Literal",
    "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
  );
  let mutatedGraph = mutator.apply();

  // Set sourcebranchpublication_id on field1 in the graph's data and rebuild
  // the graph from it (the same on either backend)
  const data = JSON.parse(JSON.stringify(mutatedGraph));
  data.nodes = data.nodes.map((n: any) =>
    n.alias === "field1" ? { ...n, sourcebranchpublication_id: "branch-pub-123" } : n
  );
  mutatedGraph = Graph.fromJson(JSON.stringify(data));

  const wrapper = new ResourceModelWrapper(
    createTestWKRM(graph),
    mutatedGraph,
    undefined,
    true
  );

  const branchPubIds = wrapper.getBranchPublicationIds();

  assert.equal(branchPubIds.length, 1);
  assert.equal(branchPubIds[0], "branch-pub-123");
});

test("ResourceModelWrapper > getPermittedNodegroups > should default to all permitted", () => {
  const graph = Graph.new({
    name: "Test Graph",
    rootAlias: "test_graph",
    isResource: true,
    author: "Test Author",
  });

  const mutator = new GraphMutator(graph);
  mutator.addStringNode(
    null,
    "field",
    "Field",
    "n",
    "http://www.w3.org/2000/01/rdf-schema#Literal",
    "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
  );
  const mutatedGraph = mutator.apply();

  const wrapper = new ResourceModelWrapper(
    createTestWKRM(graph),
    mutatedGraph,
    undefined,
    true
  );

  const permissions = wrapper.getPermittedNodegroups();

  // Should have permissions for root and the field's nodegroup
  assert.isTrue(permissions.size >= 2);
  assert.isTrue(permissions.get("") === true); // root
});

test("ResourceModelWrapper > setPermittedNodegroups > should set permissions by nodegroup ID", () => {
  const graph = Graph.new({
    name: "Test Graph",
    rootAlias: "test_graph",
    isResource: true,
    author: "Test Author",
  });

  const mutator = new GraphMutator(graph);
  mutator.addStringNode(
    null,
    "field",
    "Field",
    "n",
    "http://www.w3.org/2000/01/rdf-schema#Literal",
    "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
  );
  const mutatedGraph = mutator.apply();

  const wrapper = new ResourceModelWrapper(
    createTestWKRM(graph),
    mutatedGraph,
    undefined,
    true
  );

  const nodes = wrapper.getNodeObjects();
  const fieldNode = [...nodes.values()].find(n => n.alias === "field");

  const permissions = new Map<string | null, boolean>();
  permissions.set("", true);
  permissions.set(fieldNode!.nodegroupId || "", false);

  wrapper.setPermittedNodegroups(permissions);

  assert.isFalse(wrapper.isNodegroupPermitted(fieldNode!.nodegroupId || "", null));
});

test("ResourceModelWrapper > setPermittedNodegroups > should accept node alias for semantic nodes", () => {
  const graph = Graph.new({
    name: "Test Graph",
    rootAlias: "test_graph",
    isResource: true,
    author: "Test Author",
  });

  const mutator = new GraphMutator(graph);
  mutator.addSemanticNode(
    null,
    "semantic",
    "Semantic Node",
    "n",
    "http://www.cidoc-crm.org/cidoc-crm/E1_CRM_Entity",
    "http://www.cidoc-crm.org/cidoc-crm/P2_has_type"
  );
  mutator.addStringNode(
    "semantic",
    "child",
    "Child Field",
    "1",
    "http://www.w3.org/2000/01/rdf-schema#Literal",
    "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
  );
  const mutatedGraph = mutator.apply();

  const wrapper = new ResourceModelWrapper(
    createTestWKRM(graph),
    mutatedGraph,
    undefined,
    true
  );

  // Set permission using node alias instead of nodegroup ID
  const permissions = new Map<string | null, boolean>();
  permissions.set("", true);
  permissions.set("semantic", false); // Use alias

  wrapper.setPermittedNodegroups(permissions);

  const nodes = wrapper.getNodeObjects();
  const semanticNode = [...nodes.values()].find(n => n.alias === "semantic");

  // The child's nodegroup_id is the semantic node's nodeid
  assert.isFalse(wrapper.isNodegroupPermitted(semanticNode!.nodeId, null));
});

// Phase 4h: Removed function-based permission test - now boolean-only

test("ResourceModelWrapper > pruneGraph > should remove unpermitted nodes", () => {
  const graph = Graph.new({
    name: "Test Graph",
    rootAlias: "test_graph",
    isResource: true,
    author: "Test Author",
  });

  const mutator = new GraphMutator(graph);
  mutator.addStringNode(
    null,
    "keep",
    "Keep Field",
    "n",
    "http://www.w3.org/2000/01/rdf-schema#Literal",
    "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
  );
  mutator.addStringNode(
    null,
    "remove",
    "Remove Field",
    "n",
    "http://www.w3.org/2000/01/rdf-schema#Literal",
    "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
  );
  const mutatedGraph = mutator.apply();

  const wrapper = new ResourceModelWrapper(
    createTestWKRM(graph),
    mutatedGraph,
    undefined,
    true
  );

  const nodes = wrapper.getNodeObjects();
  const keepNode = [...nodes.values()].find(n => n.alias === "keep");
  const removeNode = [...nodes.values()].find(n => n.alias === "remove");

  const permissions = new Map<string | null, boolean>();
  permissions.set("", true);
  permissions.set(keepNode!.nodegroupId || "", true);
  permissions.set(removeNode!.nodegroupId || "", false);

  wrapper.setPermittedNodegroups(permissions);

  const nodeCountBefore = wrapper.graph.nodes.length;
  wrapper.pruneGraph();
  const nodeCountAfter = wrapper.graph.nodes.length;

  // Should have removed the "remove" node
  assert.isTrue(nodeCountAfter < nodeCountBefore);
  assert.isTrue(wrapper.graph.nodes.some(n => n.alias === "keep"));
  assert.isFalse(wrapper.graph.nodes.some(n => n.alias === "remove"));
});

test("ResourceModelWrapper > pruneGraph > should preserve parent nodes of permitted children", () => {
  const graph = Graph.new({
    name: "Test Graph",
    rootAlias: "test_graph",
    isResource: true,
    author: "Test Author",
  });

  const mutator = new GraphMutator(graph);
  mutator.addSemanticNode(
    null,
    "parent",
    "Parent Node",
    "n",
    "http://www.cidoc-crm.org/cidoc-crm/E1_CRM_Entity",
    "http://www.cidoc-crm.org/cidoc-crm/P2_has_type"
  );
  mutator.addStringNode(
    "parent",
    "child",
    "Child Field",
    "1",
    "http://www.w3.org/2000/01/rdf-schema#Literal",
    "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
  );
  const mutatedGraph = mutator.apply();

  const wrapper = new ResourceModelWrapper(
    createTestWKRM(graph),
    mutatedGraph,
    undefined,
    true
  );

  const nodes = wrapper.getNodeObjects();
  const parentNode = [...nodes.values()].find(n => n.alias === "parent");
  const childNode = [...nodes.values()].find(n => n.alias === "child");

  // Only permit the child, not the parent nodegroup
  const permissions = new Map<string | null, boolean>();
  permissions.set("", true);
  permissions.set(childNode!.nodegroupId || "", true);

  wrapper.setPermittedNodegroups(permissions);

  wrapper.pruneGraph();

  // Parent should still exist because child is permitted
  assert.isTrue(wrapper.graph.nodes.some(n => n.alias === "parent"));
  assert.isTrue(wrapper.graph.nodes.some(n => n.alias === "child"));
});

// TODO: exportGraph has a bug - it tries to pass WASM array instances directly to StaticGraph constructor
// which causes "Reflect.get called on non-object" error. This needs to be fixed by serializing
// the arrays to plain JS objects first, or by using a different approach.
// test("ResourceModelWrapper > exportGraph > should create new StaticGraph with same properties", () => {
//   const graph = Graph.new({
//     name: "Test Graph",
//     rootAlias: "test_graph",
//     isResource: true,
//     author: "Test Author",
//   });
//
//   const wrapper = new ResourceModelWrapper(
//     createTestWKRM(graph),
//     graph
//   );
//
//   const exported = wrapper.exportGraph();
//
//   // Should have same core properties
//   assert.equal(exported.graphid, wrapper.graph.graphid);
//   assert.isDefined(exported.name);
//   assert.isDefined(exported.author);
// });

test("ResourceModelWrapper > getRoot > should allow navigation through NodeViewModel", async () => {
  // Load Group model from test data
  const groupModel = GroupJSON["graph"][0];
  const graph = Graph.create(groupModel);

  const wrapper = new ResourceModelWrapper(
    createTestWKRM(graph),
    graph,
    undefined,
    true
  );

  // Get root NodeViewModel
  const root = wrapper.getRoot();
  assert.isDefined(root);
  assert.isDefined(root.__parentPseudo);
  assert.isDefined(root.__parentWkrm);

  // Test navigation doesn't throw
  // Note: The navigation returns AttrPromises that resolve to pseudo nodes
  assert.isDefined(root.basic_info);

  // Verify the proxy returns AttrPromise for non-existent properties
  const basicInfo = root.basic_info;
  assert.isDefined(basicInfo);

  // Verify toString works
  const rootStr = await root.toString();
  assert.equal(rootStr, "group");

  // A child records its parent, so its placeholder is the path to it
  assert.equal(root.__parentPseudo.getNodePlaceholder(), ".group");
  const basicInfoPseudo = wrapper.createPseudoNodeChild("basic_info", root.__parentPseudo);
  assert.equal(basicInfoPseudo.getNodePlaceholder(), ".group.basic_info");
});

test("ResourceModelWrapper > NodeViewModel > should allow access to node properties via ._", async () => {
  // Load Group model from test data
  const groupModel = GroupJSON["graph"][0];
  const graph = Graph.create(groupModel);

  const wrapper = new ResourceModelWrapper(
    createTestWKRM(graph),
    graph,
    undefined,
    true
  );

  // Get root NodeViewModel
  const root = wrapper.getRoot();

  // Test accessing the source node's config via ._.config
  const sourceNode = await root.basic_info.source._;
  assert.isDefined(sourceNode);
  assert.equal(sourceNode.alias, "source");
  assert.isDefined(sourceNode.config);
  assert.isDefined(sourceNode.config.graphs);
  assert.isArray(sourceNode.config.graphs);
  assert.equal(sourceNode.config.graphs.length, 3);

  // Test accessing the formation_time node's ontologyclass via ._.ontologyclass
  const formationTimeNode = await root.formation.formation_time._;
  assert.isDefined(formationTimeNode);
  assert.equal(formationTimeNode.alias, "formation_time");
  assert.equal(formationTimeNode.ontologyclass, "http://www.cidoc-crm.org/cidoc-crm/E52_Time-Span");

  const formationEdge = await root.formation$edge;
  assert.isDefined(formationEdge);
  assert.equal(formationEdge.ontologyProperty, "http://www.cidoc-crm.org/cidoc-crm/P95i_was_formed_by");
});

// --- L6 / C8 regression: instantiable managers + awaited initialize ---------

function mockLayerClient(graph: any, meta: GraphMeta): any {
  return {
    getGraphs: async () => ({ models: { [graph.graphid]: meta } }),
    // A client returns graphs parsed, as every ArchesClient does.
    getGraph: async () => Graph.fromJson(JSON.stringify({ graph: [graph] })),
  };
}

test("GraphManager accepts an injected store so two managers stay independent (L6)", () => {
  const s1 = new StaticStore();
  const s2 = new StaticStore();
  const gm1 = new GraphManager({} as any, s1);
  const gm2 = new GraphManager({} as any, s2);
  assert.strictEqual(gm1.staticStore, s1);
  assert.strictEqual(gm2.staticStore, s2);
  assert.notStrictEqual(gm1.staticStore, gm2.staticStore, "two managers must not share a store");
});

test("get() waits for an initialize() in flight, so it does not race the registry (C8)", async () => {
  const graph: any = (GroupJSON as any).graph[0];
  const meta = GraphMeta.create({
    graphid: graph.graphid,
    name: graph.name || "Group",
    slug: "group",
    relatable_resource_model_ids: [],
    resource_2_resource_constraints: [],
  });
  const gm = new GraphManager(mockLayerClient(graph, meta));
  // initialize() started but not awaited: get() must wait for it. Before the
  // C8 fix, get() raced the (empty) registry and threw "Cannot find model requested".
  const initializing = gm.initialize({ defaultAllowAllNodegroups: true });
  let err: unknown;
  try {
    const wrapper = await gm.get("Group");
    assert.isDefined(wrapper, "get() should resolve the model after awaiting initialize()");
  } catch (e) {
    err = e;
  }
  const msg = err instanceof Error ? err.message : String(err ?? "");
  // get() must await initialize() before the registry lookup (C8).
  assert.isUndefined(err, msg);
  await initializing;
});

test("initialize() requires defaultAllowAllNodegroups, and get() requires initialize()", async () => {
  const graph: any = (GroupJSON as any).graph[0];
  const meta = GraphMeta.create({ graphid: graph.graphid, name: graph.name || "Group", slug: "group" });
  const gm = new GraphManager(mockLayerClient(graph, meta));
  await expect(gm.get("Group")).rejects.toThrow(/before initialize\(\{ defaultAllowAllNodegroups \}\)/);
  await expect(gm.initialize({} as any)).rejects.toThrow(/needs defaultAllowAllNodegroups/);
  await gm.initialize({ defaultAllowAllNodegroups: false });
  const Group = await gm.get("Group");
  // Not allow-all: a nodegroup without a rule is denied.
  const nodegroupId = [...Group.getNodegroupObjects().keys()].find((id) => id);
  assert.isFalse(Group.isNodegroupPermitted(nodegroupId!, null));
});

test("a model built directly requires defaultAllow too", () => {
  const graph = Graph.fromJson(JSON.stringify(GroupJSON));
  const wkrm = createWKRM(GraphMeta.create({ graphid: graph.graphId, name: "Group", slug: "group" }));
  // As Quartz's public reindex.ts wrote it, relying on a deny default.
  expect(() => new ResourceModelWrapper(wkrm, graph, null, undefined as any)).toThrow(/needs defaultAllow/);
  const denied = new ResourceModelWrapper(wkrm, graph, null, false);
  const nodegroupId = [...denied.getNodegroupObjects().keys()].find((id) => id);
  assert.isFalse(denied.isNodegroupPermitted(nodegroupId!, null));
});

test("get() loads a graph by a non-exact name on a cold cache (N1)", async () => {
  const graph: any = (GroupJSON as any).graph[0];
  const meta = GraphMeta.create({
    graphid: graph.graphid,
    name: graph.name || "Group",
    slug: "group",
    relatable_resource_model_ids: [],
    resource_2_resource_constraints: [],
  });
  const gm = new GraphManager(mockLayerClient(graph, meta));
  await gm.initialize({ defaultAllowAllNodegroups: true });
  // "group" (lowercase, non-exact) with the graph NOT yet cached. get() resolves
  // the name via normalizeModelName, then delegates to loadGraph() — which, before
  // N1, re-resolved only the EXACT class name and threw
  // "Only loading graphs for which metadata is present, not group".
  let err: unknown;
  try {
    const wrapper = await gm.get("group");
    assert.isDefined(wrapper, "get() should load the model by a normalised name on a cold cache");
  } catch (e) {
    err = e;
  }
  const msg = err instanceof Error ? err.message : String(err ?? "");
  // loadGraph() must resolve the same non-exact names get() does (N1).
  assert.isUndefined(err, msg);
});
