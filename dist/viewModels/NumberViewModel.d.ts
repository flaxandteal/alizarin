import { IViewModel } from "../interfaces";
import { PseudoValue } from "../pseudos";
import type { Tile } from "../static/handles";
import type { Node } from "../static/wrappers";
export declare class NumberViewModel extends Number implements IViewModel {
    _: IViewModel | Promise<IViewModel> | undefined;
    __parentPseudo: PseudoValue<any> | undefined;
    describeField: () => string;
    describeFieldGroup: () => string;
    toString(): string;
    __forJsonCache(): null;
    forJson(): number;
    static __create(tile: Tile, node: Node, value: any): NumberViewModel | Promise<NumberViewModel | null> | null;
    __asTileData(): number;
}
