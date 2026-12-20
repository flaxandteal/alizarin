interface IStaticDescriptorConfig {
    descriptor_types: {
        nodegroup_id: string;
        string_template: string;
    }[];
}
declare class StaticValue {
    id: string;
    value: string;
    __concept?: StaticConcept | null;
    __conceptId?: string | null;
    constructor(jsonData: StaticValue, concept?: StaticConcept | string | null);
    toJSON(): {
        id: string;
        value: string;
    };
    toString(): string;
    static create(referent: string | StaticConcept, valueType: string, value: string, language?: string): StaticValue;
}
declare class StaticConcept {
    id: string;
    prefLabels: {
        [lang: string]: StaticValue;
    };
    altLabels?: {
        [lang: string]: StaticValue[];
    };
    hiddenLabels?: {
        [lang: string]: StaticValue[];
    };
    scopeNotes?: {
        [lang: string]: StaticValue[];
    };
    source: string | null;
    sortOrder: number | null;
    children: StaticConcept[] | null;
    constructor(jsonData: StaticConcept);
    getPrefLabel?(): StaticValue;
    toString(): any;
    static fromValue(conceptScheme: StaticConcept | null, value: string | StaticValue | {
        [lang: string]: StaticValue;
    }, children?: (string | StaticValue | StaticConcept)[], config?: {
        baseLanguage?: string;
        source?: string | null;
        sortOrder?: number | null;
    }): StaticConcept;
}
/**
 * Type of SKOS grouping structure.
 * - ConceptScheme: Uses narrower/broader hierarchy (default)
 * - Collection: Uses flat member relationships (Arches-compatible)
 */
export type SkosNodeType = 'ConceptScheme' | 'Collection';
declare class StaticCollection {
    id: string;
    uri?: string;
    prefLabels: {
        [lang: string]: StaticValue;
    };
    altLabels?: {
        [lang: string]: StaticValue[];
    };
    scopeNotes?: {
        [lang: string]: StaticValue;
    };
    nodeType: SkosNodeType;
    concepts: {
        [conceptId: string]: StaticConcept;
    };
    __allConcepts: {
        [conceptId: string]: StaticConcept;
    };
    __values: {
        [valueId: string]: StaticValue;
    };
    static fromConceptScheme(props: {
        collectionid?: string;
        name?: string | {
            [lang: string]: StaticValue;
        } | StaticValue;
        conceptScheme: StaticConcept;
        nodeType?: SkosNodeType;
    }): StaticCollection;
    /**
     * Create a new StaticCollection.
     * @param props.nodeType - 'ConceptScheme' (default) for hierarchical, 'Collection' for flat Arches-compatible
     */
    static create(props: {
        collectionid?: string;
        uri?: string;
        name: string | {
            [lang: string]: StaticValue;
        } | StaticValue;
        concepts: StaticConcept[] | {
            [conceptId: string]: StaticConcept;
        };
        nodeType?: SkosNodeType;
    }): StaticCollection;
    constructor(jsonData: StaticCollection);
    getConceptValue?(valueId: string): StaticValue;
    getConceptByValue?(label: string): StaticConcept;
    private _syncedToRustCache;
    /**
     * Get the parent concept ID for a given concept.
     * Uses the Rust RDM cache for hierarchy lookups.
     * @returns The parent concept ID, or null if no parent (top-level concept)
     * @throws Error if WASM is not initialized
     */
    getParentId?(conceptId: string): string | null;
    /**
     * Ensure this collection's data is in the Rust RDM cache.
     * Called lazily when hierarchy lookups are needed.
     * @internal
     */
    private _ensureInRustCache;
    /**
     * Convert collection concepts to the format expected by Rust cache.
     * @internal
     */
    private _toRustCacheFormat;
    toString(): string;
}
declare class StaticDomainValue {
    id: string;
    selected: boolean;
    text: {
        [lang: string]: string;
    };
    constructor(jsonData: StaticDomainValue);
    toString(): string;
    lang(lang: string): string | undefined;
    forJson(): Promise<{
        id: string;
        selected: boolean;
        text: {
            [lang: string]: string;
        };
    }>;
}
export { StaticValue, StaticCollection, StaticConcept, StaticDomainValue, type IStaticDescriptorConfig, type SkosNodeType };
export type { StaticTranslatableString, StaticNode, StaticNodegroup, StaticEdge, StaticConstraint, StaticCard, StaticCardsXNodesXWidgets, StaticFunctionsXGraphs, StaticPublication, StaticGraphMeta, StaticLanguageDescriptors, StaticResourceDescriptors, StaticResourceSummary, StaticResourceMetadata, StaticResourceReference, StaticGraph, StaticTile, StaticResource, } from './static/data';
export { TranslatableString, Node, Nodegroup, Edge, Constraint, Card, CardsXNodesXWidgets, FunctionsXGraphs, Publication, GraphMeta, DescriptorString, type DescriptorInput, ResourceDescriptors, ResourceSummary, ResourceMetadata, ResourceReference, } from './static/wrappers';
export { Graph, Tile, Resource, ResourceRegistry } from './static/handles';
