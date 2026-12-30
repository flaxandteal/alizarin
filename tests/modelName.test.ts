import { describe, test, expect, beforeAll, beforeEach } from 'vitest';
import { ArchesClientLocal } from "../js/client";
import { ResourceInstanceViewModel } from "../js/viewModels";
import { graphManager, staticStore } from "../js/graphManager";
import { RDM } from "../js/rdm";
import { initWasmForTests } from './wasm-init';

// A model class named as a minifier leaves it: its own name is gone.
function renamed<C extends abstract new (...args: any[]) => unknown>(cls: C, name: string): C {
  Object.defineProperty(cls, 'name', { value: name });
  return cls;
}

const archesClient = new ArchesClientLocal({
  allGraphFile: () => "tests/definitions/models/_all.json",
  graphIdToGraphFile: (graphId: string) => `tests/definitions/models/${graphId}.json`,
  graphIdToResourcesFiles: (graphId: string) => [`tests/definitions/resources/_${graphId}.json`],
  resourceIdToFile: (resourceId: string) => `tests/definitions/resources/${resourceId}.json`,
  collectionIdToFile: (collectionId: string) => `tests/definitions/collections/${collectionId}.json`,
});
graphManager.archesClient = archesClient;
staticStore.archesClient = archesClient;
RDM.archesClient = archesClient;

describe("a model class names its model", () => {
  beforeAll(async () => {
    await initWasmForTests();
  });

  beforeEach(async () => {
    await graphManager.initialize({ defaultAllowAllNodegroups: true });
  });

  test("by its class name, with no type argument", async () => {
    class Group extends ResourceInstanceViewModel {}
    const Groups = await graphManager.get(Group);
    expect(Groups.wkrm.modelClassName).toBe("Group");
  });

  test("by `of`, whatever a minifier calls the class", async () => {
    const Group = renamed(class extends ResourceInstanceViewModel.of("Group") {}, "l");
    expect(Group.name).toBe("l");
    expect(Group.modelName).toBe("Group");
    const Groups = await graphManager.get(Group);
    expect(Groups.wkrm.modelClassName).toBe("Group");
  });

  test("by `static modelName`, whatever a minifier calls the class", async () => {
    const Group = renamed(class extends ResourceInstanceViewModel {
      static modelName = "Group";
    }, "u");
    const Groups = await graphManager.loadGraph(Group);
    expect(Groups.wkrm.modelClassName).toBe("Group");
  });

  test("a subclass of a named class is of the same model", async () => {
    class Group extends ResourceInstanceViewModel.of("Group") {}
    const Special = renamed(class extends Group {}, "a");
    const Groups = await graphManager.get(Special);
    expect(Groups.wkrm.modelClassName).toBe("Group");
  });

  test("a renamed class with no modelName says how to name its model", async () => {
    const Group = renamed(class extends ResourceInstanceViewModel {}, "l");
    await expect(graphManager.get(Group)).rejects.toThrow(
      /No graph metadata for model l\..*If a minifier renamed the class.*AlizarinModel\.of/,
    );
  });

  test("a class replaces the default class of a model first loaded by id", async () => {
    // Fresh, as getResource leaves it: loaded by graph id, with a default class.
    const graphId = graphManager.wkrms.get("Group")!.graphId;
    graphManager.graphs.delete(graphId);
    const byId = await graphManager.loadGraph(graphId);
    class Group extends ResourceInstanceViewModel.of("Group") {
      greeting() { return "hello"; }
    }
    const Groups = await graphManager.get(Group);
    expect(Groups).toBe(byId);
    expect(Groups.viewModelClass).toBe(Group);
    const [group] = await Groups.all({ limit: 1 });
    expect(group).toBeInstanceOf(Group);
    expect((group as Group).greeting()).toBe("hello");
  });

  test("a subclass replaces its superclass; the superclass then gets the subclass", async () => {
    const graphId = graphManager.wkrms.get("Person")!.graphId;
    graphManager.graphs.delete(graphId);
    class Person extends ResourceInstanceViewModel.of("Person") {}
    class Author extends Person {}
    const People = await graphManager.get(Person);
    expect(await graphManager.get(Author)).toBe(People);
    expect(People.viewModelClass).toBe(Author);
    expect(await graphManager.loadGraph(Person)).toBe(People);
    expect(People.viewModelClass).toBe(Author);
  });

  test("an unrelated class leaves the first class bound", async () => {
    const graphId = graphManager.wkrms.get("Person")!.graphId;
    graphManager.graphs.delete(graphId);
    class Person extends ResourceInstanceViewModel.of("Person") {}
    class Other extends ResourceInstanceViewModel.of("Person") {}
    const People = await graphManager.get(Person);
    expect(await graphManager.get(Other)).toBe(People);
    expect(People.viewModelClass).toBe(Person);
  });

  test("an unknown name given as a string says nothing of minifiers", async () => {
    const refused = graphManager.get("NoSuchModel");
    await expect(refused).rejects.toThrow(/No graph metadata for model NoSuchModel/);
    await expect(refused).rejects.not.toThrow(/minifier/);
  });
});
