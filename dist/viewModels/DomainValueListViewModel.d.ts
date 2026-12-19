import { IViewModel } from "../interfaces";
import { PseudoValue } from "../pseudos";
import type { Tile } from "../static/handles";
import type { Node } from "../static/wrappers";
import { DomainValueViewModel } from "./DomainValueViewModel";
export declare class DomainValueListViewModel extends Array implements IViewModel {
    _: IViewModel | Promise<IViewModel> | undefined;
    __parentPseudo: PseudoValue<any> | undefined;
    describeField: () => string;
    describeFieldGroup: () => string;
    _value: Promise<(DomainValueViewModel | null)[]> | null;
    toString(): string;
    forJson(): Promise<import("../static-types").StaticDomainValue[]>;
    __forJsonCache(): null;
    static __create(tile: Tile, node: Node, value: any): Promise<DomainValueListViewModel>;
    __asTileData(): Promise<string[]>;
}
