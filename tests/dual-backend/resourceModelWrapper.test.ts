/**
 * Dual-backend ResourceModelWrapper tests.
 *
 * These tests exercise the TS ResourceModelWrapper abstraction, which
 * delegates to either the WASM or NAPI backend depending on the active
 * setup file. They never import WASM- or NAPI-specific classes directly.
 *
 * Runs under both:
 *   npx vitest run --project wasm-dual
 *   npx vitest run --project napi
 */
import { test, describe, beforeAll } from "vitest";
import { assert } from 'chai';
import {
  Graph,
  GraphMeta,
} from '../../js/static-types';
import { ResourceModelWrapper, GraphMutator, createWKRM } from '../../js/graphManager';
import { IWKRM } from '../../js/interfaces';
import { getBackend } from '../../js/backend';
import * as fs from "fs";
import * as path from "path";
import * as GroupJSON from "../data/models/Group.json";

// Helper: create a WKRM for a graph (backend-agnostic)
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

// Helper: create a simple graph with one string child node
function createGraphWithChild(alias: string = "child", name: string = "Child Node") {
  const graph = Graph.new({
    name: "Test Graph",
    rootAlias: "test_graph",
    isResource: true,
    author: "Test Author",
  });
  const mutator = new GraphMutator(graph);
  mutator.addStringNode(
    null,
    alias,
    name,
    "n",
    "http://www.w3.org/2000/01/rdf-schema#Literal",
    "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
  );
  return { graph, mutatedGraph: mutator.apply() };
}

// Helper: wrap a graph in a ResourceModelWrapper
function wrapGraph(graph: Graph, defaultAllow: boolean = true): ResourceModelWrapper<any> {
  return new ResourceModelWrapper(createTestWKRM(graph), graph, undefined, defaultAllow);
}

describe(`ResourceModelWrapper [${getBackend()} backend]`, () => {

  // =========================================================================
  // buildNodes
  // =========================================================================

  test("buildNodes > should populate nodes, edges, and nodegroups caches", () => {
    const { graph, mutatedGraph } = createGraphWithChild("test_field", "Test Field");
    const wrapper = wrapGraph(mutatedGraph);

    wrapper.buildNodes();

    assert.isDefined(wrapper.nodes);
    assert.isDefined(wrapper.edges);
    assert.isDefined(wrapper.nodegroups);
    assert.isTrue(wrapper.nodes!.size > 0);
    assert.isTrue(wrapper.nodegroups!.size > 0);
  });

  // =========================================================================
  // getNodeObjects
  // =========================================================================

  test("getNodeObjects > should auto-build nodes if not cached", () => {
    const graph = Graph.new({ name: "Test Graph", rootAlias: "test_graph", isResource: true, author: "Test Author" });
    const wrapper = wrapGraph(graph);

    const nodes = wrapper.getNodeObjects();

    assert.isDefined(nodes);
    assert.isTrue(nodes.size > 0);
    assert.isTrue(nodes.has(graph.root.nodeId));
  });

  test("getNodeObjects > should contain all graph nodes", () => {
    const { mutatedGraph } = createGraphWithChild();
    const wrapper = wrapGraph(mutatedGraph);

    const nodes = wrapper.getNodeObjects();

    // Root + child = 2 nodes minimum
    assert.isTrue(nodes.size >= 2);
  });

  // =========================================================================
  // getEdges
  // =========================================================================

  test("getEdges > should return edge map with root->child edges", () => {
    const { mutatedGraph } = createGraphWithChild();
    const wrapper = wrapGraph(mutatedGraph);

    const edges = wrapper.getEdges();

    assert.isTrue(edges.has(mutatedGraph.root.nodeId));
    const childEdges = edges.get(mutatedGraph.root.nodeId);
    assert.isDefined(childEdges);
    assert.equal(childEdges!.length, 1);
  });

  test("getEdges > should handle graph with no child edges", () => {
    const graph = Graph.new({ name: "Test Graph", rootAlias: "test_graph", isResource: true, author: "Test Author" });
    const wrapper = wrapGraph(graph);

    const edges = wrapper.getEdges();

    // Root with no children should have empty edges or undefined entry
    assert.isDefined(edges);
  });

  // =========================================================================
  // getRootNode
  // =========================================================================

  test("getRootNode > should return root node with correct ID", () => {
    const graph = Graph.new({ name: "Test Graph", rootAlias: "test_graph", isResource: true, author: "Test Author" });
    const wrapper = wrapGraph(graph);

    const rootNode = wrapper.getRootNode();

    assert.equal(rootNode.nodeId, graph.root.nodeId);
  });

  test("getRootNode > should have istopnode true", () => {
    const graph = Graph.new({ name: "Test Graph", rootAlias: "test_graph", isResource: true, author: "Test Author" });
    const wrapper = wrapGraph(graph);

    const rootNode = wrapper.getRootNode();

    assert.isTrue(rootNode.isTopNode);
  });

  // =========================================================================
  // getChildNodes
  // =========================================================================

  test("getChildNodes > should return children keyed by alias", () => {
    const { mutatedGraph } = createGraphWithChild("my_child");
    const wrapper = wrapGraph(mutatedGraph);

    const childNodes = wrapper.getChildNodes(mutatedGraph.root.nodeId);

    assert.equal(childNodes.size, 1);
    assert.isTrue(childNodes.has("my_child"));
  });

  test("getChildNodes > should return empty map for leaf node", () => {
    const { mutatedGraph } = createGraphWithChild("leaf");
    const wrapper = wrapGraph(mutatedGraph);

    const leafNode = wrapper.getNodeObjectFromAlias("leaf");
    const children = wrapper.getChildNodes(leafNode.nodeId);

    assert.equal(children.size, 0);
  });

  // =========================================================================
  // getChildNodeAliases
  // =========================================================================

  test("getChildNodeAliases > should return alias strings, sorted", () => {
    const graph = Graph.new({ name: "Test Graph", rootAlias: "test_graph", isResource: true, author: "Test Author" });
    const mutator = new GraphMutator(graph);
    // Added out of order: the list is sorted, as on every binding.
    for (const alias of ["zeta", "alpha", "mu"]) {
      mutator.addStringNode(null, alias, alias, "n",
        "http://www.w3.org/2000/01/rdf-schema#Literal",
        "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
      );
    }
    const mutatedGraph = mutator.apply();
    const wrapper = wrapGraph(mutatedGraph);

    const aliases = wrapper.getChildNodeAliases(mutatedGraph.root.nodeId);

    assert.deepEqual(aliases, ["alpha", "mu", "zeta"]);
  });

  // =========================================================================
  // getNodeObjectFromAlias / getNodeObjectFromId / getNodeIdFromAlias
  // =========================================================================

  test("getNodeObjectFromAlias > should return correct node", () => {
    const { mutatedGraph } = createGraphWithChild("my_field", "My Field");
    const wrapper = wrapGraph(mutatedGraph);

    const node = wrapper.getNodeObjectFromAlias("my_field");

    assert.equal(node.alias, "my_field");
    assert.equal(node.name, "My Field");
  });

  test("getNodeObjectFromId > should return correct node", () => {
    const { mutatedGraph } = createGraphWithChild();
    const wrapper = wrapGraph(mutatedGraph);

    const rootNode = wrapper.getRootNode();
    const node = wrapper.getNodeObjectFromId(rootNode.nodeId);

    assert.equal(node.nodeId, rootNode.nodeId);
  });

  test("getNodeIdFromAlias > should return correct ID", () => {
    const { mutatedGraph } = createGraphWithChild("lookup_test");
    const wrapper = wrapGraph(mutatedGraph);

    const nodeId = wrapper.getNodeIdFromAlias("lookup_test");
    const node = wrapper.getNodeObjectFromId(nodeId);

    assert.equal(node.alias, "lookup_test");
  });

  // =========================================================================
  // Nodegroup accessors
  // =========================================================================

  test("getNodegroupObjects > should return nodegroups", () => {
    const { mutatedGraph } = createGraphWithChild();
    const wrapper = wrapGraph(mutatedGraph);

    const nodegroups = wrapper.getNodegroupObjects();

    assert.isDefined(nodegroups);
    assert.isTrue(nodegroups.size > 0);
  });

  test("getNodegroupIds > should return string array", () => {
    const { mutatedGraph } = createGraphWithChild();
    const wrapper = wrapGraph(mutatedGraph);

    const ids = wrapper.getNodegroupIds();

    assert.isArray(ids);
    assert.isTrue(ids.length > 0);
    ids.forEach(id => assert.isString(id));
  });

  test("getNodegroupName > should return name string", () => {
    const { mutatedGraph } = createGraphWithChild("named_ng", "Named Nodegroup");
    const wrapper = wrapGraph(mutatedGraph);

    const node = wrapper.getNodeObjectFromAlias("named_ng");
    const name = wrapper.getNodegroupName(node.nodegroupId!);

    assert.isString(name);
  });

  // =========================================================================
  // Permissions
  // =========================================================================

  test("getPermittedNodegroups > should default to all permitted with defaultAllow=true", () => {
    const { mutatedGraph } = createGraphWithChild();
    const wrapper = wrapGraph(mutatedGraph, true);

    const permissions = wrapper.getPermittedNodegroups();

    assert.isTrue(permissions.size >= 1);
    // All should be true with default allow
    for (const [, value] of permissions) {
      assert.isTrue(value === true);
    }
  });

  test("setPermittedNodegroups > should set and check permissions", () => {
    const { mutatedGraph } = createGraphWithChild("field");
    const wrapper = wrapGraph(mutatedGraph, true);

    const nodes = wrapper.getNodeObjects();
    const fieldNode = [...nodes.values()].find(n => n.alias === "field")!;

    const permissions = new Map<string | null, boolean>();
    permissions.set("", true);
    permissions.set(fieldNode.nodegroupId || "", false);

    wrapper.setPermittedNodegroups(permissions);

    assert.isFalse(wrapper.isNodegroupPermitted(fieldNode.nodegroupId || "", null));
  });

  test("isNodegroupPermitted > should deny after explicit setPermittedNodegroups with false", () => {
    const { mutatedGraph } = createGraphWithChild("denied_field");
    const wrapper = wrapGraph(mutatedGraph, false);

    const nodes = wrapper.getNodeObjects();
    const childNode = [...nodes.values()].find(n => n.alias === "denied_field")!;

    // Explicitly set the nodegroup as not permitted
    const permissions = new Map<string | null, boolean>();
    permissions.set("", true); // root
    permissions.set(childNode.nodegroupId!, false);
    wrapper.setPermittedNodegroups(permissions);

    assert.isFalse(wrapper.isNodegroupPermitted(childNode.nodegroupId!, null));
  });

  test("isNodegroupPermitted > a nodegroup without a rule takes the default, rules set or not", () => {
    const { mutatedGraph } = createGraphWithChild("field");
    const wrapper = wrapGraph(mutatedGraph, true);
    const field = wrapper.getNodeObjectFromAlias("field");

    wrapper.setPermittedNodegroups(new Map([[field.nodegroupId!, false]]));

    // The root has no rule here, so is permitted, as core says.
    assert.isTrue(wrapper.isNodegroupPermitted("", null));
    assert.isFalse(wrapper.isNodegroupPermitted(field.nodegroupId!, null));
    assert.deepEqual(wrapper.getPermittedNodegroups(), new Map([["", true], [field.nodegroupId!, false]]));
  });

  test("setPermittedNodegroups > rejects keys other than a nodegroup, the root and a grouping node's alias", () => {
    // part_label is in part's nodegroup without grouping it: a rule on it,
    // lifted to the nodegroup, would grant or deny part too.
    const graph = Graph.fromJson(fs.readFileSync(path.join(__dirname, "../data/output-parity/graph.json"), "utf8"));
    const wrapper = wrapGraph(graph, false);
    wrapper.setPermittedNodegroups(new Map([["part", true]]));

    assert.throws(
      () => wrapper.setPermittedNodegroups(new Map<string, boolean>([["part_label", false], ["nope", true]])),
      /'nope': not a nodegroup id[\s\S]*'part_label': not a grouping node/,
    );
    // Nothing changed.
    assert.isTrue(wrapper.isNodegroupPermitted(wrapper.getNodeObjectFromAlias("part").nodegroupId!, null));
  });

  // =========================================================================
  // Graph pruning
  // =========================================================================

  test("pruneGraph > should remove unpermitted nodegroups", () => {
    const graph = Graph.new({ name: "Test Graph", rootAlias: "test_graph", isResource: true, author: "Test Author" });
    const mutator = new GraphMutator(graph);
    mutator.addStringNode(null, "keep", "Keep Me", "n",
      "http://www.w3.org/2000/01/rdf-schema#Literal",
      "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
    );
    mutator.addStringNode(null, "remove", "Remove Me", "n",
      "http://www.w3.org/2000/01/rdf-schema#Literal",
      "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
    );
    const mutatedGraph = mutator.apply();
    const wrapper = wrapGraph(mutatedGraph, false);

    const nodes = wrapper.getNodeObjects();
    const keepNode = [...nodes.values()].find(n => n.alias === "keep")!;
    const removeNode = [...nodes.values()].find(n => n.alias === "remove")!;

    const permissions = new Map<string | null, boolean>();
    permissions.set("", true); // root always permitted
    permissions.set(keepNode.nodegroupId!, true);
    permissions.set(removeNode.nodegroupId!, false);
    wrapper.setPermittedNodegroups(permissions);

    wrapper.pruneGraph();

    // After pruning, only "keep" should remain (plus root)
    const prunedNodes = wrapper.getNodeObjects();
    const prunedAliases = [...prunedNodes.values()].map(n => n.alias);
    assert.isTrue(prunedAliases.includes("keep"));
    assert.isFalse(prunedAliases.includes("remove"));
  });

  // =========================================================================
  // Real data: Group model
  // =========================================================================

  test("Group model > should build and query nodes correctly", () => {
    const groupModel = (GroupJSON as any)["graph"][0];
    const graph = Graph.create(groupModel);
    const wrapper = wrapGraph(graph);

    // Verify key aliases exist
    assert.isDefined(wrapper.getNodeObjectFromAlias("group"));
    assert.isDefined(wrapper.getNodeObjectFromAlias("basic_info"));
    assert.isDefined(wrapper.getNodeObjectFromAlias("name"));

    // Root should be "group"
    const root = wrapper.getRootNode();
    assert.equal(root.alias, "group");
  });

  test("Group model > should return correct child nodes for root", () => {
    const groupModel = (GroupJSON as any)["graph"][0];
    const graph = Graph.create(groupModel);
    const wrapper = wrapGraph(graph);

    const root = wrapper.getRootNode();
    const children = wrapper.getChildNodes(root.nodeId);

    // Group root has several children
    assert.isTrue(children.size > 0);
    // "basic_info" is a known direct child
    assert.isTrue(children.has("basic_info"));
  });

  // =========================================================================
  // GraphMutator
  // =========================================================================

  test("GraphMutator > addStringNode > should add node to graph", () => {
    const graph = Graph.new({ name: "Test Graph", rootAlias: "test_graph", isResource: true, author: "Test Author" });
    const mutator = new GraphMutator(graph);

    mutator.addStringNode(
      null,
      "new_field",
      "New Field",
      "1",
      "http://www.w3.org/2000/01/rdf-schema#Literal",
      "http://www.cidoc-crm.org/cidoc-crm/P3_has_note",
      "A description"
    );

    const result = mutator.apply();

    const hasNewField = result.nodes.some(n => n.alias === "new_field");
    assert.isTrue(hasNewField);
  });

  test("GraphMutator > addSemanticNode > should add semantic node to graph", () => {
    const graph = Graph.new({ name: "Test Graph", rootAlias: "test_graph", isResource: true, author: "Test Author" });
    const mutator = new GraphMutator(graph);

    mutator.addSemanticNode(
      null,
      "semantic_group",
      "Semantic Group",
      "n",
      "http://www.cidoc-crm.org/cidoc-crm/E1_CRM_Entity",
      "http://www.cidoc-crm.org/cidoc-crm/P2_has_type"
    );

    const result = mutator.apply();

    const semanticNode = result.nodes.find(n => n.alias === "semantic_group");
    assert.isDefined(semanticNode);
    assert.equal(semanticNode!.datatype, "semantic");
  });

  test("GraphMutator > nested nodes > should create parent-child edges", () => {
    const graph = Graph.new({ name: "Test Graph", rootAlias: "test_graph", isResource: true, author: "Test Author" });
    const mutator = new GraphMutator(graph);

    mutator.addSemanticNode(
      null,
      "parent",
      "Parent",
      "n",
      "http://www.cidoc-crm.org/cidoc-crm/E1_CRM_Entity",
      "http://www.cidoc-crm.org/cidoc-crm/P2_has_type"
    );
    mutator.addStringNode(
      "parent",
      "nested_child",
      "Nested Child",
      "1",
      "http://www.w3.org/2000/01/rdf-schema#Literal",
      "http://www.cidoc-crm.org/cidoc-crm/P3_has_note"
    );

    const result = mutator.apply();
    const wrapper = wrapGraph(result);

    const parentNode = wrapper.getNodeObjectFromAlias("parent");
    const children = wrapper.getChildNodes(parentNode.nodeId);

    assert.isTrue(children.has("nested_child"));
  });

  // =========================================================================
  // WKRM (via createWKRM)
  // =========================================================================

  test("createWKRM > should create WKRM with correct properties", () => {
    const meta = GraphMeta.create({
      graphid: "test-graph-123",
      name: "Test Graph",
      slug: "test_graph",
      relatable_resource_model_ids: [],
      resource_2_resource_constraints: [],
    });

    const wkrm = createWKRM(meta);

    assert.equal(wkrm.graphId, "test-graph-123");
    assert.equal(wkrm.modelName, "Test Graph");
    assert.equal(wkrm.modelClassName, "TestGraph");
  });

  test("createWKRM > should convert slug with underscores to PascalCase", () => {
    const meta = GraphMeta.create({
      graphid: "test-graph-123",
      name: "Test Graph",
      slug: "historical_event",
      relatable_resource_model_ids: [],
      resource_2_resource_constraints: [],
    });

    const wkrm = createWKRM(meta);

    assert.equal(wkrm.modelClassName, "HistoricalEvent");
  });
});
