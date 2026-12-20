import { IStringKeyedObject, IInstanceWrapper, IModelWrapper, IViewModel, IPseudo, IRIVM, GetMeta } from "../interfaces";
import type { StaticTile as StaticTileJson } from "../static/data";
import type { Tile } from "../static/handles";
import { ResourceDescriptors, type DescriptorString, type Node } from "../static/wrappers";
import { viewContext } from "./types";
import { ResourceInstanceCacheEntry } from "./cacheEntries";
export declare class ResourceInstanceViewModel<RIVM extends IRIVM<RIVM>> implements IStringKeyedObject {
    [key: string | symbol]: any;
    _: IViewModel | Promise<IViewModel> | undefined;
    $: IInstanceWrapper<RIVM> | null;
    __: IModelWrapper<RIVM> | null;
    __parentPseudo: IPseudo | undefined;
    __cacheEntry: ResourceInstanceCacheEntry | null;
    id: string;
    then: undefined;
    [Symbol.toPrimitive]: undefined;
    gm: typeof viewContext.graphManager;
    toString(): string;
    /**
     * Apply every value assigned since the last commit (`place.name = ...`,
     * `place.names.push({...})`), all or nothing, through core: values coerced,
     * stored Derive functions rerun for what changed. Returns the tiles to write
     * and the ids to delete; persisting them is the caller's. As Python's
     * `commit()`.
     */
    $commit(): {
        upserted: StaticTileJson[];
        removed: string[];
    };
    /** Drop every value assigned since the last commit. As Python's `discard()`. */
    $discard(): void;
    describeField: () => string;
    describeFieldGroup: () => string;
    getName(retrieveIfNeeded?: boolean): Promise<DescriptorString | null>;
    getSlug(retrieveIfNeeded?: boolean): Promise<string | null>;
    getDescription(retrieveIfNeeded?: boolean): Promise<DescriptorString | null>;
    getMapPopup(retrieveIfNeeded?: boolean): Promise<DescriptorString | null>;
    getDescriptors(retrieveIfNeeded?: boolean): Promise<ResourceDescriptors | undefined>;
    __has(key: string): Promise<boolean | undefined>;
    __asTileData(): Promise<IStringKeyedObject>;
    __forJsonCache(getMeta: GetMeta): Promise<ResourceInstanceCacheEntry>;
    forJson(cascade?: boolean): Promise<{
        type: string;
        graphId: string;
        id: string;
        title: string;
        descriptors: import("../static-types").StaticResourceDescriptors;
        meta: {
            [key: string]: any;
        };
        root: any;
    }>;
    /**
     * Get JSON representation with display-friendly values.
     *
     * Unlike forJson() which returns tile data format (language maps, StaticReference objects),
     * this returns human-readable strings using registered display serializers.
     *
     * Use this for ETL/export/indexing where you want display strings instead of structured data.
     *
     * @param cascade - If true, ensures the resource is fully populated before serializing
     * @param language - Language code for display strings (defaults to current language)
     * @returns JSON with display-friendly values
     */
    forDisplayJson(cascade?: boolean, language?: string): Promise<{
        type: string;
        graphId: string;
        id: string;
        title: string;
        descriptors: import("../static-types").StaticResourceDescriptors;
        meta: {
            [key: string]: any;
        };
        root: any;
    }>;
    retrieve(): Promise<[IInstanceWrapper<RIVM>, IModelWrapper<RIVM>]>;
    constructor(id: string, modelWrapper: IModelWrapper<RIVM> | null, instanceWrapperFactory: ((rivm: RIVM) => IInstanceWrapper<RIVM>) | null, cacheEntry: object | null);
    static __create(tile: Tile, node: Node, value: any, cacheEntry: ResourceInstanceCacheEntry | null): Promise<ResourceInstanceViewModel<any> | null>;
}
