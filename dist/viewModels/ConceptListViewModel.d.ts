import { IViewModel, IPseudo, GetMeta } from "../interfaces";
import type { Tile } from "../static/handles";
import type { Node } from "../static/wrappers";
import { ConceptListCacheEntry } from "./cacheEntries";
import { ConceptValueViewModel } from "./ConceptValueViewModel";
export declare class ConceptListViewModel extends Array implements IViewModel {
    _: IViewModel | Promise<IViewModel> | undefined;
    __parentPseudo: IPseudo | undefined;
    describeField: () => string;
    describeFieldGroup: () => string;
    _value: Promise<(ConceptValueViewModel | null)[]> | null;
    toString(): string;
    forJson(): Promise<import("../static-types").StaticValue[]>;
    __forJsonCache(getMeta: GetMeta): Promise<ConceptListCacheEntry>;
    static __create(tile: Tile, node: Node, value: any, cacheEntry?: ConceptListCacheEntry | null): Promise<ConceptListViewModel>;
    __asTileData(): Promise<string[]>;
}
