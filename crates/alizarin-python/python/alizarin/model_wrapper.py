"""
ResourceModelWrapper for graph model management.

Matches TypeScript ResourceModelWrapper in graphManager.ts
"""

from __future__ import annotations

import json
import logging
from typing import (
    Any,
    Awaitable,
    Callable,
    Dict,
    Generic,
    List,
    Optional,
    Set,
    TYPE_CHECKING,
    TypedDict,
    TypeVar,
    Union,
)

logger = logging.getLogger(__name__)

if TYPE_CHECKING:
    from .static_types import StaticGraph, StaticNode, StaticEdge, StaticNodegroup, StaticResource, StaticTile
    from .graph_manager import IRIVM, IWKRM

# Type Variables
RIVM = TypeVar("RIVM", bound="IRIVM")


class ConditionalPermission(TypedDict):
    """Conditional permission rule for filtering tiles by data values."""
    path: str  # JSON path to evaluate (e.g., ".data.uuid.field.name")
    allowed: List[str]  # Tile is permitted if value at path is in this list


# Permission value: bool for simple allow/deny, or conditional dict
PermissionValue = Union[bool, ConditionalPermission]


class ResourceModelWrapper(Generic[RIVM]):
    """
    Wrapper for a resource model graph with permissions and pruning.

    Matches TypeScript ResourceModelWrapper.

    Attributes:
        wkrm: Well-Known Resource Model metadata
        graph: The StaticGraph
        nodes: Node cache (ID -> StaticNode)
        edges: Edge cache (domain_node_id -> list of edges)
        nodegroups: Nodegroup cache (ID -> StaticNodegroup)
    """

    __slots__ = (
        "wkrm",
        "_graph",
        "nodes",
        "edges",
        "nodegroups",
        "_nodes_by_alias",
        "_rust_model",
        "_default_allow",
    )

    def __init__(
        self,
        wkrm: IWKRM,
        graph: StaticGraph,
        default_allow: bool,
    ) -> None:
        """
        Initialize ResourceModelWrapper.

        Args:
            wkrm: Well-Known Resource Model metadata
            graph: The StaticGraph for this model
            default_allow: Required. Whether nodegroups without a permission
                rule are readable (GraphManager.load_graph passes its own
                default), as TypeScript's constructor.
        """
        if not isinstance(default_allow, bool):
            raise TypeError(
                "ResourceModelWrapper needs default_allow=True (every nodegroup "
                "readable) or False (each denied until granted)"
            )
        self.wkrm: IWKRM = wkrm
        # None until read, for a model of a registered graph (from_graph_id).
        self._graph: Optional[StaticGraph] = graph
        self._default_allow = default_allow

        # Caches
        self.nodes: Optional[Dict[str, StaticNode]] = None
        self.edges: Optional[Dict[str, List[StaticEdge]]] = None
        self.nodegroups: Optional[Dict[str, StaticNodegroup]] = None
        self._nodes_by_alias: Optional[Dict[str, StaticNode]] = None

        # Rust-side model wrapper for delegation
        self._rust_model: Any = None
        self._init_rust_model()

    def _init_rust_model(self) -> None:
        """Initialize the Rust-side PyResourceModelWrapper for delegation.

        Ensures the graph is registered in the Rust registry, then creates
        the Rust-side wrapper.
        """
        from . import register_graph, PyResourceModelWrapper
        assert self._graph is not None  # the constructor's graph
        # Ensure graph is registered (idempotent if already registered)
        register_graph(json.dumps(self._graph.to_dict()))
        self._rust_model = PyResourceModelWrapper(self._graph.graphid, self._default_allow)

    @property
    def graph(self) -> StaticGraph:
        """The model's graph (pruned, if pruned). A ValueError for a model of
        a layered graph, which has no one graph, as TypeScript's `graph`."""
        if self._graph is None:
            from .static_types import StaticGraph, from_core
            self._graph = from_core(StaticGraph, self._rust_model.graph)
        return self._graph

    @graph.setter
    def graph(self, graph: StaticGraph) -> None:
        self._graph = graph

    @property
    def model_id(self) -> str:
        """This model's own core model id: its instances read through it (its
        permissions and prunes), not the graph's latest model."""
        return self._rust_model.model_id

    def set_default_allow_all_nodegroups(self, default_allow: bool) -> None:
        """Whether nodegroups without a permission rule are permitted, as
        TypeScript's setDefaultAllowAllNodegroups."""
        self._default_allow = default_allow
        self._rust_model.set_default_allow_all_nodegroups(default_allow)

    @classmethod
    def from_graph_id(
        cls,
        graph_id: str,
        default_allow: bool,
    ) -> "ResourceModelWrapper[RIVM]":
        """
        Create a ResourceModelWrapper from a registered graph ID.

        Convenience method that handles all the boilerplate of loading a graph
        from the Rust registry and setting up the model wrapper.

        Args:
            graph_id: The graph ID returned by register_graph()
            default_allow: Required. Whether nodegroups without a permission
                rule are readable.

        Returns:
            A fully initialized ResourceModelWrapper with nodes built

        The graph may be plain or layered (register_layered_graph): it is not
        registered again, and its WKRM is read from its metadata (a layered
        graph's base's). A layered model has no one graph, so `graph` and
        what reads it (edge objects) raise.

        Raises:
            KeyError: If the graph ID is not registered

        Example:
            >>> import alizarin
            >>> graph_id = alizarin.register_graph(graph_json)
            >>> model = ResourceModelWrapper.from_graph_id(graph_id, True)
            >>> # model is ready to use - nodes are already built
        """
        from . import PyResourceModelWrapper, get_graph_meta
        from .static_types import StaticGraphMeta, from_core
        from .graph_manager import WKRM

        if not isinstance(default_allow, bool):
            raise TypeError(
                "ResourceModelWrapper.from_graph_id needs default_allow=True (every "
                "nodegroup readable) or False (each denied until granted)"
            )
        wkrm = WKRM.from_meta(from_core(StaticGraphMeta, get_graph_meta(graph_id)))
        model = cls.__new__(cls)
        model.wkrm = wkrm
        model._graph = None
        model._default_allow = default_allow
        model.nodes = None
        model.edges = None
        model.nodegroups = None
        model._nodes_by_alias = None
        model._rust_model = PyResourceModelWrapper(graph_id, default_allow)
        model.build_nodes()
        return model

    def build_nodes(self) -> None:
        """Build node and nodegroup caches: from the graph, or for a model of
        a registered graph not yet read (from_graph_id; a layered one, which
        has no one graph), from core's model. The edge cache is built from
        the graph: now if held, else when first read (get_edges)."""
        from .static_types import StaticNode, StaticNodegroup, from_core

        if self._graph is None:
            nodes = [
                from_core(StaticNode, node)
                for node in self._rust_model.get_node_objects().values()
            ]
            nodegroups = [
                from_core(StaticNodegroup, nodegroup)
                for nodegroup in self._rust_model.get_nodegroup_objects().values()
            ]
        else:
            nodes = list(self._graph.nodes)
            nodegroups = list(self._graph.nodegroups)
        self.nodes = {node.nodeid: node for node in nodes}
        self._nodes_by_alias = {node.alias: node for node in nodes if node.alias}
        self.nodegroups = {ng.nodegroupid: ng for ng in nodegroups}
        # From the graph if held; else when first read (raising, if layered).
        self.edges = None if self._graph is None else self._build_edges()

    def _build_edges(self) -> Dict[str, List[StaticEdge]]:
        """The edge cache (domain_node_id -> list of edges), from the graph."""
        edges: Dict[str, List[StaticEdge]] = {}
        for edge in self.graph.edges:
            edges.setdefault(edge.domainnode_id, []).append(edge)
        return edges

    def get_node_objects(self) -> Dict[str, StaticNode]:
        """
        Get all nodes as a dictionary by ID.

        Returns:
            Dictionary mapping node ID to StaticNode
        """
        if self.nodes is None:
            self.build_nodes()
        return self.nodes or {}

    def get_node_objects_by_alias(self) -> Dict[str, StaticNode]:
        """
        Get all nodes as a dictionary by alias.

        Returns:
            Dictionary mapping alias to StaticNode
        """
        if self._nodes_by_alias is None:
            self.build_nodes()
        return self._nodes_by_alias or {}

    def get_nodegroup_objects(self) -> Dict[str, StaticNodegroup]:
        """
        Get all nodegroups as a dictionary.

        Returns:
            Dictionary mapping nodegroup ID to StaticNodegroup
        """
        if self.nodegroups is None:
            self.build_nodes()
        return self.nodegroups or {}

    def get_nodegroup_ids(self) -> List[str]:
        """
        Get all nodegroup IDs, in core's order (as TypeScript's).

        Returns:
            List of nodegroup IDs
        """
        return self._rust_model.get_nodegroup_ids()

    def get_edges(self) -> Dict[str, List[StaticEdge]]:
        """
        Get edges grouped by domain node.

        Returns:
            Dictionary mapping domain node ID to list of edges
        """
        if self.edges is None:
            self.edges = self._build_edges()
        return self.edges

    def get_child_nodes(self, parent_node_id: str) -> Dict[str, StaticNode]:
        """
        Get all child nodes of a parent node: core's children, in core's
        order (as TypeScript's), as this wrapper's StaticNodes.

        Args:
            parent_node_id: The parent node ID

        Returns:
            Dictionary mapping alias to StaticNode for children
        """
        by_alias = self.get_node_objects_by_alias()
        return {
            alias: by_alias[alias]
            for alias in self.get_child_node_aliases(parent_node_id)
        }

    def get_child_node_aliases(self, parent_node_id: str) -> List[str]:
        """
        Get aliases of all child nodes, in core's order (as TypeScript's).

        Args:
            parent_node_id: The parent node ID

        Returns:
            List of child node aliases
        """
        return self._rust_model.get_child_node_aliases(parent_node_id)

    def get_node_object_from_alias(self, alias: str) -> Optional[StaticNode]:
        """
        Get a node by its alias.

        Args:
            alias: The node alias

        Returns:
            StaticNode or None if not found
        """
        nodes_by_alias = self.get_node_objects_by_alias()
        return nodes_by_alias.get(alias)

    def get_node_object_from_id(self, node_id: str) -> Optional[StaticNode]:
        """A node by its id, or None (as get_node_object_from_alias). As
        TypeScript's getNodeObjectFromId."""
        return self.get_node_objects().get(node_id)

    def get_node_id_from_alias(self, alias: str) -> str:
        """A node's id from its alias: core's, as TypeScript's
        getNodeIdFromAlias."""
        return self._rust_model.get_node_id_from_alias(alias)

    def get_edge_objects(self) -> List[StaticEdge]:
        """The graph's edges, as a list. As TypeScript's getEdgeObjects."""
        return list(self.graph.edges)

    def as_tree(self) -> Dict[str, Any]:
        """The model's tree of aliases: core's, as TypeScript's asTree."""
        return self._rust_model.as_tree()

    def get_root_node(self) -> StaticNode:
        """
        Get the root node of the graph: core's, as this wrapper's StaticNode.

        Returns:
            The root StaticNode
        """
        return self.get_node_objects()[self._rust_model.get_root_node()["nodeid"]]

    def get_nodegroup_name(self, nodegroup_id: str) -> str:
        """
        Get human-readable nodegroup name: its grouping node's (core's rule,
        as TypeScript's).

        Args:
            nodegroup_id: The nodegroup ID

        Returns:
            Nodegroup name

        Raises:
            KeyError: If the model has no grouping node for it
        """
        return self._rust_model.get_nodegroup_name(nodegroup_id)

    def get_collections(self, accessible_only: bool = False) -> List[str]:
        """
        Get all unique collection IDs from concept nodes.

        Args:
            accessible_only: Whether to filter by permissions

        Returns:
            List of collection IDs
        """
        nodes = self.get_node_objects()
        collections: Set[str] = set()

        for node in nodes.values():
            if node.datatype == "concept":
                # Check permissions if requested
                if accessible_only:
                    if not self.is_nodegroup_permitted(node.nodegroup_id, None):
                        continue

                # Get collection ID from config
                if node.config and "rdmCollection" in node.config:
                    collections.add(node.config["rdmCollection"])

        return list(collections)

    def get_branch_publication_ids(self) -> List[str]:
        """
        Get all unique branch publication IDs.

        Returns:
            List of branch publication IDs
        """
        nodes = self.get_node_objects()
        pub_ids: Set[str] = set()

        for node in nodes.values():
            if node.sourcebranchpublication_id:
                pub_ids.add(node.sourcebranchpublication_id)

        return list(pub_ids)

    def get_permitted_nodegroups(self) -> Dict[str, PermissionValue]:
        """
        Core's effective rules, as TypeScript's: each nodegroup's own rule,
        else the model's default_allow, and the root's ("").

        Returns:
            Dictionary mapping nodegroup ID to permission rule (bool or conditional)
        """
        return self._rust_model.get_permitted_nodegroups()

    def set_permitted_nodegroups(
        self,
        permissions: Dict[str, PermissionValue],
    ) -> None:
        """
        Set nodegroup permissions with support for both boolean and conditional rules.

        Keys are nodegroup IDs, "" (the root) or a grouping node's alias. Core
        rejects any other key: another node's alias would, lifted to its
        nodegroup, permit its siblings too.

        Values can be:
        - bool: True/False for simple allow/deny
        - dict: {"path": ".data.uuid.field", "allowed": ["value1", "value2"]}
          for conditional filtering based on tile data

        Args:
            permissions: Dictionary mapping nodegroup ID to permission rule

        Raises:
            ValueError: If any rule or key is invalid (core's check, as on
                WASM and NAPI); the rules already set then stay
        """
        self._rust_model.set_permitted_nodegroups(permissions)

    def is_nodegroup_permitted(
        self,
        nodegroup_id: Optional[str],
        tile: Optional[StaticTile] = None,
    ) -> bool:
        """
        Check if a nodegroup/tile is permitted.

        Delegates to the Rust-side GraphModelAccess for evaluation.

        Args:
            nodegroup_id: The nodegroup ID to check
            tile: Unused, as in TypeScript: core filters tiles on load

        Returns:
            True if the nodegroup/tile is permitted
        """
        # A conditional rule permits the nodegroup; core filters its tiles as
        # they load, so `tile` needs no check here (as in TypeScript).
        return self._rust_model.is_nodegroup_permitted(nodegroup_id or "")

    def prune_graph(self, user: Optional[Any] = None) -> None:
        """
        Remove unpermitted nodes, edges, nodegroups, and cards from the graph.

        Delegates to Rust-side GraphModelAccess.prune_graph().

        Args:
            user: Optional user for permission checking (unused)
        """
        self._rust_model.prune_graph(None)

        # Refresh Python-side graph from Rust export and rebuild caches
        graph_data = self._rust_model.graph
        from .static_types import StaticGraph, from_core
        self.graph = from_core(StaticGraph, graph_data)

        self.nodes = None
        self.edges = None
        self.nodegroups = None
        self._nodes_by_alias = None
        self.build_nodes()

    def get_root(self) -> Any:
        """
        Get the root NodeViewModel, for navigating the model's structure.

        Matches TypeScript ResourceModelWrapper.getRoot.
        """
        from .view_models import NodeViewModel
        return NodeViewModel(self.create_pseudo_node(), self)

    def create_pseudo_node(self, alias: Optional[str] = None) -> Any:
        """A pseudo node to navigate from: the root, or the node with alias."""
        return self._rust_model.create_pseudo_node(alias)

    def create_pseudo_node_child(self, child: str, parent: Any) -> Any:
        """parent's child, which records parent as its parent (for its path)."""
        return self._rust_model.create_pseudo_node_child(child, parent)

    async def all(
        self,
        params: Optional[Dict[str, Any]] = None,
    ) -> List[RIVM]:
        """
        Get all resources of this model: those registered with the current
        GraphManager (viewContext.graphManager) for its graph.

        Matches TypeScript ResourceModelWrapper.all.

        Args:
            params: Optional parameters: limit, and lazy (default False, as in
                TypeScript). pruneTiles is accepted and, as in getResource, unused.

        Returns:
            List of resource instances, empty without a GraphManager
        """
        from .view_models import viewContext

        params = params or {}
        manager = viewContext.graphManager
        if manager is None:
            return []
        return await manager.all_for_model(
            self, limit=params.get("limit"), lazy=bool(params.get("lazy", False))
        )

    # Instances, as TypeScript's: its staticStore is the current GraphManager's
    # resource registry here. prune_tiles is accepted and, as in all, unused:
    # core loads only the tiles the model permits.

    def make_instance(
        self,
        id: str,
        resource: Optional[StaticResource] = None,
        prune_tiles: Optional[bool] = None,
        lazy: bool = False,
    ) -> Any:
        """A view model of this model for resource `id`, holding `resource`
        (None: none yet), not populated. As TypeScript's makeInstance."""
        from .instance_wrapper import ResourceInstanceWrapper
        from .view_models import ResourceInstanceViewModel

        rivm = ResourceInstanceViewModel(id=id, modelWrapper=self)
        wrapper = ResourceInstanceWrapper(wkri=rivm, model=self)
        wrapper.resource_id = id
        wrapper.resource = resource
        wrapper._rust_core.set_lazy(lazy)
        rivm._i = wrapper
        return rivm

    async def from_static_resource(
        self,
        resource: StaticResource,
        lazy: bool = False,
        prune_tiles: Optional[bool] = None,
    ) -> Any:
        """A view model of this model populated from `resource`. As
        TypeScript's fromStaticResource."""
        rivm = self.make_instance(resource.resourceinstance.resourceinstanceid, resource, prune_tiles, lazy)
        await rivm._i.populate(lazy=lazy)
        return rivm

    def find_static(self, id: str) -> StaticResource:
        """Resource `id` from the registry, in full. As TypeScript's findStatic."""
        from .static_types import StaticResource, from_core

        found = self._registry().get_full(id)
        if found is None:
            raise ValueError(f"Resource not found: {id}")
        return from_core(StaticResource, found)

    async def find(self, id: str, lazy: bool = True, prune_tiles: Optional[bool] = None) -> Any:
        """Resource `id` as a view model of this model, loaded from the
        registry. As TypeScript's find."""
        from .view_models import viewContext

        registry = self._registry()
        if not registry.has_full(id):
            raise ValueError(f"Resource not found: {id}")
        manager = viewContext.graphManager
        assert manager is not None  # _registry() has raised otherwise
        return await manager._wrap_resource(id, self, lazy)

    async def load_full_resource(self, id: str) -> Any:
        """Resource `id` in full, not lazily. As TypeScript's loadFullResource."""
        return await self.find(id, lazy=False)

    async def all_summaries(self, params: Optional[Dict[str, Any]] = None) -> List[Any]:
        """
        Every registered resource of this model's graph from its summary
        alone, lazily: a nodegroup's tiles come from the registry when a read
        needs them. As TypeScript's allSummaries (its archesClient's summaries
        aside: Python has no remote client).
        """
        from . import static_resource_from_summary
        from .static_types import StaticResource, from_core

        registry = self._registry()
        resource_ids = registry.get_full_ids_for_graph(self.wkrm.graph_id)
        limit = (params or {}).get("limit")
        if limit:
            resource_ids = resource_ids[:limit]
        instances = []
        for resource_id in resource_ids:
            summary = from_core(StaticResource, static_resource_from_summary(registry.get_summary(resource_id)))
            rivm = self.make_instance(resource_id, summary, False, True)
            rivm._i.set_tile_loader(_registry_tile_loader(registry, resource_id))
            await rivm._i.populate(lazy=True)
            instances.append(rivm)
        return instances

    def _registry(self) -> Any:
        """The current GraphManager's resource registry."""
        from .view_models import viewContext

        if viewContext.graphManager is None:
            raise ValueError("Loading resources needs a GraphManager (viewContext.graphManager)")
        return viewContext.graphManager.registry


def _registry_tile_loader(registry: Any, resource_id: str) -> Callable[[Optional[str]], Awaitable[List[Any]]]:
    """A tile loader reading resource_id's tiles (one nodegroup's, or all for
    None) from registry, as TypeScript's staticStore fetches a summary's."""

    async def load(nodegroup_id: Optional[str]) -> List[Any]:
        resource = registry.get_full(resource_id) or {}
        return [
            tile
            for tile in resource.get("tiles") or []
            if nodegroup_id is None or tile["nodegroup_id"] == nodegroup_id
        ]

    return load


__all__ = [
    "ResourceModelWrapper",
]
