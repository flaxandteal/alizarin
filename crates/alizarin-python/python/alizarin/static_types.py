"""
Static type definitions matching TypeScript static-types.ts

These classes represent the core Arches data structures with pervasive type hints.
"""

from __future__ import annotations

import contextvars
import json
from typing import Any, Dict, List, Optional, Type, TypeVar, Union
from dataclasses import dataclass, field

from .alizarin import apply_mutations_create, canonical_static, construct_static, get_current_language, summary_to_metadata


# =============================================================================
# Translatable String
# =============================================================================

@dataclass
class StaticTranslatableString:
    """
    Translatable string with language-keyed values.

    Matches TypeScript/Rust StaticTranslatableString.
    Can be constructed from a string (uses 'en' as default language)
    or a dict of language -> value mappings.
    """
    _value: Dict[str, str] = field(default_factory=dict)

    def __init__(self, value: Union[str, Dict[str, str], StaticTranslatableString] = "") -> None:
        if isinstance(value, str):
            self._value = {"en": value}
        elif isinstance(value, StaticTranslatableString):
            self._value = dict(value._value)
        elif isinstance(value, dict):
            self._value = value
        else:
            self._value = {"en": str(value)}

    def __str__(self) -> str:
        return self.get()

    def __getitem__(self, key: str) -> str:
        return self._value.get(key, "")

    def get(self, lang: Optional[str] = None) -> str:
        """The text in `lang` (by default the current language), else
        English's, else the lowest language code's, else empty: core's order,
        as the TS wrapper's."""
        lang = lang or get_current_language()
        if lang in self._value:
            return self._value[lang]
        if "en" in self._value:
            return self._value["en"]
        return self._value[min(self._value)] if self._value else ""

    def set(self, text: str, lang: Optional[str] = None) -> None:
        """Set the text in `lang` (by default the current language), keeping
        the other languages'."""
        self._value[lang or get_current_language()] = text

    @property
    def languages(self) -> List[str]:
        """The languages this has text in."""
        return list(self._value)

    def to_json(self) -> Dict[str, str]:
        return self._value

    @classmethod
    def from_json(cls, data: Union[str, Dict[str, str]]) -> StaticTranslatableString:
        return cls(data)


# =============================================================================
# Node Types
# =============================================================================

@dataclass
class StaticNode:
    """
    Represents a node in an Arches graph model.

    Matches TypeScript/Rust StaticNode with all fields properly typed.
    """
    nodeid: str
    name: str
    datatype: str
    nodegroup_id: Optional[str]
    alias: Optional[str]
    graph_id: str
    is_collector: bool
    isrequired: bool
    exportable: bool
    sortorder: Optional[int] = None
    config: Dict[str, Any] = field(default_factory=dict)
    parentproperty: Optional[str] = None
    ontologyclass: Optional[str] = None
    description: Optional[str] = None
    fieldname: Optional[str] = None
    hascustomalias: bool = False
    issearchable: bool = False
    istopnode: bool = False
    sourcebranchpublication_id: Optional[str] = None
    source_identifier_id: Optional[str] = None
    is_immutable: Optional[bool] = None

    def to_dict(self) -> Dict[str, Any]:
        """Convert to dictionary for serialization."""
        return {
            "nodeid": self.nodeid,
            "name": self.name,
            "datatype": self.datatype,
            "nodegroup_id": self.nodegroup_id,
            "alias": self.alias,
            "graph_id": self.graph_id,
            "is_collector": self.is_collector,
            "isrequired": self.isrequired,
            "exportable": self.exportable,
            "sortorder": self.sortorder,
            "config": self.config,
            "parentproperty": self.parentproperty,
            "ontologyclass": self.ontologyclass,
            "description": self.description,
            "fieldname": self.fieldname,
            "hascustomalias": self.hascustomalias,
            "issearchable": self.issearchable,
            "istopnode": self.istopnode,
            "sourcebranchpublication_id": self.sourcebranchpublication_id,
            "source_identifier_id": self.source_identifier_id,
            "is_immutable": self.is_immutable,
        }

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticNode:
        """Create from dictionary."""
        return cls(
            nodeid=data["nodeid"],
            name=data.get("name", ""),
            datatype=data.get("datatype", ""),
            nodegroup_id=data.get("nodegroup_id"),
            alias=data.get("alias"),
            graph_id=data.get("graph_id", ""),
            is_collector=data.get("is_collector", False),
            isrequired=data.get("isrequired", False),
            exportable=data.get("exportable", False),
            sortorder=data.get("sortorder"),
            # Arches writes null for an unconfigured node; core reads it as {}.
            config=data.get("config") or {},
            parentproperty=data.get("parentproperty"),
            ontologyclass=data.get("ontologyclass"),
            description=data.get("description"),
            fieldname=data.get("fieldname"),
            hascustomalias=data.get("hascustomalias", False),
            issearchable=data.get("issearchable", False),
            istopnode=data.get("istopnode", False),
            sourcebranchpublication_id=data.get("sourcebranchpublication_id"),
            source_identifier_id=data.get("source_identifier_id"),
            is_immutable=data.get("is_immutable"),
        )


@dataclass
class StaticEdge:
    """
    Represents an edge between nodes in an Arches graph.

    Matches TypeScript/Rust StaticEdge.
    """
    edgeid: str
    domainnode_id: str
    rangenode_id: str
    graph_id: str
    name: Optional[str] = None
    ontologyproperty: Optional[str] = None
    description: Optional[str] = None
    source_identifier_id: Optional[str] = None

    def to_dict(self) -> Dict[str, Any]:
        return {
            "edgeid": self.edgeid,
            "domainnode_id": self.domainnode_id,
            "rangenode_id": self.rangenode_id,
            "graph_id": self.graph_id,
            "name": self.name,
            "ontologyproperty": self.ontologyproperty,
            "description": self.description,
            "source_identifier_id": self.source_identifier_id,
        }

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticEdge:
        return cls(
            edgeid=data["edgeid"],
            domainnode_id=data["domainnode_id"],
            rangenode_id=data["rangenode_id"],
            graph_id=data["graph_id"],
            name=data.get("name"),
            ontologyproperty=data.get("ontologyproperty"),
            description=data.get("description"),
            source_identifier_id=data.get("source_identifier_id"),
        )


@dataclass
class StaticNodegroup:
    """
    Represents a nodegroup in an Arches graph.

    Matches TypeScript/Rust StaticNodegroup.
    """
    nodegroupid: str
    cardinality: Optional[str] = None
    parentnodegroup_id: Optional[str] = None
    legacygroupid: Optional[str] = None
    grouping_node_id: Optional[str] = None
    # The branch graph a graft came from, on a graft root's nodegroup only.
    sourcebranch_graph_id: Optional[str] = None

    def to_dict(self) -> Dict[str, Any]:
        return {
            "nodegroupid": self.nodegroupid,
            "cardinality": self.cardinality,
            "parentnodegroup_id": self.parentnodegroup_id,
            "legacygroupid": self.legacygroupid,
            "grouping_node_id": self.grouping_node_id,
            "sourcebranch_graph_id": self.sourcebranch_graph_id,
        }

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticNodegroup:
        return cls(
            nodegroupid=data["nodegroupid"],
            cardinality=data.get("cardinality"),
            parentnodegroup_id=data.get("parentnodegroup_id"),
            legacygroupid=data.get("legacygroupid"),
            grouping_node_id=data.get("grouping_node_id"),
            sourcebranch_graph_id=data.get("sourcebranch_graph_id"),
        )


@dataclass
class StaticConstraint:
    """
    Represents a constraint on a card.

    Matches TypeScript/Rust StaticConstraint.
    """
    constraintid: str
    card_id: str
    uniquetoallinstances: bool = False
    nodes: List[str] = field(default_factory=list)

    def to_dict(self) -> Dict[str, Any]:
        return {
            "constraintid": self.constraintid,
            "card_id": self.card_id,
            "uniquetoallinstances": self.uniquetoallinstances,
            "nodes": self.nodes,
        }

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticConstraint:
        """From Arches' JSON, as core reads it."""
        return cls(**canonical_static("constraint", data))


@dataclass
class StaticCard:
    """
    Represents a card in an Arches graph.

    Matches TypeScript/Rust StaticCard.
    """
    cardid: str
    nodegroup_id: str
    graph_id: str
    active: bool
    component_id: str
    name: Union[str, Dict[str, str]]
    visible: bool
    is_editable: Optional[bool] = None
    config: Optional[Dict[str, Any]] = None
    constraints: List[StaticConstraint] = field(default_factory=list)
    cssclass: Optional[str] = None
    description: Optional[Union[str, Dict[str, str]]] = None
    helpenabled: bool = False
    helptext: Dict[str, str] = field(default_factory=dict)
    helptitle: Dict[str, str] = field(default_factory=dict)
    instructions: Dict[str, str] = field(default_factory=dict)
    sortorder: Optional[int] = None
    source_identifier_id: Optional[str] = None

    def to_dict(self) -> Dict[str, Any]:
        return {
            "cardid": self.cardid,
            "nodegroup_id": self.nodegroup_id,
            "graph_id": self.graph_id,
            "active": self.active,
            "component_id": self.component_id,
            "name": self.name,
            "visible": self.visible,
            "is_editable": self.is_editable,
            "config": self.config,
            "constraints": [c.to_dict() if isinstance(c, StaticConstraint) else c for c in self.constraints],
            "cssclass": self.cssclass,
            "description": self.description,
            "helpenabled": self.helpenabled,
            "helptext": self.helptext,
            "helptitle": self.helptitle,
            "instructions": self.instructions,
            "sortorder": self.sortorder,
            "source_identifier_id": self.source_identifier_id,
        }

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticCard:
        return cls(
            cardid=data["cardid"],
            nodegroup_id=data["nodegroup_id"],
            graph_id=data["graph_id"],
            active=data.get("active", True),
            component_id=data.get("component_id", ""),
            name=data.get("name", ""),
            visible=data.get("visible", True),
            is_editable=data.get("is_editable"),
            config=data.get("config"),
            constraints=data.get("constraints", []),
            cssclass=data.get("cssclass"),
            description=data.get("description"),
            helpenabled=data.get("helpenabled", False),
            helptext=data.get("helptext", {}),
            helptitle=data.get("helptitle", {}),
            instructions=data.get("instructions", {}),
            sortorder=data.get("sortorder"),
            source_identifier_id=data.get("source_identifier_id"),
        )


# =============================================================================
# Tile Types
# =============================================================================

@dataclass
class StaticTile:
    """
    Represents a tile (data container) for a nodegroup.

    Matches TypeScript/Rust StaticTile.
    """
    tileid: Optional[str]
    nodegroup_id: str
    resourceinstance_id: str
    data: Dict[str, Any]
    parenttile_id: Optional[str] = None
    sortorder: Optional[int] = None
    provisionaledits: Optional[Dict[str, Any]] = None

    def to_dict(self) -> Dict[str, Any]:
        return {
            "tileid": self.tileid,
            "nodegroup_id": self.nodegroup_id,
            "resourceinstance_id": self.resourceinstance_id,
            "data": self.data,
            "parenttile_id": self.parenttile_id,
            "sortorder": self.sortorder,
            "provisionaledits": self.provisionaledits,
        }

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticTile:
        return cls(
            tileid=data.get("tileid"),
            nodegroup_id=data["nodegroup_id"],
            resourceinstance_id=data["resourceinstance_id"],
            data=data.get("data", {}),
            parenttile_id=data.get("parenttile_id"),
            sortorder=data.get("sortorder"),
            provisionaledits=data.get("provisionaledits"),
        )


# =============================================================================
# Publication Types
# =============================================================================

@dataclass
class StaticPublication:
    """
    Represents a publication record for a graph.

    Matches TypeScript/Rust StaticPublication.
    """
    publicationid: str
    graph_id: str
    notes: Optional[str] = None
    published_time: Optional[str] = None
    # Core keeps a graph's publication as raw JSON, so any other keys
    # (user_id, most_recent_edit_id, ...) are kept for StaticGraph to write back.
    extra: Dict[str, Any] = field(default_factory=dict)

    def to_dict(self) -> Dict[str, Any]:
        return self.as_raw()

    def as_raw(self) -> Dict[str, Any]:
        """The publication as read, which is what a graph keeps."""
        return {
            **self.extra,
            "publicationid": self.publicationid,
            "graph_id": self.graph_id,
            "notes": self.notes,
            "published_time": self.published_time,
        }

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticPublication:
        known = ("publicationid", "graph_id", "notes", "published_time")
        return cls(
            publicationid=data["publicationid"],
            graph_id=data["graph_id"],
            notes=data.get("notes"),
            published_time=data.get("published_time"),
            extra={k: v for k, v in data.items() if k not in known},
        )


# =============================================================================
# Graph Meta Types
# =============================================================================

@dataclass
class StaticGraphMeta:
    """
    Lightweight metadata for a graph (without full structure).

    Matches TypeScript/Rust StaticGraphMeta.
    """
    graphid: str
    name: Optional[Union[str, Dict[str, str], StaticTranslatableString]]
    slug: Optional[str] = None
    iconclass: Optional[str] = None
    isresource: Optional[bool] = True
    relatable_resource_model_ids: List[str] = field(default_factory=list)
    # One id is written as a string, several as a list, as core writes them.
    ontology_id: Optional[Union[str, List[str]]] = None
    author: Optional[str] = None
    # How many of each the graph has.
    cards: Optional[int] = None
    cards_x_nodes_x_widgets: Optional[int] = None
    edges: Optional[int] = None
    nodegroups: Optional[int] = None
    nodes: Optional[int] = None
    color: Optional[str] = None
    description: Optional[Union[str, Dict[str, str], StaticTranslatableString]] = None
    is_editable: Optional[bool] = None
    jsonldcontext: Optional[Any] = None
    publication: Optional[Dict[str, Optional[str]]] = None
    resource_2_resource_constraints: Optional[List[Any]] = None
    root: Optional[StaticNode] = None
    subtitle: Optional[Union[str, Dict[str, str], StaticTranslatableString]] = None
    version: Optional[str] = None
    # Arches' other graph fields, kept as they came (core's `extra_fields`).
    extra: Dict[str, Any] = field(default_factory=dict)

    _FIELDS = (
        "graphid", "name", "slug", "iconclass", "isresource", "relatable_resource_model_ids",
        "ontology_id", "author", "cards", "cards_x_nodes_x_widgets", "edges", "nodegroups", "nodes",
        "color", "description", "is_editable", "jsonldcontext", "publication",
        "resource_2_resource_constraints", "root", "subtitle", "version",
    )

    def to_dict(self) -> Dict[str, Any]:
        """Core's JSON for this meta: every field, Arches' others beside them."""
        raw: Dict[str, Any] = {**self.extra}
        for name in self._FIELDS:
            value = getattr(self, name)
            if isinstance(value, StaticTranslatableString):
                value = value.to_json()
            elif isinstance(value, StaticNode):
                value = value.to_dict()
            raw[name] = value
        return canonical_static("graph_meta", raw)

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticGraphMeta:
        """From Arches' JSON (a graph list's entry, or a graph), as core reads
        it: a graph's lists read as their counts."""
        data = canonical_static("graph_meta", data)
        known = {name: data[name] for name in cls._FIELDS if name in data}
        if known.get("root") is not None:
            known["root"] = StaticNode.from_dict(known["root"])
        return cls(**known, extra={k: v for k, v in data.items() if k not in cls._FIELDS})


# =============================================================================
# Graph Types
# =============================================================================

@dataclass
class StaticFunctionsXGraphs:
    """
    Represents function-graph relationships.

    Matches TypeScript/Rust StaticFunctionsXGraphs.
    """
    function_id: str
    graph_id: str
    config: Dict[str, Any] = field(default_factory=dict)
    id: Optional[str] = None

    def to_dict(self) -> Dict[str, Any]:
        return {
            "id": self.id,
            "function_id": self.function_id,
            "graph_id": self.graph_id,
            "config": self.config,
        }

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticFunctionsXGraphs:
        return cls(
            function_id=data["function_id"],
            graph_id=data["graph_id"],
            config=data.get("config") or {},
            id=data.get("id"),
        )


@dataclass
class StaticCardsXNodesXWidgets:
    """
    Represents card-node-widget relationships.

    Matches TypeScript/Rust StaticCardsXNodesXWidgets.
    """
    card_id: str
    node_id: str
    widget_id: str
    config: Dict[str, Any] = field(default_factory=dict)
    label: Optional[Union[str, Dict[str, str]]] = None
    sortorder: Optional[int] = None
    visible: bool = True
    id: Optional[str] = None
    source_identifier_id: Optional[str] = None

    def to_dict(self) -> Dict[str, Any]:
        return {
            "id": self.id,
            "card_id": self.card_id,
            "node_id": self.node_id,
            "widget_id": self.widget_id,
            "config": self.config,
            "label": self.label,
            "sortorder": self.sortorder,
            "visible": self.visible,
            "source_identifier_id": self.source_identifier_id,
        }

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticCardsXNodesXWidgets:
        return cls(
            card_id=data["card_id"],
            node_id=data["node_id"],
            widget_id=data["widget_id"],
            config=data.get("config") or {},
            label=data.get("label"),
            sortorder=data.get("sortorder"),
            visible=data.get("visible", True),
            id=data.get("id"),
            source_identifier_id=data.get("source_identifier_id"),
        )


@dataclass
class StaticGraph:
    """
    Represents a complete Arches resource model graph.

    Matches TypeScript/Rust StaticGraph.
    """
    graphid: str
    name: Union[str, Dict[str, str]]
    nodes: List[StaticNode]
    edges: List[StaticEdge]
    nodegroups: List[StaticNodegroup]
    root: StaticNode
    cards: Optional[List[StaticCard]] = None
    cards_x_nodes_x_widgets: Optional[List[StaticCardsXNodesXWidgets]] = None
    functions_x_graphs: List[StaticFunctionsXGraphs] = field(default_factory=list)
    author: Optional[str] = None
    color: Optional[str] = None
    description: Optional[Union[str, Dict[str, str], StaticTranslatableString]] = None
    subtitle: Optional[Union[str, Dict[str, str], StaticTranslatableString]] = None
    iconclass: Optional[str] = None
    isresource: bool = True
    ontology_id: Optional[str] = None
    config: Dict[str, Any] = field(default_factory=dict)
    deploymentdate: Optional[str] = None
    deploymentfile: Optional[str] = None
    is_editable: Optional[bool] = None
    jsonldcontext: Optional[Union[str, Dict[str, Any]]] = None
    publication: Optional[StaticPublication] = None
    relatable_resource_model_ids: List[str] = field(default_factory=list)
    resource_2_resource_constraints: Optional[List[Any]] = None
    slug: Optional[str] = None
    template_id: Optional[str] = None
    version: Optional[str] = None
    # Core's fields it omits when absent (_OPTIONAL_GRAPH_FIELDS): None is absent.
    source_identifier_id: Optional[str] = None
    is_active: Optional[bool] = None
    has_unpublished_changes: Optional[bool] = None
    is_copy_immutable: Optional[bool] = None
    resource_instance_lifecycle: Optional[Any] = None
    spatial_views: Optional[Any] = None
    group_permissions: Optional[Any] = None
    user_permissions: Optional[Any] = None
    # Graph fields this class doesn't model, kept as they came so that a
    # graph round-trips whole (from_dict -> to_dict).
    extra: Dict[str, Any] = field(default_factory=dict)

    # Internal caches
    _node_map: Optional[Dict[str, StaticNode]] = field(default=None, repr=False)
    _alias_map: Optional[Dict[str, StaticNode]] = field(default=None, repr=False)
    _edge_map: Optional[Dict[str, List[StaticEdge]]] = field(default=None, repr=False)
    _nodegroup_map: Optional[Dict[str, StaticNodegroup]] = field(default=None, repr=False)

    def build_indices(self) -> None:
        """Build lookup indices for fast access."""
        self._node_map = {node.nodeid: node for node in self.nodes}
        self._alias_map = {node.alias: node for node in self.nodes if node.alias}
        self._edge_map = {}
        for edge in self.edges:
            if edge.domainnode_id not in self._edge_map:
                self._edge_map[edge.domainnode_id] = []
            self._edge_map[edge.domainnode_id].append(edge)
        self._nodegroup_map = {ng.nodegroupid: ng for ng in self.nodegroups}

    def get_node(self, node_id: str) -> Optional[StaticNode]:
        """Get node by ID."""
        if self._node_map is None:
            self.build_indices()
        return self._node_map.get(node_id) if self._node_map else None

    def get_node_by_alias(self, alias: str) -> Optional[StaticNode]:
        """Get node by alias."""
        if self._alias_map is None:
            self.build_indices()
        return self._alias_map.get(alias) if self._alias_map else None

    def get_child_edges(self, node_id: str) -> List[StaticEdge]:
        """Get edges from a node to its children."""
        if self._edge_map is None:
            self.build_indices()
        return self._edge_map.get(node_id, []) if self._edge_map else []

    def get_nodegroup(self, nodegroup_id: str) -> Optional[StaticNodegroup]:
        """Get nodegroup by ID."""
        if self._nodegroup_map is None:
            self.build_indices()
        return self._nodegroup_map.get(nodegroup_id) if self._nodegroup_map else None

    @property
    def meta(self) -> StaticGraphMeta:
        """The graph's metadata, as core reads a graph as a StaticGraphMeta:
        counts for its lists, its other fields kept. Built from the graph's
        fields, without a trip through core."""
        known = set(StaticGraphMeta._FIELDS)
        return StaticGraphMeta(
            graphid=self.graphid,
            name=self.name,
            slug=self.slug,
            iconclass=self.iconclass,
            isresource=self.isresource,
            relatable_resource_model_ids=self.relatable_resource_model_ids,
            ontology_id=self.ontology_id,
            author=self.author,
            cards=None if self.cards is None else len(self.cards),
            cards_x_nodes_x_widgets=(
                None if self.cards_x_nodes_x_widgets is None else len(self.cards_x_nodes_x_widgets)
            ),
            edges=len(self.edges),
            nodegroups=len(self.nodegroups),
            nodes=len(self.nodes),
            color=self.color,
            description=self.description,
            is_editable=self.is_editable,
            jsonldcontext=self.jsonldcontext,
            publication=self.publication.as_raw() if self.publication else None,
            resource_2_resource_constraints=self.resource_2_resource_constraints,
            root=self.root,
            subtitle=self.subtitle,
            version=self.version,
            extra={
                **{k: v for k, v in self.extra.items() if k not in known},
                **self._optional_fields(),
                "config": self.config,
                "deploymentdate": self.deploymentdate,
                "deploymentfile": self.deploymentfile,
                "functions_x_graphs": [f.to_dict() for f in self.functions_x_graphs],
                "template_id": self.template_id,
            },
        )

    def _optional_fields(self) -> Dict[str, Any]:
        """The fields core omits when absent, those that are set."""
        values = {name: getattr(self, name) for name in _OPTIONAL_GRAPH_FIELDS}
        return {name: value for name, value in values.items() if value is not None}

    def to_dict(self) -> Dict[str, Any]:
        """Export graph as dict: every field, so it round-trips whole."""
        def translatable(value: Any) -> Any:
            return value.to_json() if isinstance(value, StaticTranslatableString) else value

        return {
            **self.extra,
            **self._optional_fields(),
            "graphid": self.graphid,
            "name": translatable(self.name),
            "nodes": [n.to_dict() for n in self.nodes],
            "edges": [e.to_dict() for e in self.edges],
            "nodegroups": [ng.to_dict() for ng in self.nodegroups],
            "root": self.root.to_dict(),
            "cards": [c.to_dict() for c in self.cards] if self.cards is not None else None,
            "cards_x_nodes_x_widgets": (
                [w.to_dict() for w in self.cards_x_nodes_x_widgets]
                if self.cards_x_nodes_x_widgets is not None else None
            ),
            "functions_x_graphs": [f.to_dict() for f in self.functions_x_graphs],
            "author": self.author,
            "color": self.color,
            "description": translatable(self.description),
            "subtitle": translatable(self.subtitle),
            "iconclass": self.iconclass,
            "isresource": self.isresource,
            "ontology_id": self.ontology_id,
            "config": self.config,
            "deploymentdate": self.deploymentdate,
            "deploymentfile": self.deploymentfile,
            "is_editable": self.is_editable,
            "jsonldcontext": self.jsonldcontext,
            "publication": self.publication.as_raw() if self.publication else None,
            "relatable_resource_model_ids": self.relatable_resource_model_ids,
            "resource_2_resource_constraints": self.resource_2_resource_constraints,
            "slug": self.slug,
            "template_id": self.template_id,
            "version": self.version,
        }

    @classmethod
    def from_json(cls, json_str: str) -> StaticGraph:
        """
        Create a StaticGraph from JSON string.

        Handles both direct graph objects and wrapped format: {"graph": [...]}
        """
        data = json.loads(json_str)

        # Handle wrapped format
        if isinstance(data, dict) and "graph" in data:
            data = data["graph"][0]

        return cls.from_dict(data)

    @classmethod
    def new(
        cls,
        name: str,
        root_alias: str,
        is_resource: bool,
        *,
        root_ontology_class: Optional[Union[str, List[str]]] = None,
        graph_id: Optional[str] = None,
        author: Optional[str] = None,
        description: Optional[str] = None,
        ontology_id: Optional[Union[str, List[str]]] = None,
        published: bool = True,
    ) -> StaticGraph:
        """
        A new graph with only its root node, built by core (its CreateGraph
        mutation), as JS's ``Graph.new``: add to it with a GraphMutator. Its
        id is made from its name unless ``graph_id`` is given; a branch's root
        is a collector. Published (stamped with a publication) unless
        ``published`` is False.
        """
        params: Dict[str, Any] = {
            "name": name,
            "is_resource": is_resource,
            "root_alias": root_alias,
            "root_ontology_class": root_ontology_class,
            "ontology_id": ontology_id,
        }
        for key, value in (("graph_id", graph_id), ("author", author), ("description", description)):
            if value is not None:
                params[key] = value
        request = {
            "mutations": [{"CreateGraph": params}],
            "options": {"skip_publication": not published},
        }
        return cls.from_json(apply_mutations_create(json.dumps(request), None))

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticGraph:
        """Create a StaticGraph from dictionary."""
        nodes = [StaticNode.from_dict(n) for n in data.get("nodes", [])]
        edges = [StaticEdge.from_dict(e) for e in data.get("edges", [])]
        nodegroups = [StaticNodegroup.from_dict(ng) for ng in data.get("nodegroups", [])]

        root_data = data.get("root")
        if root_data:
            root = StaticNode.from_dict(root_data)
        elif nodes:
            # Fall back to finding the top node
            root = next((n for n in nodes if n.istopnode), nodes[0])
        else:
            raise ValueError("Graph must have a root node")

        cards = None
        if data.get("cards") is not None:
            cards = [StaticCard.from_dict(c) for c in data["cards"]]

        widgets = None
        if data.get("cards_x_nodes_x_widgets") is not None:
            widgets = [
                StaticCardsXNodesXWidgets.from_dict(w) for w in data["cards_x_nodes_x_widgets"]
            ]

        publication = None
        if "publication" in data and data["publication"]:
            publication = StaticPublication.from_dict(data["publication"])

        graph = cls(
            graphid=data["graphid"],
            name=data.get("name", ""),
            nodes=nodes,
            edges=edges,
            nodegroups=nodegroups,
            root=root,
            cards=cards,
            cards_x_nodes_x_widgets=widgets,
            functions_x_graphs=[
                StaticFunctionsXGraphs.from_dict(f) for f in data.get("functions_x_graphs") or []
            ],
            author=data.get("author"),
            color=data.get("color"),
            description=data.get("description"),
            subtitle=data.get("subtitle"),
            iconclass=data.get("iconclass"),
            isresource=data.get("isresource", True),
            ontology_id=data.get("ontology_id"),
            config=data.get("config", {}),
            deploymentdate=data.get("deploymentdate"),
            deploymentfile=data.get("deploymentfile"),
            is_editable=data.get("is_editable"),
            jsonldcontext=data.get("jsonldcontext"),
            publication=publication,
            relatable_resource_model_ids=data.get("relatable_resource_model_ids") or [],
            resource_2_resource_constraints=data.get("resource_2_resource_constraints"),
            slug=data.get("slug"),
            template_id=data.get("template_id"),
            version=data.get("version"),
            **{name: data.get(name) for name in _OPTIONAL_GRAPH_FIELDS},
            extra={k: v for k, v in data.items() if k not in _MODELLED_GRAPH_FIELDS},
        )
        graph.build_indices()
        return graph


# Core's StaticGraph fields that it leaves out when absent (skip_serializing_if).
_OPTIONAL_GRAPH_FIELDS = (
    "source_identifier_id", "is_active", "has_unpublished_changes",
    "is_copy_immutable", "resource_instance_lifecycle", "spatial_views",
    "group_permissions", "user_permissions",
)

# The StaticGraph fields from_dict reads into attributes; any other key is kept
# in `extra`.
_MODELLED_GRAPH_FIELDS = frozenset({
    "graphid", "name", "nodes", "edges", "nodegroups", "root", "cards",
    "cards_x_nodes_x_widgets", "functions_x_graphs", "author", "color",
    "description", "subtitle", "iconclass", "isresource", "ontology_id",
    "config", "deploymentdate", "deploymentfile", "is_editable",
    "jsonldcontext", "publication", "relatable_resource_model_ids",
    "resource_2_resource_constraints", "slug", "template_id", "version",
    *_OPTIONAL_GRAPH_FIELDS,
})


# =============================================================================
# Resource Types
# =============================================================================

def resolve_language(held: List[str], language: Optional[str] = None) -> Optional[str]:
    """The language a read in `language` gives among `held`: `language` if
    held, else the current language if held, else "en", else the lowest code
    held; None if none is. A blank language is none. As core's descriptors
    resolve it, and the TS wrapper's."""

    def find(lang: Optional[str]) -> Optional[str]:
        lang = (lang or "").strip()
        return lang if lang and lang in held else None

    return find(language) or find(get_current_language()) or find("en") or (min(held) if held else None)


class DescriptorString(str):
    """
    A descriptor (a name, description or map popup): a str in one language,
    chosen when made (see `resolve_language`), holding every language's text.

    Matches TypeScript's DescriptorString.
    """

    language: str
    _by_language: Dict[str, str]

    def __new__(cls, by_language: Dict[str, str], language: Optional[str] = None) -> DescriptorString:
        chosen = resolve_language(list(by_language), language) or ""
        instance = str.__new__(cls, by_language.get(chosen, ""))
        instance.language = chosen
        instance._by_language = dict(by_language)
        return instance

    def get(self, language: Optional[str] = None) -> str:
        """The text in `language`, falling back as `resolve_language` does;
        "" if none."""
        chosen = resolve_language(list(self._by_language), language)
        return "" if chosen is None else self._by_language[chosen]

    @property
    def languages(self) -> List[str]:
        """The languages this has text in."""
        return sorted(self._by_language)

    @property
    def translations(self) -> Dict[str, str]:
        """Every language's text."""
        return dict(self._by_language)


_DESCRIPTOR_FIELDS = ("name", "map_popup", "description")


@dataclass
class StaticResourceDescriptors:
    """
    Resource descriptors for display purposes: name, map popup and
    description by language, as Arches keeps them, and alizarin's slug and
    representative point, which have none.

    Matches TypeScript's ResourceDescriptors and Rust's
    StaticResourceDescriptors. `name`, `map_popup` and `description` read as
    `DescriptorString`s in the current language.
    """
    # Language code -> {"name": ..., "map_popup": ..., "description": ...}
    by_language: Dict[str, Dict[str, str]] = field(default_factory=dict)
    slug: Optional[str] = None
    # Representative display point, a geojson Point as a string (core's).
    point: Optional[str] = None

    def to_dict(self) -> Dict[str, Any]:
        """Core's JSON: by language, with the slug and point beside; each
        descriptor left out when unset, as core does."""
        data: Dict[str, Any] = {
            language: {key: value for key, value in entry.items() if value is not None}
            for language, entry in self.by_language.items()
        }
        for key, value in (("slug", self.slug), ("point", self.point)):
            if value is not None:
                data[key] = value
        return data

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticResourceDescriptors:
        """Arches' per-language form, or alizarin's former flat one (as "en"),
        read by core."""
        return cls(
            by_language={key: dict(value) for key, value in data.items() if isinstance(value, dict)},
            slug=data.get("slug"),
            point=data.get("point"),
        )

    @classmethod
    def empty(cls) -> StaticResourceDescriptors:
        """No descriptors."""
        return cls()

    def is_empty(self) -> bool:
        """Whether every descriptor is absent, as core reads it (an empty
        string is a descriptor)."""
        return (
            all(entry.get(key) is None for entry in self.by_language.values() for key in _DESCRIPTOR_FIELDS)
            and self.slug is None
            and self.point is None
        )

    @property
    def languages(self) -> List[str]:
        """The languages these hold descriptors in."""
        return sorted(self.by_language)

    def get(self, field_name: str, language: Optional[str] = None) -> Optional[DescriptorString]:
        """A descriptor ("name", "map_popup" or "description") in `language`,
        falling back as `resolve_language` does among the languages that have
        it; None if none has."""
        texts = {
            lang: entry[field_name]
            for lang, entry in self.by_language.items()
            if isinstance(entry.get(field_name), str)
        }
        return DescriptorString(texts, language) if texts else None

    def set(self, field_name: str, value: Union[str, Dict[str, str], None]) -> None:
        """Set a descriptor: a str in the current language, keeping the
        others'; every language's text (a DescriptorString or a dict),
        replacing them; None removes it in every one."""
        if field_name not in _DESCRIPTOR_FIELDS:
            raise KeyError(f"'{field_name}' is not a per-language descriptor")
        if isinstance(value, DescriptorString):
            texts: Dict[str, str] = value.translations
        elif isinstance(value, str):
            texts = {get_current_language(): value}
        else:
            texts = dict(value or {})
        if not isinstance(value, str) or isinstance(value, DescriptorString):
            for entry in self.by_language.values():
                entry.pop(field_name, None)
        for language, text in texts.items():
            self.by_language.setdefault(language, {})[field_name] = text

    @property
    def name(self) -> Optional[DescriptorString]:
        return self.get("name")

    @name.setter
    def name(self, value: Union[str, Dict[str, str], None]) -> None:
        self.set("name", value)

    @property
    def map_popup(self) -> Optional[DescriptorString]:
        return self.get("map_popup")

    @map_popup.setter
    def map_popup(self, value: Union[str, Dict[str, str], None]) -> None:
        self.set("map_popup", value)

    @property
    def description(self) -> Optional[DescriptorString]:
        return self.get("description")

    @description.setter
    def description(self, value: Union[str, Dict[str, str], None]) -> None:
        self.set("description", value)


@dataclass
class StaticResourceMetadata:
    """
    Resource instance metadata.

    Matches TypeScript/Rust StaticResourceMetadata.
    """
    descriptors: StaticResourceDescriptors
    graph_id: str
    name: str
    resourceinstanceid: str
    publication_id: Optional[str] = None
    principaluser_id: Optional[int] = None
    legacyid: Optional[str] = None
    graph_publication_id: Optional[str] = None
    createdtime: Optional[str] = None
    lastmodified: Optional[str] = None
    # Stored lifecycle state; None means the lifecycle's initial state.
    resource_instance_lifecycle_state_id: Optional[str] = None
    # Distinct states composed layers disagreed on; non-empty means Conflict.
    lifecycle_state_conflict: List[str] = field(default_factory=list)

    def to_dict(self) -> Dict[str, Any]:
        """Core's JSON for this metadata (fields core leaves out when empty are
        left out)."""
        return canonical_static("resource_metadata", {
            "descriptors": self.descriptors.to_dict() if self.descriptors else {},
            "graph_id": self.graph_id,
            "name": self.name,
            "resourceinstanceid": self.resourceinstanceid,
            "publication_id": self.publication_id,
            "principaluser_id": self.principaluser_id,
            "legacyid": self.legacyid,
            "graph_publication_id": self.graph_publication_id,
            "createdtime": self.createdtime,
            "lastmodified": self.lastmodified,
            "resource_instance_lifecycle_state_id": self.resource_instance_lifecycle_state_id,
            "lifecycle_state_conflict": list(self.lifecycle_state_conflict),
        })

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticResourceMetadata:
        descriptors = None
        if "descriptors" in data and data["descriptors"]:
            descriptors = StaticResourceDescriptors.from_dict(data["descriptors"])
        return cls(
            descriptors=descriptors or StaticResourceDescriptors(),
            graph_id=data["graph_id"],
            name=data.get("name", ""),
            resourceinstanceid=data["resourceinstanceid"],
            publication_id=data.get("publication_id"),
            principaluser_id=data.get("principaluser_id"),
            legacyid=data.get("legacyid"),
            graph_publication_id=data.get("graph_publication_id"),
            createdtime=data.get("createdtime"),
            lastmodified=data.get("lastmodified"),
            resource_instance_lifecycle_state_id=data.get(
                "resource_instance_lifecycle_state_id", data.get("resource_instance_lifecycle_state")
            ),
            lifecycle_state_conflict=list(data.get("lifecycle_state_conflict") or []),
        )


@dataclass
class StaticResourceSummary:
    """
    Summary of a resource for list views.

    Matches TypeScript/Rust StaticResourceSummary.
    """
    resourceinstanceid: str
    graph_id: str
    name: str = ""
    descriptors: Optional[StaticResourceDescriptors] = None
    metadata: Dict[str, str] = field(default_factory=dict)
    createdtime: Optional[str] = None
    lastmodified: Optional[str] = None
    publication_id: Optional[str] = None
    principaluser_id: Optional[int] = None
    legacyid: Optional[str] = None
    graph_publication_id: Optional[str] = None
    # Stored lifecycle state; None means the lifecycle's initial state.
    resource_instance_lifecycle_state_id: Optional[str] = None
    # Distinct states composed layers disagreed on; non-empty means Conflict.
    lifecycle_state_conflict: List[str] = field(default_factory=list)

    def to_dict(self) -> Dict[str, Any]:
        """Core's JSON for this summary (fields core leaves out when empty are
        left out)."""
        return canonical_static("resource_summary", {
            "resourceinstanceid": self.resourceinstanceid,
            "graph_id": self.graph_id,
            "name": self.name,
            "descriptors": self.descriptors.to_dict() if self.descriptors else None,
            "metadata": self.metadata,
            "createdtime": self.createdtime,
            "lastmodified": self.lastmodified,
            "publication_id": self.publication_id,
            "principaluser_id": self.principaluser_id,
            "legacyid": self.legacyid,
            "graph_publication_id": self.graph_publication_id,
            "resource_instance_lifecycle_state_id": self.resource_instance_lifecycle_state_id,
            "lifecycle_state_conflict": list(self.lifecycle_state_conflict),
        })

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticResourceSummary:
        """From core's JSON for a summary (as `summaries_from_business_data_json`
        and a registry's `get_summary` give it), as core reads it."""
        data = canonical_static("resource_summary", data)
        descriptors = data.pop("descriptors", None)
        return cls(
            **data,
            descriptors=StaticResourceDescriptors.from_dict(descriptors) if descriptors is not None else None,
        )

    def to_metadata(self) -> StaticResourceMetadata:
        """The resource's metadata header, as core makes it from a summary."""
        return StaticResourceMetadata.from_dict(summary_to_metadata(self.to_dict()))


@dataclass
class StaticResourceReference:
    """
    Reference to a resource from another resource.

    Matches TypeScript/Rust StaticResourceReference.
    """
    id: str
    type: Optional[str]
    graphId: str
    typeName: Optional[str] = None
    title: Optional[str] = None
    descriptors: Optional[StaticResourceDescriptors] = None
    legacyid: Optional[str] = None
    meta: Optional[Dict[str, Any]] = None
    root: Optional[Dict[str, Any]] = None

    def to_dict(self) -> Dict[str, Any]:
        """Core's JSON, in its field order, every field written."""
        return {
            "id": self.id,
            "graphId": self.graphId,
            "type": self.type,
            "typeName": self.typeName,
            "title": self.title,
            "descriptors": self.descriptors.to_dict() if self.descriptors is not None else None,
            "legacyid": self.legacyid,
            "meta": self.meta,
            "root": self.root,
        }

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticResourceReference:
        descriptors = data.get("descriptors")
        return cls(
            id=data["id"],
            type=data.get("type"),
            graphId=data.get("graphId", ""),
            typeName=data.get("typeName"),
            title=data.get("title"),
            descriptors=StaticResourceDescriptors.from_dict(descriptors) if descriptors is not None else None,
            legacyid=data.get("legacyid"),
            meta=data.get("meta"),
            root=data.get("root"),
        )


@dataclass
class StaticResource:
    """
    Represents a complete resource instance.

    Matches TypeScript/Rust StaticResource.
    """
    resourceinstance: StaticResourceMetadata
    tiles: Optional[List[StaticTile]] = None
    metadata: Dict[str, str] = field(default_factory=dict)
    cache: Optional[Any] = None
    scopes: Optional[Any] = None
    tiles_loaded: Optional[bool] = None

    def get_tiles(self) -> List[StaticTile]:
        """Get tiles as list."""
        return self.tiles or []

    def to_dict(self) -> Dict[str, Any]:
        result: Dict[str, Any] = {
            "resourceinstance": self.resourceinstance.to_dict(),
            "metadata": self.metadata,
        }
        if self.tiles is not None:
            result["tiles"] = [t.to_dict() for t in self.tiles]
        if self.cache is not None:
            result["__cache"] = self.cache
        if self.scopes is not None:
            result["__scopes"] = self.scopes
        if self.tiles_loaded is not None:
            result["tiles_loaded"] = self.tiles_loaded
        return result

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticResource:
        # Parse tiles
        tiles = None
        if data.get("tiles") is not None:
            tiles = [StaticTile.from_dict(t) for t in data["tiles"]]

        # Parse resourceinstance metadata
        resourceinstance = StaticResourceMetadata.from_dict(data["resourceinstance"])

        return cls(
            resourceinstance=resourceinstance,
            tiles=tiles,
            metadata=data.get("metadata", {}),
            cache=data.get("__cache") or data.get("cache"),
            scopes=data.get("__scopes") or data.get("scopes"),
            tiles_loaded=data.get("tiles_loaded"),
        )


# =============================================================================
# Concept / Collection Types (RDM)
# =============================================================================

@dataclass
class StaticValue:
    """
    Represents a value in the reference data manager.

    Matches TypeScript StaticValue.
    """
    id: str
    value: str
    _concept: Optional[StaticConcept] = field(default=None, repr=False)
    _concept_id: Optional[str] = None

    def __str__(self) -> str:
        return self.value

    def to_dict(self) -> Dict[str, str]:
        return {"id": self.id, "value": self.value}

    @classmethod
    def create(
        cls,
        referent: Union[str, StaticConcept],
        value_type: str,
        value: str,
        language: str = "en"
    ) -> StaticValue:
        """Create a StaticValue with deterministic ID."""
        import uuid
        referent_id = referent.id if isinstance(referent, StaticConcept) else referent
        concept = referent if isinstance(referent, StaticConcept) else None
        # Generate deterministic UUID
        namespace = uuid.UUID("6ba7b810-9dad-11d1-80b4-00c04fd430c8")  # UUID namespace
        id_str = uuid.uuid5(namespace, f"value/{referent_id}/{value_type}/{value}/{language}")
        return cls(
            id=str(id_str),
            value=value,
            _concept=concept,
            _concept_id=concept.id if concept else None,
        )


@dataclass
class StaticConcept:
    """
    Represents a concept in the reference data manager.

    Matches TypeScript StaticConcept.
    """
    id: str
    prefLabels: Dict[str, StaticValue]
    source: Optional[str] = None
    sortOrder: Optional[int] = None
    children: Optional[List[StaticConcept]] = None
    # As core's SkosConcept and TypeScript's StaticConcept.
    altLabels: Dict[str, List[StaticValue]] = field(default_factory=dict)
    hiddenLabels: Dict[str, List[StaticValue]] = field(default_factory=dict)
    scopeNotes: Dict[str, List[StaticValue]] = field(default_factory=dict)
    # skos:definition, kept apart from scope notes, as SKOS keeps them.
    definitions: Dict[str, List[StaticValue]] = field(default_factory=dict)

    def get_pref_label(self, language: str = "en") -> Optional[StaticValue]:
        """Get preferred label for language."""
        return self.prefLabels.get(language) or next(iter(self.prefLabels.values()), None)

    def __str__(self) -> str:
        label = self.get_pref_label()
        return label.value if label else ""

    @classmethod
    def from_value(
        cls,
        concept_scheme: Optional[StaticConcept],
        value: Union[str, StaticValue, Dict[str, StaticValue]],
        children: Optional[List[Union[str, StaticValue, StaticConcept]]] = None,
        base_language: str = "en",
        source: Optional[str] = None,
        sort_order: Optional[int] = None
    ) -> StaticConcept:
        """Create a concept from a value."""
        import uuid

        if isinstance(value, str):
            pref_labels = {base_language: StaticValue(id="", value=value)}
            tmp_value = value
        elif isinstance(value, StaticValue):
            pref_labels = {base_language: value}
            tmp_value = value.value
        elif base_language in value:
            pref_labels = value
            tmp_value = value[base_language].value
        else:
            first = sorted(value.items())[0]
            pref_labels = value
            tmp_value = first[1].value

        # Generate concept ID
        namespace = uuid.UUID("6ba7b810-9dad-11d1-80b4-00c04fd430c8")
        scheme_id = concept_scheme.id if concept_scheme else "(none)"
        concept_id = str(uuid.uuid5(namespace, f"concept/{scheme_id}/{tmp_value}"))

        child_concepts = []
        if children:
            for child in children:
                if isinstance(child, StaticConcept):
                    child_concepts.append(child)
                else:
                    child_concepts.append(cls.from_value(concept_scheme, child, base_language=base_language))

        return cls(
            id=concept_id,
            prefLabels=pref_labels,
            source=source,
            sortOrder=sort_order,
            children=child_concepts if child_concepts else None,
        )


@dataclass
class StaticCollection:
    """
    Represents a collection of concepts.

    Matches TypeScript StaticCollection.
    """
    id: str
    prefLabels: Dict[str, StaticValue]
    concepts: Dict[str, StaticConcept]
    # As core's SkosCollection and TypeScript's StaticCollection.
    uri: Optional[str] = None
    altLabels: Dict[str, List[StaticValue]] = field(default_factory=dict)
    scopeNotes: Dict[str, StaticValue] = field(default_factory=dict)
    nodeType: str = "ConceptScheme"
    _all_concepts: Dict[str, StaticConcept] = field(default_factory=dict, repr=False)
    _values: Dict[str, StaticValue] = field(default_factory=dict, repr=False)
    _parents: Dict[str, str] = field(default_factory=dict, repr=False)

    def __post_init__(self) -> None:
        """Build value lookup cache."""
        self._all_concepts = {}
        self._values = {}
        self._parents = {}
        self._index_concepts(self.concepts.values())

    def _index_concepts(self, concepts: Any, parent_id: Optional[str] = None) -> None:
        """Recursively index concepts, their values and their parents."""
        for concept in concepts:
            self._all_concepts[concept.id] = concept
            if parent_id is not None:
                self._parents[concept.id] = parent_id
            for value in concept.prefLabels.values():
                self._values[value.id] = value
                value._concept = concept
                value._concept_id = concept.id
            if concept.children:
                self._index_concepts(concept.children, concept.id)

    def get_parent_id(self, concept_id: str) -> Optional[str]:
        """The concept's parent's id, or None at the top. As TypeScript's
        getParentId."""
        return self._parents.get(concept_id)

    def get_concept_value(self, value_id: str) -> Optional[StaticValue]:
        """Get a value by its ID."""
        return self._values.get(value_id)

    def get_concept_by_value(self, label: str) -> Optional[StaticConcept]:
        """Get a concept by its label value."""
        for value in self._values.values():
            if value.value == label:
                return value._concept
        return None

    def __str__(self) -> str:
        label = self.prefLabels.get("en") or next(iter(self.prefLabels.values()), None)
        return label.value if label else ""

    @classmethod
    def create(
        cls,
        name: Union[str, StaticValue, Dict[str, StaticValue]],
        concepts: Union[List[StaticConcept], Dict[str, StaticConcept]],
        collection_id: Optional[str] = None
    ) -> StaticCollection:
        """Create a collection."""
        import uuid

        # Convert concepts list to dict
        if isinstance(concepts, list):
            concepts_dict = {c.id: c for c in concepts}
        else:
            concepts_dict = concepts

        # Handle name
        if isinstance(name, str):
            name_value = StaticValue.create("", "prefLabel", name)
            pref_labels = {"en": name_value}
            name_for_id = name
        elif isinstance(name, StaticValue):
            pref_labels = {"en": name}
            name_for_id = name.value
        else:
            pref_labels = name
            name_for_id = next(iter(name.values())).value

        # Generate collection ID if not provided
        if not collection_id:
            namespace = uuid.UUID("6ba7b810-9dad-11d1-80b4-00c04fd430c8")
            collection_id = str(uuid.uuid5(namespace, f"collection/{name_for_id}"))

        return cls(
            id=collection_id,
            prefLabels=pref_labels,
            concepts=concepts_dict,
        )

    @classmethod
    def from_concept_scheme(
        cls,
        concept_scheme: StaticConcept,
        name: Optional[Union[str, StaticValue, Dict[str, StaticValue]]] = None,
        collection_id: Optional[str] = None
    ) -> StaticCollection:
        """Create a collection from a concept scheme."""
        collection_name = name if name else str(concept_scheme)
        children = concept_scheme.children or []
        return cls.create(
            name=collection_name,
            concepts=children,
            collection_id=collection_id,
        )


@dataclass
class StaticDomainValue:
    """
    Represents a domain value from node config.

    Matches TypeScript StaticDomainValue.
    """
    id: str
    selected: bool
    text: Dict[str, str]

    def __str__(self) -> str:
        return self.text.get("en", "") or next(iter(self.text.values()), "")

    def lang(self, language: str) -> Optional[str]:
        """Get value in specific language."""
        return self.text.get(language)

    def to_dict(self) -> Dict[str, Any]:
        return {
            "id": self.id,
            "selected": self.selected,
            "text": self.text,
        }

    @classmethod
    def from_dict(cls, data: Dict[str, Any]) -> StaticDomainValue:
        return cls(
            id=data["id"],
            selected=data.get("selected", False),
            text=data.get("text", {}),
        )


# =============================================================================
# One reading, one output. Each from_dict above reads a dict core has already
# built (alizarin.construct_static), so core decides fields, aliases and
# defaults, as the WASM constructors and NAPI's createStatic* do; a resource's
# tiles_loaded is settled as theirs is. Each to_dict gathers the dataclass's
# fields and core serialises them (alizarin.canonical_static), so an empty field
# core leaves out is left out here too, and keys come in core's order.
# tests/test_output_parity.py holds both to tests/data/output-parity/expected.json.
# =============================================================================

# Set while a from_dict reads core's output, so the nested from_dicts it calls
# (a graph's nodes, a resource's tiles) do not send their parts through again.
_built_by_core: contextvars.ContextVar[bool] = contextvars.ContextVar("_built_by_core", default=False)


def _through_core(cls, kind: str) -> None:
    fields = cls.to_dict

    def to_dict(self) -> Dict[str, Any]:
        return canonical_static(kind, fields(self))

    to_dict.__doc__ = f"The {cls.__name__} as core serialises it (its '{kind}')."
    cls.to_dict = to_dict

    if "from_dict" not in cls.__dict__:
        return
    read = cls.__dict__["from_dict"].__func__

    def from_dict(klass, data: Dict[str, Any]):
        if _built_by_core.get():
            return read(klass, data)
        return from_core(klass, construct_static(kind, data))

    from_dict.__doc__ = f"A {cls.__name__} from a dict, as core builds its '{kind}'."
    cls.from_dict = classmethod(from_dict)


_T = TypeVar("_T")


def from_core(cls: Type[_T], data: Dict[str, Any]) -> _T:
    """`cls.from_dict(data)` for a dict that is core's own output (JSON a
    native call returned), without building it again: about 15x faster."""
    token = _built_by_core.set(True)
    try:
        return getattr(cls, "from_dict")(data)
    finally:
        _built_by_core.reset(token)


for _cls, _kind in (
    (StaticNode, "node"),
    (StaticNodegroup, "nodegroup"),
    (StaticEdge, "edge"),
    (StaticConstraint, "constraint"),
    (StaticCard, "card"),
    (StaticCardsXNodesXWidgets, "cards_x_nodes_x_widgets"),
    (StaticFunctionsXGraphs, "functions_x_graphs"),
    (StaticPublication, "publication"),
    (StaticTile, "tile"),
    (StaticResource, "resource"),
    (StaticResourceDescriptors, "resource_descriptors"),
    (StaticGraph, "graph"),
):
    _through_core(_cls, _kind)
