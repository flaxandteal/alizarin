import { IViewModel } from "../interfaces";
import { PseudoValue } from "../pseudos";
import type { Tile } from "../static/handles";
import type { Node } from "../static/wrappers";
export declare class EDTFViewModel extends String implements IViewModel {
    _: IViewModel | Promise<IViewModel> | undefined;
    __parentPseudo: PseudoValue<any> | undefined;
    describeField: () => string;
    describeFieldGroup: () => string;
    __forJsonCache(): null;
    forJson(): string;
    static __create(tile: Tile, node: Node, value: any): EDTFViewModel | Promise<EDTFViewModel | null> | null;
    __asTileData(): string;
}
