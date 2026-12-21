import { IViewModel, IRIVM } from "../interfaces";
import { PseudoValue } from "../pseudos";
import { SemanticViewModel } from "../semantic";
import type { Tile } from "../static/handles";
import type { Node } from "../static/wrappers";
import { CUSTOM_DATATYPES } from "./types";
import { ResourceInstanceViewModel } from "./ResourceInstanceViewModel";
import { ResourceInstanceListViewModel } from "./ResourceInstanceListViewModel";
import { StringViewModel } from "./StringViewModel";
import { DateViewModel } from "./DateViewModel";
import { GeoJSONViewModel } from "./GeoJSONViewModel";
import { EDTFViewModel } from "./EDTFViewModel";
import { NonLocalizedStringViewModel } from "./NonLocalizedStringViewModel";
import { NumberViewModel } from "./NumberViewModel";
import { BooleanViewModel } from "./BooleanViewModel";
import { UrlViewModel } from "./UrlViewModel";
import { DomainValueViewModel } from "./DomainValueViewModel";
import { DomainValueListViewModel } from "./DomainValueListViewModel";
import { ConceptValueViewModel } from "./ConceptValueViewModel";
import { ConceptListViewModel } from "./ConceptListViewModel";

export async function getViewModel<RIVM extends IRIVM<RIVM>>(
  parentPseudo: PseudoValue<any>,
  tile: Tile,
  node: Node,
  data: any,
  parent: IRIVM<RIVM> | null,
  isInner: boolean = false
): Promise<IViewModel | null> {
  let vm;
  // What a value is rendered from without fetching is in the loader's
  // stores, as value caches loaded them (`../valueCache`): related
  // resources in the resource registry, concepts and extension entries
  // beside the RDM. The view models look there themselves, so no entry is
  // passed in here.
  const datatype = isInner ? "semantic" : CUSTOM_DATATYPES.get(node.datatype) ?? node.datatype;

  if (!(typeof datatype == "string")) {
    // @ts-expect-error Cannot make a static member part of the interface
    vm = await datatype.__create(tile, node, data, null);
  } else {
    switch (datatype) {
      case "semantic":
        vm = await SemanticViewModel.__create(
          tile,
          node,
          data,
          parent,
        );
        break;
      case "domain-value":
        vm = await DomainValueViewModel.__create(tile, node, data);
        break;
      case "domain-value-list":
        vm = await DomainValueListViewModel.__create(tile, node, data);
        break;
      case "concept":
        vm = await ConceptValueViewModel.__create(tile, node, data, null);
        break;
      case "resource-instance":
        vm = await ResourceInstanceViewModel.__create(tile, node, data, null);
        break;
      case "resource-instance-list":
        vm = await ResourceInstanceListViewModel.__create(tile, node, data, null);
        break;
      case "concept-list":
        vm = await ConceptListViewModel.__create(tile, node, data, null);
        break;
      case "date":
        vm = await DateViewModel.__create(tile, node, data);
        break;
      case "geojson-feature-collection":
        vm = await GeoJSONViewModel.__create(tile, node, data);
        break;
      case "boolean":
        vm = await BooleanViewModel.__create(tile, node, data);
        break;
      case "string":
        vm = await StringViewModel.__create(tile, node, data);
        break
      case "number":
        vm = await NumberViewModel.__create(tile, node, data);
        break
      case "edtf":
        vm = await EDTFViewModel.__create(tile, node, data);
        break;
      case "url":
        vm = await UrlViewModel.__create(tile, node, data);
        break;
      case "non-localized-string":
        vm = await NonLocalizedStringViewModel.__create(tile, node, data);
        break;
      default:
        console.warn("Missing type for tile", tile.tileId, "on node", node.alias, "with type", node.datatype);
        vm = await NonLocalizedStringViewModel.__create(tile, node, data);
    }
  }

  if (vm === null) {
    return null;
  }

  vm.__parentPseudo = parentPseudo;
  if (vm instanceof Array) {
    for (const vme of vm) {
      if (vme instanceof Promise) {
        vme.then(vmep => { if (vmep !== null) vmep.__parentPseudo = parentPseudo; });
      } else {
        vme.__parentPseudo = parentPseudo;
      }
    }
  }

  return vm;
}
