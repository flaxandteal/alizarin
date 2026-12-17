import { test } from "vitest";
import { createStaticGraph, Graph, StaticCollection, StaticConcept } from '../js/static-types';

async function basicGraph({}, use: any) {
  const graph = createStaticGraph({
    author: "Author",
    description: "Graph description",
    name: "Graph",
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
