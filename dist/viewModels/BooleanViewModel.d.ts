import { IViewModel } from "../interfaces";
import { PseudoValue } from "../pseudos";
import type { Tile } from "../static/handles";
import type { Node } from "../static/wrappers";
import { StaticNodeConfigBoolean } from '../nodeConfig';
export declare class BooleanViewModel extends Boolean implements IViewModel {
    _: IViewModel | Promise<IViewModel> | undefined;
    __parentPseudo: PseudoValue<any> | undefined;
    __config: StaticNodeConfigBoolean;
    describeField: () => string;
    describeFieldGroup: () => string;
    constructor(value: boolean, config: StaticNodeConfigBoolean);
    toString(lang?: string | undefined): string;
    __forJsonCache(): null;
    forJson(): boolean;
    static __create(tile: Tile, node: Node, value: any): BooleanViewModel | Promise<BooleanViewModel | null> | null;
    __asTileData(): boolean;
}
