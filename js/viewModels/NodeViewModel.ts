import { IStringKeyedObject } from "../interfaces";
import type { Edge } from "../static/wrappers";
import { AttrPromise } from "../utils";
import { PseudoNode } from "../pseudos";

// A graph node's structure (its edges and children), not a tile value: its
// parent is a PseudoNode, not an IPseudo, so it isn't an IViewModel.
export class NodeViewModel implements IStringKeyedObject {
  [key: string | symbol]: any;
  then: undefined;
  [Symbol.toPrimitive]: undefined;

  __parentPseudo: PseudoNode;
  __parentWkrm: any | null;

  constructor(
    parentPseudo: PseudoNode,
    parentWkrm: any | null,
  ) {
    this.__parentPseudo = parentPseudo;
    this.__parentWkrm = parentWkrm;
    return new Proxy(this, {
      set: (object, key, value) => {
        const k: string = typeof key === 'symbol' ? key.description || '' : key;
        if (key in object) {
          object[key] = value;
        } else if (k.startsWith("__") || k in object) {
          object[k] = value;
        } else {
          throw new Error("Cannot set values on a node");
        }
        return true;
      },
      get: (object, key) => {
        const k: string = typeof key === 'symbol' ? key.description || '' : key;

        if (key.toString() === "Symbol.toStringTag") {
          return () => this.constructor.name;
        }

        if (key in object) {
          return object[key];
        } else if (k.startsWith("__") || k in object) {
          return object[k];
        } else if (k == "_") {
          return this.__parentPseudo.node;
        } else if (k.endsWith("$edge")) {
          return this.__getEdgeTo(k.substring(0, k.length - 5));
        }
        if (k == "length") {
          return object.__parentPseudo.size;
        }
        return new AttrPromise((resolve) => {
          object.__get(k).then(resolve);
        });
      },
    });
  }

  // Synchronous, as every toString: `String(node)` was "[object Promise]".
  // `await node.toString()` still gives the alias.
  toString(): string {
    if (!this.__parentPseudo) {
      return "[NodeViewModel]";
    }
    const alias = this.__parentPseudo.alias;
    return alias || "[unnamed]";
  }

  async __getEdgeTo(key: string) {
    const childNode = this.__parentPseudo.childNodes.get(key);

    if (!childNode) {
      throw new Error(`Child node key ${key} missing`);
    }

    // The pseudo node and its children are the backend's own, snake_case.
    const domainId = this.__parentPseudo.nodeid;
    const rangeId = childNode.nodeid;
    const edges = this.__parentWkrm.getEdgeObjects().filter(
      (edge: Edge) => edge.domainNodeId === domainId && edge.rangeNodeId === rangeId
    );
    if (edges.length !== 1) {
      throw new Error(`Number of edges from ${domainId}->${rangeId} != 1`);
    }
    return edges[0];
  }

  async __get(key: string) {
    const pseudo = this.__parentWkrm.createPseudoNodeChild(key, this.__parentPseudo);
    return NodeViewModel.__create(pseudo, this.__parentWkrm);
  }

  static async __create(
    pseudo: PseudoNode,
    parent: any | null,
  ): Promise<NodeViewModel> {
    const node = new NodeViewModel(pseudo, parent);
    return node;
  }
}
