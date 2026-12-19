import { IViewModel, IRIVM } from "../interfaces";
import { PseudoValue } from "../pseudos";
import type { Tile } from "../static/handles";
import type { Node } from "../static/wrappers";
export declare function getViewModel<RIVM extends IRIVM<RIVM>>(parentPseudo: PseudoValue<any>, tile: Tile, node: Node, data: any, parent: IRIVM<RIVM> | null, isInner?: boolean): Promise<IViewModel | null>;
