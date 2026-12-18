import { test } from "vitest";
import { Graph, StaticCollection, StaticConcept } from '../js/static-types';

async function basicGraph({}, use: any) {
  const graph = Graph.new({
    author: "Author",
    description: "Graph description",
    name: "Graph",
    rootAlias: "graph",
    isResource: true,
  });
  await use(graph);
}

async function basicCollection({}, use: any) {
  const graph = StaticCollection.fromConceptScheme({
    conceptScheme: StaticConcept.fromValue(
      null,
      "My Concept",
      ["Concept A", "Concept B", "Concept C"]
    )
  });
  await use(graph);
}

const coreTest = test.extend<{
  basicGraph: Graph,
  basicCollection: StaticCollection
}>({
  basicGraph: basicGraph as any,
  basicCollection: basicCollection as any
});

export { coreTest };
