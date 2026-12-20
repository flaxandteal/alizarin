import { IViewModel, IPseudo, GetMeta } from "../interfaces";
import type { Tile } from "../static/handles";
import type { Node } from "../static/wrappers";
import { ResourceInstanceListCacheEntry } from "./cacheEntries";
import { ResourceInstanceViewModel } from "./ResourceInstanceViewModel";
export declare class ResourceInstanceListViewModel extends Array implements IViewModel {
    _: IViewModel | Promise<IViewModel> | undefined;
    __parentPseudo: IPseudo | undefined;
    describeField: () => string;
    describeFieldGroup: () => string;
    _value: Promise<(ResourceInstanceViewModel<any> | null)[]> | null;
    toString(): string;
    forJson(): Promise<{
        type: string;
        graphId: string;
        id: string;
        title: string;
        descriptors: import("../static-types").StaticResourceDescriptors;
        meta: {
            [key: string]: any;
        };
        root: any;
    }[]>;
    __forJsonCache(getMeta: GetMeta): Promise<ResourceInstanceListCacheEntry>;
    static __create(tile: Tile, node: Node, value: any, cacheEntry?: ResourceInstanceListCacheEntry | null): Promise<ResourceInstanceListViewModel | null>;
    __asTileData(): Promise<import("../interfaces").IStringKeyedObject[]>;
}
