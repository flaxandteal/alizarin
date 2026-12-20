/**
 * Core's JSON for the static types, as types only: the shape core serialises
 * (Arches' snake_case field names). There is no runtime class: core builds
 * these (`constructStatic`), and the wrappers in ./wrappers read and write
 * them. Fields core omits when empty are optional here; the wrappers read
 * them as `null` (notes/static-wrapper-design.md).
 */
/** A translatable string: language code to text. */
export type StaticTranslatableString = {
    [lang: string]: string;
};
export interface StaticNode {
    nodeid: string;
    name: string;
    alias: string | null;
    datatype: string;
    nodegroup_id: string | null;
    graph_id: string;
    is_collector: boolean;
    isrequired: boolean;
    exportable: boolean;
    sortorder: number | null;
    config: {
        [key: string]: unknown;
    };
    parentproperty: string | null;
    /** One class is written as a string, several as a list. */
    ontologyclass: string | string[] | null;
    description: StaticTranslatableString | null;
    fieldname: string | null;
    hascustomalias: boolean;
    issearchable: boolean;
    istopnode: boolean;
    sourcebranchpublication_id: string | null;
    source_identifier_id?: string;
    is_immutable?: boolean;
}
export interface StaticNodegroup {
    nodegroupid: string;
    cardinality: string | null;
    parentnodegroup_id: string | null;
    legacygroupid: string | null;
    grouping_node_id?: string;
    sourcebranch_graph_id?: string;
}
export interface StaticEdge {
    domainnode_id: string;
    rangenode_id: string;
    edgeid: string;
    graph_id: string;
    name: string | null;
    ontologyproperty: string | null;
    description: string | null;
    source_identifier_id?: string;
}
export interface StaticConstraint {
    card_id: string;
    constraintid: string;
    nodes: string[];
    uniquetoallinstances: boolean;
}
export interface StaticCard {
    active: boolean;
    cardid: string;
    component_id: string;
    config?: unknown;
    constraints: StaticConstraint[];
    cssclass?: string;
    description: StaticTranslatableString | null;
    graph_id: string;
    helpenabled: boolean;
    helptext: StaticTranslatableString;
    helptitle: StaticTranslatableString;
    instructions: StaticTranslatableString;
    is_editable: boolean | null;
    name: StaticTranslatableString;
    nodegroup_id: string;
    sortorder: number | null;
    visible: boolean;
    source_identifier_id?: string;
}
export interface StaticCardsXNodesXWidgets {
    card_id: string;
    config: unknown;
    id: string;
    label: StaticTranslatableString;
    node_id: string;
    sortorder: number | null;
    visible: boolean;
    widget_id: string;
    source_identifier_id?: string;
}
export interface StaticFunctionsXGraphs {
    config: unknown;
    function_id: string;
    graph_id: string;
    id: string;
}
export interface StaticPublication {
    graph_id: string;
    notes: string | null;
    publicationid: string;
    published_time: string;
}
export interface StaticGraphMeta {
    graphid: string;
    author: string | null;
    cards: number | null;
    cards_x_nodes_x_widgets: number | null;
    color: string | null;
    description: StaticTranslatableString | null;
    edges: number | null;
    iconclass: string | null;
    is_editable: boolean | null;
    isresource: boolean | null;
    jsonldcontext: unknown;
    name: StaticTranslatableString | null;
    nodegroups: number | null;
    nodes: number | null;
    ontology_id: string[] | null;
    publication: {
        [key: string]: string | null;
    } | null;
    relatable_resource_model_ids: string[];
    resource_2_resource_constraints: unknown[] | null;
    root: StaticNode | null;
    slug: string | null;
    subtitle: StaticTranslatableString | null;
    version: string | null;
    /** Arches' other graph fields, kept as they came. */
    [extra: string]: unknown;
}
/** One language's descriptors, as Arches keeps them. */
export interface StaticLanguageDescriptors {
    name?: string;
    map_popup?: string;
    description?: string;
}
/** A resource's descriptors as core writes them: by language, then
 *  descriptor (`{"en": {"name": ...}, "de": {...}}`), with alizarin's slug
 *  and point, which have no language, beside them. */
export interface StaticResourceDescriptors {
    slug?: string;
    /** A geojson Point, as a string. */
    point?: string;
    [language: string]: StaticLanguageDescriptors | string | undefined;
}
export interface StaticResourceSummary {
    resourceinstanceid: string;
    graph_id: string;
    name: string;
    descriptors?: StaticResourceDescriptors;
    metadata: {
        [key: string]: string;
    };
    createdtime?: string;
    lastmodified?: string;
    publication_id?: string;
    principaluser_id?: number;
    legacyid: string | null;
    graph_publication_id?: string;
    resource_instance_lifecycle_state_id?: string;
    lifecycle_state_conflict?: string[];
}
export interface StaticResourceMetadata {
    descriptors: StaticResourceDescriptors;
    graph_id: string;
    name: string;
    resourceinstanceid: string;
    publication_id?: string;
    principaluser_id?: number;
    legacyid: string | null;
    graph_publication_id?: string;
    createdtime?: string;
    lastmodified?: string;
    resource_instance_lifecycle_state_id?: string;
    lifecycle_state_conflict?: string[];
}
export interface StaticResourceReference {
    id: string;
    graphId: string;
    type?: string;
    title?: string;
    root?: unknown;
    meta?: {
        [key: string]: unknown;
    };
}
export interface StaticGraph {
    graphid: string;
    name: StaticTranslatableString;
    author: string | null;
    subtitle: StaticTranslatableString | null;
    description: StaticTranslatableString | null;
    nodes: StaticNode[];
    nodegroups: StaticNodegroup[];
    edges: StaticEdge[];
    root: StaticNode;
    version: string | null;
    iconclass: string | null;
    color: string | null;
    isresource: boolean | null;
    slug: string | null;
    is_editable: boolean | null;
    /** One id is written as a string, several as a list. */
    ontology_id: string | string[] | null;
    template_id: string | null;
    deploymentdate: string | null;
    deploymentfile: string | null;
    jsonldcontext: string | null;
    config: unknown;
    relatable_resource_model_ids: string[];
    /** Kept as Arches wrote it. */
    publication: {
        [key: string]: unknown;
    } | null;
    resource_2_resource_constraints: unknown[] | null;
    source_identifier_id?: string;
    is_active?: boolean;
    has_unpublished_changes?: boolean;
    is_copy_immutable?: boolean;
    resource_instance_lifecycle?: unknown;
    spatial_views?: unknown;
    group_permissions?: unknown;
    user_permissions?: unknown;
    cards?: StaticCard[];
    cards_x_nodes_x_widgets?: StaticCardsXNodesXWidgets[];
    functions_x_graphs?: StaticFunctionsXGraphs[];
}
export interface StaticTile {
    data: {
        [nodeId: string]: unknown;
    };
    nodegroup_id: string;
    resourceinstance_id: string;
    tileid: string | null;
    parenttile_id: string | null;
    provisionaledits?: unknown[];
    sortorder: number | null;
}
export interface StaticResource {
    resourceinstance: StaticResourceMetadata;
    tiles?: StaticTile[];
    metadata: {
        [key: string]: string;
    };
    __cache?: unknown;
    __scopes?: unknown;
    tiles_loaded?: boolean;
}
