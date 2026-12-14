import { IStringKeyedObject, IViewModel, IPseudo, IRIVM } from "./interfaces.ts";
import { PseudoList } from "./pseudos";
import type { PseudoValue } from "./pseudos";
import { StaticTile, StaticNode } from "./static-types";
export declare function resetTimingStats(): void;
export declare function getTimingStats(): {
    wasmAvgMs: number;
    wrapAvgMs: number;
    wasmCalls: number;
    wasmTotalMs: number;
    wrapCalls: number;
    wrapTotalMs: number;
};
export declare function logTimingStats(label?: string): void;
declare class SemanticViewModel implements IStringKeyedObject, IViewModel {
    [key: string | symbol]: any;
    _: IViewModel | Promise<IViewModel> | undefined;
    then: undefined;
    [Symbol.toPrimitive]: undefined;
    get [Symbol.toStringTag](): string;
    __parentPseudo: PseudoValue<any> | undefined;
    __childValues: Map<string, any>;
    __parentWkri: IRIVM<any> | null;
    __tile: StaticTile | null;
    __node: StaticNode;
    __forJsonCache(): null;
    describeField: () => string;
    describeFieldGroup: () => string;
    /** Each child's JSON form, by alias, as Python's for_json gives. */
    forJson(): Promise<Record<string, any>>;
    constructor(parentWkri: IRIVM<any> | null, tile: StaticTile | null, node: StaticNode);
    /** The group, by its node's alias, as Python's str: never its children,
     * which may not be loaded yet (lazy resources); `forJson` gives those. */
    toString(): string;
    toObject(): Promise<Record<string, any>>;
    /**
     * An empty, editable list for child `key` when it is multi-valued (its own
     * cardinality-n nodegroup) and has no values yet, so it can be pushed to;
     * null for any other child. As Python's SemanticViewModel.
     */
    __emptyChildList(key: string): PseudoList | null;
    __get(key: string): Promise<any>;
    __has(key: string): any;
    __getChildValue(key: string): Promise<IPseudo> | null | undefined;
    static __create(tile: StaticTile, node: StaticNode, _value: any, parent: IRIVM<any> | null): Promise<SemanticViewModel>;
    __asTileData(): Promise<[null, any[]]>;
}
export { SemanticViewModel };
