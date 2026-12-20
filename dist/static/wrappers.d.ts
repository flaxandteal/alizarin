import type { StaticCard, StaticCardsXNodesXWidgets, StaticConstraint, StaticEdge, StaticFunctionsXGraphs, StaticGraphMeta, StaticNode, StaticNodegroup, StaticPublication, StaticResourceDescriptors, StaticResourceMetadata, StaticResourceReference, StaticResourceSummary, StaticTranslatableString } from './data';
/** The base: a wrapper over core's JSON for one static type. */
export declare abstract class JsonWrapper<T extends object> {
    /** Core's JSON, which this reads and writes. */
    protected readonly json: T;
    constructor(json: T);
    /** Core's JSON: the object this wraps, not a copy. */
    toJSON(): T;
}
/** What a translatable field accepts: text in the current language, core's
 *  language map, or a wrapper. */
export type TranslatableInput = string | StaticTranslatableString | TranslatableString;
/**
 * A translatable string: language code to text. String-like: `toString()` is
 * the text in the current language, else English, else the lowest language
 * code's, else empty.
 */
export declare class TranslatableString extends JsonWrapper<StaticTranslatableString> {
    /** A translatable string from text in `lang` (by default the current
     *  language), a language map (copied), or a wrapper (shared). */
    static from(value: TranslatableInput, lang?: string): TranslatableString;
    /** The text in `lang`, falling back as `toString()` does. */
    get(lang?: string): string;
    /** Set the text in `lang` (by default the current language), keeping the
     *  other languages'. */
    set(text: string, lang?: string): void;
    /** The languages this has text in. */
    get languages(): string[];
    toString(): string;
}
/** A graph's node. */
export declare class Node extends JsonWrapper<StaticNode> {
    /** A node built by core from its JSON as Arches writes it, defaults filled. */
    static create(json: Partial<StaticNode>): Node;
    /** How two nodes compare by their ids: one of `"same"`,
     *  `"same_ids_partial"`, `"nodeid_conflict"`, `"nodegroup_id_conflict"`,
     *  `"graph_id_conflict"`, `"different"`. */
    static compare(a: Node | StaticNode, b: Node | StaticNode): string;
    /** A copy over a deep copy of the JSON. */
    copy(): Node;
    get nodeId(): string;
    set nodeId(value: string);
    get name(): string;
    set name(value: string);
    get alias(): string | null;
    set alias(value: string | null);
    get datatype(): string;
    set datatype(value: string);
    get nodegroupId(): string | null;
    set nodegroupId(value: string | null);
    get graphId(): string;
    set graphId(value: string);
    get isCollector(): boolean;
    set isCollector(value: boolean);
    get isRequired(): boolean;
    set isRequired(value: boolean);
    get exportable(): boolean;
    set exportable(value: boolean);
    get sortOrder(): number | null;
    set sortOrder(value: number | null);
    get config(): {
        [key: string]: unknown;
    };
    set config(value: {
        [key: string]: unknown;
    });
    get parentProperty(): string | null;
    set parentProperty(value: string | null);
    /** One class reads as a string, several as a list, as core writes them. */
    get ontologyClass(): string | string[] | null;
    set ontologyClass(value: string | string[] | null);
    get description(): TranslatableString | null;
    set description(value: TranslatableInput | null);
    get fieldName(): string | null;
    set fieldName(value: string | null);
    get hasCustomAlias(): boolean;
    set hasCustomAlias(value: boolean);
    get isSearchable(): boolean;
    set isSearchable(value: boolean);
    get isTopNode(): boolean;
    set isTopNode(value: boolean);
    get sourceBranchPublicationId(): string | null;
    set sourceBranchPublicationId(value: string | null);
    get sourceIdentifierId(): string | null;
    set sourceIdentifierId(value: string | null);
    get isImmutable(): boolean | null;
    set isImmutable(value: boolean | null);
}
/** A graph's nodegroup. */
export declare class Nodegroup extends JsonWrapper<StaticNodegroup> {
    static create(json: Partial<StaticNodegroup>): Nodegroup;
    copy(): Nodegroup;
    get nodegroupId(): string;
    set nodegroupId(value: string);
    get cardinality(): string | null;
    set cardinality(value: string | null);
    get parentNodegroupId(): string | null;
    set parentNodegroupId(value: string | null);
    get legacyGroupId(): string | null;
    set legacyGroupId(value: string | null);
    get groupingNodeId(): string | null;
    set groupingNodeId(value: string | null);
    get sourceBranchGraphId(): string | null;
    set sourceBranchGraphId(value: string | null);
}
/** A graph's edge, from a domain node to a range node. */
export declare class Edge extends JsonWrapper<StaticEdge> {
    static create(json: Partial<StaticEdge>): Edge;
    copy(): Edge;
    get domainNodeId(): string;
    set domainNodeId(value: string);
    get rangeNodeId(): string;
    set rangeNodeId(value: string);
    get edgeId(): string;
    set edgeId(value: string);
    get graphId(): string;
    set graphId(value: string);
    get name(): string | null;
    set name(value: string | null);
    get ontologyProperty(): string | null;
    set ontologyProperty(value: string | null);
    get description(): string | null;
    set description(value: string | null);
    get sourceIdentifierId(): string | null;
    set sourceIdentifierId(value: string | null);
}
/** A card's constraint: nodes whose values are unique together. */
export declare class Constraint extends JsonWrapper<StaticConstraint> {
    static create(json: Partial<StaticConstraint>): Constraint;
    get cardId(): string;
    set cardId(value: string);
    get constraintId(): string;
    set constraintId(value: string);
    get nodes(): string[];
    set nodes(value: string[]);
    get uniqueToAllInstances(): boolean;
    set uniqueToAllInstances(value: boolean);
}
/** A graph's card, for a nodegroup. */
export declare class Card extends JsonWrapper<StaticCard> {
    static create(json: Partial<StaticCard>): Card;
    get active(): boolean;
    set active(value: boolean);
    get cardId(): string;
    set cardId(value: string);
    get componentId(): string;
    set componentId(value: string);
    get config(): unknown;
    set config(value: unknown);
    get constraints(): Constraint[];
    set constraints(value: (Constraint | StaticConstraint)[]);
    get cssClass(): string | null;
    set cssClass(value: string | null);
    get description(): TranslatableString | null;
    set description(value: TranslatableInput | null);
    get graphId(): string;
    set graphId(value: string);
    get helpEnabled(): boolean;
    set helpEnabled(value: boolean);
    get helpText(): TranslatableString;
    set helpText(value: TranslatableInput);
    get helpTitle(): TranslatableString;
    set helpTitle(value: TranslatableInput);
    get instructions(): TranslatableString;
    set instructions(value: TranslatableInput);
    get isEditable(): boolean | null;
    set isEditable(value: boolean | null);
    get name(): TranslatableString;
    set name(value: TranslatableInput);
    get nodegroupId(): string;
    set nodegroupId(value: string);
    get sortOrder(): number | null;
    set sortOrder(value: number | null);
    get visible(): boolean;
    set visible(value: boolean);
    get sourceIdentifierId(): string | null;
    set sourceIdentifierId(value: string | null);
}
/** A card's widget for a node. */
export declare class CardsXNodesXWidgets extends JsonWrapper<StaticCardsXNodesXWidgets> {
    static create(json: Partial<StaticCardsXNodesXWidgets>): CardsXNodesXWidgets;
    get cardId(): string;
    set cardId(value: string);
    get config(): unknown;
    set config(value: unknown);
    get id(): string;
    set id(value: string);
    get label(): TranslatableString;
    set label(value: TranslatableInput);
    get nodeId(): string;
    set nodeId(value: string);
    get sortOrder(): number | null;
    set sortOrder(value: number | null);
    get visible(): boolean;
    set visible(value: boolean);
    get widgetId(): string;
    set widgetId(value: string);
    get sourceIdentifierId(): string | null;
    set sourceIdentifierId(value: string | null);
}
/** A function attached to a graph, with its config. */
export declare class FunctionsXGraphs extends JsonWrapper<StaticFunctionsXGraphs> {
    static create(json: Partial<StaticFunctionsXGraphs>): FunctionsXGraphs;
    copy(): FunctionsXGraphs;
    get config(): unknown;
    set config(value: unknown);
    get functionId(): string;
    set functionId(value: string);
    get graphId(): string;
    set graphId(value: string);
    get id(): string;
    set id(value: string);
}
/** A graph's publication. */
export declare class Publication extends JsonWrapper<StaticPublication> {
    static create(json: Partial<StaticPublication>): Publication;
    copy(): Publication;
    get graphId(): string;
    set graphId(value: string);
    get notes(): string | null;
    set notes(value: string | null);
    get publicationId(): string;
    set publicationId(value: string);
    get publishedTime(): string;
    set publishedTime(value: string);
}
/** A graph's metadata, without its nodes: what a graph list holds. Arches'
 *  other graph fields are kept, and read with `extra(name)`. */
export declare class GraphMeta extends JsonWrapper<StaticGraphMeta> {
    static create(json: Partial<StaticGraphMeta>): GraphMeta;
    /** One of Arches' other graph fields, as it came; `null` when absent. */
    extra(name: string): unknown;
    get graphId(): string;
    set graphId(value: string);
    get author(): string | null;
    set author(value: string | null);
    /** How many cards the graph has. */
    get cards(): number | null;
    set cards(value: number | null);
    get cardsXNodesXWidgets(): number | null;
    set cardsXNodesXWidgets(value: number | null);
    get color(): string | null;
    set color(value: string | null);
    get description(): TranslatableString | null;
    set description(value: TranslatableInput | null);
    get edges(): number | null;
    set edges(value: number | null);
    get iconClass(): string | null;
    set iconClass(value: string | null);
    get isEditable(): boolean | null;
    set isEditable(value: boolean | null);
    get isResource(): boolean | null;
    set isResource(value: boolean | null);
    get jsonLdContext(): unknown;
    set jsonLdContext(value: unknown);
    get name(): TranslatableString | null;
    set name(value: TranslatableInput | null);
    get nodegroups(): number | null;
    set nodegroups(value: number | null);
    get nodes(): number | null;
    set nodes(value: number | null);
    get ontologyId(): string[] | null;
    set ontologyId(value: string[] | null);
    get publication(): {
        [key: string]: string | null;
    } | null;
    set publication(value: {
        [key: string]: string | null;
    } | null);
    get relatableResourceModelIds(): string[];
    set relatableResourceModelIds(value: string[]);
    get resource2ResourceConstraints(): unknown[] | null;
    set resource2ResourceConstraints(value: unknown[] | null);
    get root(): Node | null;
    set root(value: Node | StaticNode | null);
    get slug(): string | null;
    set slug(value: string | null);
    get subtitle(): TranslatableString | null;
    set subtitle(value: TranslatableInput | null);
    get version(): string | null;
    set version(value: string | null);
}
/**
 * The language a read in `lang` gives among `held`: `lang` if held, else the
 * current language if held, else "en", else the lowest code held; `undefined`
 * if none is. A blank language is none. As core's descriptors resolve it.
 */
export declare function resolveLanguage(held: string[], lang?: string): string | undefined;
/**
 * A descriptor (a name, description or map popup): a `String` in one
 * language, chosen when made (see `resolveLanguage`), holding every
 * language's text. Compare with `==` or `String(...)`: as any `String`
 * object, it is not `===` a string.
 */
export declare class DescriptorString extends String {
    /** The language this string is in. */
    readonly language: string;
    private readonly byLanguage;
    constructor(byLanguage: Record<string, string>, lang?: string);
    /** The text in `lang`, falling back as `resolveLanguage` does; "" if none. */
    get(lang?: string): string;
    /** The languages this has text in. */
    get languages(): string[];
    /** Every language's text. */
    get translations(): Record<string, string>;
}
/** What a descriptor accepts: text in the current language, or every
 *  language's (a `DescriptorString` or a language map). */
export type DescriptorInput = string | DescriptorString | Record<string, string>;
declare const DESCRIPTOR_FIELD_KEYS: {
    readonly name: "name";
    readonly mapPopup: "map_popup";
    readonly description: "description";
};
/** A resource's descriptors: its name, map popup and description in each
 *  language computed (Arches' per-language form), and its slug and
 *  representative point, each `null` until built. */
export declare class ResourceDescriptors extends JsonWrapper<StaticResourceDescriptors> {
    static create(json: Partial<StaticResourceDescriptors>): ResourceDescriptors;
    /** No descriptors. */
    static empty(): ResourceDescriptors;
    /** Whether every descriptor is absent, as core reads it (an empty string
     *  is a descriptor). */
    isEmpty(): boolean;
    copy(): ResourceDescriptors;
    /** The languages these hold descriptors in. */
    get languages(): string[];
    /** A descriptor in `lang`, falling back as `resolveLanguage` does among the
     *  languages that have it; `null` if none has. */
    get(field: keyof typeof DESCRIPTOR_FIELD_KEYS, lang?: string): DescriptorString | null;
    /** Set a descriptor: a string in the current language, keeping the others';
     *  every language's text, replacing them; `null` removes it in every one. */
    set(field: keyof typeof DESCRIPTOR_FIELD_KEYS, value: DescriptorInput | null): void;
    /** Each language's descriptors: the entries that are objects. */
    private entries;
    get name(): DescriptorString | null;
    set name(value: DescriptorInput | null);
    get mapPopup(): DescriptorString | null;
    set mapPopup(value: DescriptorInput | null);
    get description(): DescriptorString | null;
    set description(value: DescriptorInput | null);
    get slug(): string | null;
    set slug(value: string | null);
    /** A geojson Point, as a string. */
    get point(): string | null;
    set point(value: string | null);
}
/** A resource's summary: its instance fields, without tiles. */
export declare class ResourceSummary extends JsonWrapper<StaticResourceSummary> {
    static create(json: Partial<StaticResourceSummary>): ResourceSummary;
    /** The summaries of a business data file's resources, without reading
     *  their tiles: core's reading, as on every backend. */
    static fromBusinessData(json: string): ResourceSummary[];
    copy(): ResourceSummary;
    /** The resource's metadata header, as core makes it from a summary. */
    toMetadata(): ResourceMetadata;
    get resourceInstanceId(): string;
    set resourceInstanceId(value: string);
    get graphId(): string;
    set graphId(value: string);
    get name(): string;
    set name(value: string);
    get descriptors(): ResourceDescriptors | null;
    set descriptors(value: ResourceDescriptors | StaticResourceDescriptors | null);
    get metadata(): {
        [key: string]: string;
    };
    set metadata(value: {
        [key: string]: string;
    });
    get createdTime(): string | null;
    set createdTime(value: string | null);
    get lastModified(): string | null;
    set lastModified(value: string | null);
    get publicationId(): string | null;
    set publicationId(value: string | null);
    get principalUserId(): number | null;
    set principalUserId(value: number | null);
    get legacyId(): string | null;
    set legacyId(value: string | null);
    get graphPublicationId(): string | null;
    set graphPublicationId(value: string | null);
    get resourceInstanceLifecycleStateId(): string | null;
    set resourceInstanceLifecycleStateId(value: string | null);
    /** The lifecycle states that conflicted when this was read; empty if none. */
    get lifecycleStateConflict(): string[];
    set lifecycleStateConflict(value: string[]);
}
/** A resource instance's own fields: a resource's `resourceInstance`. */
export declare class ResourceMetadata extends JsonWrapper<StaticResourceMetadata> {
    static create(json: Partial<StaticResourceMetadata>): ResourceMetadata;
    copy(): ResourceMetadata;
    get descriptors(): ResourceDescriptors;
    set descriptors(value: ResourceDescriptors | StaticResourceDescriptors);
    get graphId(): string;
    set graphId(value: string);
    get name(): string;
    set name(value: string);
    get resourceInstanceId(): string;
    set resourceInstanceId(value: string);
    get publicationId(): string | null;
    set publicationId(value: string | null);
    get principalUserId(): number | null;
    set principalUserId(value: number | null);
    get legacyId(): string | null;
    set legacyId(value: string | null);
    get graphPublicationId(): string | null;
    set graphPublicationId(value: string | null);
    get createdTime(): string | null;
    set createdTime(value: string | null);
    get lastModified(): string | null;
    set lastModified(value: string | null);
    get resourceInstanceLifecycleStateId(): string | null;
    set resourceInstanceLifecycleStateId(value: string | null);
    get lifecycleStateConflict(): string[];
    set lifecycleStateConflict(value: string[]);
}
/** A reference to a resource, as a resource-instance value holds one. */
export declare class ResourceReference extends JsonWrapper<StaticResourceReference> {
    static create(json: Partial<StaticResourceReference>): ResourceReference;
    copy(): ResourceReference;
    get id(): string;
    set id(value: string);
    get graphId(): string;
    set graphId(value: string);
    get type(): string | null;
    set type(value: string | null);
    get title(): string | null;
    set title(value: string | null);
    get root(): unknown;
    set root(value: unknown);
    get meta(): {
        [key: string]: unknown;
    } | null;
    set meta(value: {
        [key: string]: unknown;
    } | null);
}
export {};
