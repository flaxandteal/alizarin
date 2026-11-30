"""
ResourceInstanceWrapper with three-layer caching architecture.

Matches TypeScript ResourceInstanceWrapper in graphManager.ts
"""

from __future__ import annotations

import json
from typing import (
    Any,
    Awaitable,
    Callable,
    Dict,
    Generic,
    Iterator,
    List,
    Optional,
    Tuple,
    TYPE_CHECKING,
    TypeVar,
    Union,
)

if TYPE_CHECKING:
    from .static_types import StaticTile, StaticNode, StaticResource
    from .model_wrapper import ResourceModelWrapper
    from .graph_manager import IRIVM
    from .pseudos import IPseudo

from .pseudos import PseudoValue, PseudoList, wrap_rust_pseudo

# Import Rust core wrapper from the extension module
from . import alizarin as _alizarin_rust
RustResourceInstanceWrapperCore = _alizarin_rust.RustResourceInstanceWrapperCore

# Core's error prefix for a lookup that needs tiles fetched first, followed by
# the comma-separated nodegroups to fetch (the same on every binding).
TILES_NOT_LOADED = "TILES_NOT_LOADED:"

# Type Variables
RIVM = TypeVar("RIVM", bound="IRIVM")
T = TypeVar("T")

# Type alias for GetMeta callback
GetMeta = Optional[Callable[[Any], Awaitable[Optional[Dict[str, Any]]]]]


class ResourceInstanceWrapper(Generic[RIVM]):
    """
    Wrapper for a resource instance with three-layer caching.

    Cache Layer Architecture:
    1. Rust pseudo_cache - Authoritative data (HashMap<String, RustPseudoList>)
    2. Python _pseudo_cache - Wrapped Python objects (Dict[str, PseudoList])
    3. Python value_cache - JSON-serializable cache (Dict[str, Dict[str, Any]])

    Matches TypeScript ResourceInstanceWrapper<RIVM>.
    """

    __slots__ = (
        "wkri",
        "_rust_core",
        "model",
        "_pseudo_cache",
        "value_cache",
        "resource_id",
        "graph_id",
        "_resource",
        "_registry",
        "_tile_loader",
        "_traversal_mode",
        "_pending_edits",
        "_pending_values",
    )

    def __init__(
        self,
        wkri: RIVM,
        model: ResourceModelWrapper,
    ) -> None:
        """
        Initialize ResourceInstanceWrapper.

        Args:
            wkri: WKRI instance (resource instance view model)
            model: ResourceModelWrapper for the model
        """
        self.wkri: RIVM = wkri
        self.model: ResourceModelWrapper = model

        # Create Rust core wrapper, through this model's own core model (its
        # permissions), not the graph's latest. Any, as the model wrapper's
        # _rust_model: the native class has no stub for mypy to check against.
        self._rust_core: Any = RustResourceInstanceWrapperCore(model.model_id)

        # Layer 2: Python pseudo cache (wrapped objects)
        self._pseudo_cache: Dict[str, PseudoList[Any]] = {}

        # Layer 3: JSON value cache
        self.value_cache: Optional[Dict[str, Dict[str, Any]]] = None

        # Resource data
        self.resource_id: Optional[str] = None
        self.graph_id: Optional[str] = model.wkrm.graph_id
        self._resource: Optional[StaticResource] = None
        # Core's resource registry holding this resource, when it came from
        # one: populate loads from it directly, and `resource` copies it only
        # if asked.
        self._registry: Any = None

        # Tile loader callback
        self._tile_loader: Optional[Callable[[str], Awaitable[List[StaticTile]]]] = None

        # Traversal mode: "node" (default) or "card"
        self._traversal_mode: str = "node"

        # Edits recorded by assignment since the last commit, as core's
        # apply_edits takes them, and what reads see until then.
        self._pending_edits: List[Dict[str, Any]] = []
        self._pending_values: Dict[str, Any] = {}

    @property
    def resource(self) -> Optional[StaticResource]:
        """
        The resource as a StaticResource. From a registry, a copy made the
        first time it is asked for: loading reads the registry directly.
        """
        if self._resource is None and self._registry is not None and self.resource_id:
            from .static_types import StaticResource as _StaticResource, from_core

            found = self._registry.get_full(self.resource_id)
            if found is not None:
                self._resource = from_core(_StaticResource, found)
        return self._resource

    @resource.setter
    def resource(self, resource: Optional[StaticResource]) -> None:
        self._resource = resource

    def use_registry(self, registry: Any, resource_id: str) -> None:
        """
        Take the resource from core's `registry` (it must hold it in full):
        populate then loads it there, in Rust, as NAPI's loadFromRegistry,
        rather than copying it out to Python and back.
        """
        self._registry = registry
        self.resource_id = resource_id
        self._resource = None

    @property
    def traversal_mode(self) -> str:
        """Current traversal mode: 'node' (default) or 'card'."""
        return self._traversal_mode

    @traversal_mode.setter
    def traversal_mode(self, mode: str) -> None:
        """Set traversal mode. 'node' = node/edge hierarchy, 'card' = card/widget hierarchy."""
        if mode not in ("node", "card"):
            raise ValueError(f"traversal_mode must be 'node' or 'card', got '{mode}'")
        self._traversal_mode = mode

    def set_tile_loader(
        self,
        loader: Callable[[str], Awaitable[List[StaticTile]]],
    ) -> None:
        """
        Set the tile loader callback for lazy loading.

        Args:
            loader: Async function that loads tiles for a nodegroup
        """
        self._tile_loader = loader

    def is_lazy(self) -> bool:
        """Whether tiles arrive per nodegroup as lookups need them."""
        return self._rust_core.is_lazy()

    async def fetch_nodegroup_tiles(self, nodegroup_id: Optional[str]) -> None:
        """
        Fetch one nodegroup's tiles (all of them when None) and merge them,
        marking exactly that nodegroup loaded, even if it has none.

        Matches TypeScript ResourceInstanceWrapper.fetchNodegroupTiles: the
        tile loader when one is set, else this resource's own tiles.
        """
        if self._tile_loader is not None:
            tiles = await self._tile_loader(nodegroup_id) or []
        else:
            tiles = [
                tile
                for tile in ((self.resource.tiles or []) if self.resource else [])
                if nodegroup_id is None or tile.nodegroup_id == nodegroup_id
            ]
        tiles_json = json.dumps(
            [tile if isinstance(tile, dict) else self._tile_to_dict(tile) for tile in tiles]
        )
        self._rust_core.append_fetched_tiles(tiles_json, nodegroup_id)
        # Layer 2 is rebuilt from Rust as values are asked for again.
        self._pseudo_cache = {}

    async def fetch_nodegroups(self, nodegroup_ids: List[str]) -> None:
        """
        Fetch every nodegroup a lazy lookup listed: from the compiled-in tile
        source first, where there is one, and the rest through
        fetch_nodegroup_tiles.

        Matches TypeScript ResourceInstanceWrapper.fetchNodegroups.
        """
        if not nodegroup_ids:
            return
        remaining = self._rust_core.fetch_from_tile_source(list(nodegroup_ids))
        for nodegroup_id in remaining:
            await self.fetch_nodegroup_tiles(nodegroup_id)

    async def semantic_child(
        self,
        tile: Optional[StaticTile],
        node: StaticNode,
        key: str,
    ) -> Optional[IPseudo]:
        """
        The child `key` of semantic `node` within `tile` (None at the root):
        core's lookup, as TypeScript's SemanticViewModel makes it. In lazy
        mode, the nodegroups core lists as unloaded are fetched first.

        Returns a PseudoList for a multi-valued child, a PseudoValue for a
        single one, or None.
        """
        args = (tile.tileid if tile else None, node.nodeid, node.nodegroup_id, key)
        try:
            result = self._rust_core.get_semantic_child_value(*args)
        except RuntimeError as error:
            message = str(error)
            if not message.startswith(TILES_NOT_LOADED):
                raise
            await self.fetch_nodegroups(
                message[len(TILES_NOT_LOADED):].split(" ")[0].split(",")
            )
            result = self._rust_core.get_semantic_child_value(*args)
        if result is None:
            return None
        return wrap_rust_pseudo(result, self.wkri, self.model)

    # =========================================================================
    # Editing: assignment records edits; commit() applies them through core
    # =========================================================================

    @staticmethod
    def _pending_key(tile_id: Optional[str], alias: str) -> str:
        return f"{tile_id or ''}/{alias}"

    def assign(
        self,
        tile: Optional[StaticTile],
        node: Optional[StaticNode],
        key: str,
        value: Any,
    ) -> None:
        """
        Record `value` for child `key` of semantic `node` (None: the root)
        within `tile` (None at the root) as a pending edit. The checks that
        need only the graph (an unknown or derived node, a semantic node, a
        multi-valued one, an unloaded nodegroup) raise now; coercion happens at
        commit.

        Matches TypeScript ResourceInstanceWrapper.assign.
        """
        node = node or self.model.get_root_node()
        child = self.model.get_child_nodes(node.nodeid).get(key)
        if child is None:
            raise AttributeError(f"{node.alias} has no child {key}")
        tile_id = tile.tileid if tile else None
        if tile is not None and tile.nodegroup_id == child.nodegroup_id:
            op = {"op": "set", "tile": tile_id, "alias": key, "value": value}
        else:
            nodegroup = self.model.get_nodegroup_objects().get(child.nodegroup_id)
            if nodegroup is not None and nodegroup.cardinality == "n":
                raise ValueError(
                    f"{key} is multi-valued: append to its list, or set values on one of its items"
                )
            op = {"op": "set", "parent": tile_id, "alias": key, "value": value}
        self.record_edit(op)
        self._pending_values[self._pending_key(tile_id, key)] = value

    def pending_value(self, tile_id: Optional[str], key: str) -> Optional[Tuple[Any]]:
        """The value `key` was given under `tile_id` since the last commit, as a
        1-tuple (so None can be a value), or None."""
        pending_key = self._pending_key(tile_id, key)
        if pending_key in self._pending_values:
            return (self._pending_values[pending_key],)
        return None

    def set_pending_value(self, tile_id: Optional[str], key: str, value: Any) -> None:
        """Make reads of `key` under `tile_id` see `value` (an edited list)
        until the commit."""
        self._pending_values[self._pending_key(tile_id, key)] = value

    def record_edit(self, op: Dict[str, Any]) -> int:
        """
        Record one edit (`{"op": "set" | "add" | "remove", ...}`), checking each
        node it gives a value against the graph first. Returns its index, which
        later edits can name as `{"ref": index}`.

        Matches TypeScript ResourceInstanceWrapper.recordEdit.
        """
        if op["op"] == "set":
            aliases = [op["alias"]]
        elif op["op"] == "add":
            aliases = list(op.get("values") or {})
        else:
            aliases = []
        for alias in aliases:
            self._rust_core.check_editable(alias)
        self._pending_edits.append(op)
        return len(self._pending_edits) - 1

    def has_pending_edits(self) -> bool:
        """Whether there are edits not yet committed."""
        return bool(self._pending_edits)

    def commit_edits(self) -> Dict[str, Any]:
        """
        Apply every pending edit through core, all or nothing: values coerced,
        stored Derive functions rerun for what changed. Returns the tiles to
        write ("upserted") and the ids to delete ("removed"); persisting them
        is the caller's. Pending edits are dropped either way, so a failure
        leaves the resource as it was.

        Matches TypeScript ResourceInstanceWrapper.commitEdits.
        """
        ops = self._pending_edits
        self.discard_edits()
        if not ops:
            return {"upserted": [], "removed": []}
        return json.loads(self._rust_core.apply_edits(json.dumps(ops)))

    def discard_edits(self) -> None:
        """Drop every pending edit; reads see the resource as committed."""
        self._pending_edits = []
        self._pending_values = {}
        self._pseudo_cache = {}

    async def retrieve_pseudo(
        self,
        key: str,
        default: Any = None,
        raise_error: bool = False,
    ) -> Optional[List[PseudoValue[Any]]]:
        """
        Retrieve a pseudo value with two-tier caching.

        Matches TypeScript ResourceInstanceWrapper.retrievePseudo

        Flow:
        1. Check Python _pseudo_cache (Layer 2)
        2. If miss, query Rust pseudo_cache (Layer 1) via getCachedPseudo
        3. Wrap result and store in Python cache
        4. Return wrapped value

        Args:
            key: The node alias to retrieve
            default: Default value if not found
            raise_error: Whether to raise KeyError if not found

        Returns:
            List of PseudoValue objects, or default/None
        """
        # Check Python cache first (Layer 2)
        if key in self._pseudo_cache:
            result = self._pseudo_cache[key]
            if isinstance(result, PseudoList) and len(result) > 0:
                return list(result)

        # Query Rust cache (Layer 1)
        rust_value = self._rust_core.get_cached_pseudo(key)

        if rust_value is not None:
            # Wrap the Rust value
            wrapped = wrap_rust_pseudo(rust_value, self.wkri, self.model)

            if wrapped is not None:
                # Store in Python cache (Layer 2)
                if isinstance(wrapped, PseudoList):
                    self._pseudo_cache[key] = wrapped
                    return list(wrapped)
                else:
                    # Single value - wrap in list
                    pseudo_list = PseudoList(alias=key, values=[wrapped], is_single=True)
                    pseudo_list._parent_wkri = self.wkri
                    pseudo_list._parent_model = self.model
                    self._pseudo_cache[key] = pseudo_list
                    return [wrapped]

        if raise_error:
            raise KeyError(f"Pseudo value not found: {key}")

        return default

    async def has_pseudo(self, key: str) -> bool:
        """
        Check if a pseudo value exists.

        Args:
            key: The node alias to check

        Returns:
            True if the pseudo exists
        """
        if key in self._pseudo_cache:
            return len(self._pseudo_cache[key]) > 0

        rust_value = self._rust_core.get_cached_pseudo(key)
        return rust_value is not None and len(rust_value) > 0

    def set_pseudo(self, key: str, value: Any) -> None:
        """
        Set a pseudo value.

        Args:
            key: The node alias
            value: The value to set
        """
        if isinstance(value, PseudoList):
            self._pseudo_cache[key] = value
        elif isinstance(value, PseudoValue):
            pseudo_list = PseudoList(alias=key, values=[value], is_single=True)
            pseudo_list._parent_wkri = self.wkri
            pseudo_list._parent_model = self.model
            self._pseudo_cache[key] = pseudo_list
        elif isinstance(value, list):
            pseudo_list = PseudoList(alias=key, values=value, is_single=False)
            pseudo_list._parent_wkri = self.wkri
            pseudo_list._parent_model = self.model
            self._pseudo_cache[key] = pseudo_list

    async def set_default_pseudo(self, key: str, value: Any) -> Any:
        """
        Set a pseudo value if not already set.

        Args:
            key: The node alias
            value: The default value

        Returns:
            Existing value if present, otherwise the new value
        """
        existing = await self.retrieve_pseudo(key)
        if existing is not None and len(existing) > 0:
            return existing

        self.set_pseudo(key, value)
        return await self.retrieve_pseudo(key)

    async def populate(
        self,
        tiles: Optional[List[StaticTile]] = None,
        lazy: bool = False,
    ) -> None:
        """
        Populate the wrapper with tile data.

        Matches TypeScript ResourceInstanceWrapper.populate

        Flow:
        1. Load tiles into Rust core
        2. Call Rust populate to build Layer 1 (pseudo_cache)
        3. Clear Python Layer 2 cache (Rust is now source of truth)
        4. Layer 3 (value_cache) remains unpopulated until buildValueCache

        Args:
            tiles: List of tiles to populate with (optional)
            lazy: Whether to use lazy loading
        """
        # Lazy: tiles not loaded now are fetched as lookups need them, as on
        # NAPI and WASM.
        self._rust_core.set_lazy(lazy)

        tiles_data = [self._tile_to_dict(t) for t in tiles] if tiles else None
        if tiles is None and self._resource is None and self._registry is not None:
            # In Rust, from core's registry: metadata, permitted tiles,
            # comprehensive, as from a resource below and NAPI's loadFromRegistry.
            if not self._rust_core.load_from_registry(self.resource_id, self._registry):
                raise ValueError(f"Resource not in the registry: {self.resource_id}")
        elif self.resource is not None:
            # The resource's own metadata (its id, to edit or derive) with its
            # tiles, as NAPI and WASM wrappers built from a resource have them.
            self._rust_core.load_tiles_from_resource(
                json.dumps(
                    {
                        "resourceinstance": self.resource.resourceinstance.to_dict(),
                        "tiles": tiles_data,
                    }
                )
            )
        elif tiles_data:
            self._rust_core.load_tiles(json.dumps(tiles_data))

        # Get nodegroup IDs from the model
        nodegroup_ids = list(self.model.get_nodegroup_ids())

        # Get root node alias
        root_node = self.model.get_root_node()
        root_alias = root_node.alias if root_node and root_node.alias else "root"

        # Call Rust populate
        self._rust_core.populate(lazy, nodegroup_ids, root_alias)

        # Clear Python cache - Rust pseudo_cache is now the source of truth
        self._pseudo_cache = {}

    async def load_nodes(self, aliases: List[str]) -> None:
        """
        Load specific node aliases.

        Args:
            aliases: List of node aliases to load
        """
        for alias in aliases:
            await self.retrieve_pseudo(alias)

    def all_entries(self) -> Iterator[Tuple[str, PseudoList[Any]]]:
        """
        Iterate over all cached entries.

        Returns:
            Iterator of (alias, PseudoList) tuples
        """
        return iter(self._pseudo_cache.items())

    def add_pseudo(
        self,
        child_node: StaticNode,
        tile: Optional[StaticTile],
        node: StaticNode,
    ) -> PseudoValue[Any]:
        """
        Add a new pseudo value.

        Args:
            child_node: The child node definition
            tile: The tile (optional)
            node: The parent node

        Returns:
            New PseudoValue instance
        """
        from .pseudos import create_pseudo_value

        pseudo = create_pseudo_value(
            node=child_node,
            tile=tile,
            value=None,
            parent_wkri=self.wkri,
            model=self.model,
        )

        alias = child_node.alias or child_node.nodeid
        if alias not in self._pseudo_cache:
            self._pseudo_cache[alias] = PseudoList(alias=alias, values=[], is_single=False)
            self._pseudo_cache[alias]._parent_wkri = self.wkri
            self._pseudo_cache[alias]._parent_model = self.model

        self._pseudo_cache[alias].append(pseudo)
        return pseudo

    async def get_value_cache(
        self,
        build: bool = True,
        get_meta: GetMeta = None,
    ) -> Optional[Dict[str, Dict[str, Any]]]:
        """
        Get the JSON value cache (Layer 3).

        Matches TypeScript ResourceInstanceWrapper.getValueCache

        Args:
            build: Whether to build the cache if not present
            get_meta: Optional callback for getting metadata

        Returns:
            Value cache dictionary or None
        """
        if build:
            self.value_cache = await self.build_value_cache(get_meta)
        return self.value_cache

    async def build_value_cache(
        self,
        get_meta: GetMeta = None,
    ) -> Dict[str, Dict[str, Any]]:
        """
        Build the JSON-serializable value cache (Layer 3) from Layer 2.

        Matches TypeScript ResourceInstanceWrapper.buildValueCache

        Flow:
        1. Iterate over _pseudo_cache (Layer 2)
        2. Call __forJsonCache on each pseudo value
        3. Organize by tile ID and node ID
        4. Return structured cache

        Args:
            get_meta: Optional callback for getting metadata

        Returns:
            Cache organized by tile ID and node ID
        """
        cache_by_tile: Dict[str, Dict[str, Any]] = {}

        for alias, pseudo_list in self._pseudo_cache.items():
            if not pseudo_list:
                continue

            for pseudo in pseudo_list:
                if not isinstance(pseudo, PseudoValue):
                    continue

                value = await pseudo.get_value()

                # Only cache single values (not lists)
                if pseudo.tile and value is not None:
                    # Get cacheable JSON
                    cache_json = await self._for_json_cache(value, get_meta)

                    if cache_json is not None:
                        tile_id = pseudo.tile.tileid
                        node_id = pseudo.node.nodeid

                        if tile_id and tile_id not in cache_by_tile:
                            cache_by_tile[tile_id] = {}

                        if tile_id:
                            cache_by_tile[tile_id][node_id] = cache_json

        return cache_by_tile

    async def _for_json_cache(
        self,
        value: Any,
        get_meta: GetMeta,
    ) -> Any:
        """
        Helper to get JSON cache representation of a value.

        Args:
            value: The value to convert
            get_meta: Optional metadata callback

        Returns:
            JSON-serializable cache representation
        """
        if hasattr(value, "__for_json_cache"):
            result = value.__for_json_cache(get_meta)
            if hasattr(result, "__await__"):
                return await result
            return result
        elif hasattr(value, "for_json"):
            result = value.for_json()
            if hasattr(result, "__await__"):
                return await result
            return result
        return value

    async def get_root(self) -> Optional[PseudoValue[Any]]:
        """
        Get root pseudo value.

        Returns:
            Root PseudoValue or None
        """
        root_node = self.model.get_root_node()
        if not root_node:
            return None

        from .pseudos import create_pseudo_value
        return create_pseudo_value(
            node=root_node,
            tile=None,
            value=None,
            parent_wkri=self.wkri,
            model=self.model,
        )

    async def get_root_view_model(self) -> Any:
        """
        Get root ViewModel.

        In 'node' mode (default): returns a SemanticViewModel rooted at the
        graph's root node, traversing the node/edge hierarchy.

        In 'card' mode: returns a RootCardViewModel wrapping the card/widget
        hierarchy, serialized from the pseudo_cache.

        Returns:
            Root SemanticViewModel or RootCardViewModel
        """
        if self._traversal_mode == "card":
            from .card_view_model import RootCardViewModel
            root_cards = self._rust_core.serialize_root_cards()
            return RootCardViewModel(root_cards)

        root_node = self.model.get_root_node()
        if not root_node:
            return None

        from .semantic import SemanticViewModel
        root_vm = SemanticViewModel(self.wkri, None, root_node)
        return root_vm

    def clear_caches(self) -> None:
        """Clear the Python caches (Layers 2 and 3). Core's pseudo cache
        (Layer 1) needs no clearing: core keeps it in step with its tiles."""
        self._pseudo_cache = {}
        self.value_cache = None

    # =========================================================================
    # Core's reads and lifecycle, as TypeScript's ResourceInstanceWrapper
    # =========================================================================

    def get_descriptors(self, update: bool = False) -> Dict[str, Any]:
        """The resource's descriptors, computed from its tiles if `update` or
        none are cached. As TypeScript's getDescriptors."""
        return self._rust_core.get_descriptors(update)

    def get_name(self, update: bool = False) -> str:
        """The resource's name, from its descriptors (computed if none are
        cached). As TypeScript's getName."""
        self.get_descriptors(update)
        return self._rust_core.get_name()

    def get_values_at_path(
        self, path: str, filter_tile_id: Optional[str] = None
    ) -> Optional[Union[PseudoValue[Any], PseudoList[Any]]]:
        """The values at a dot-separated alias path, from the loaded tiles
        (`filter_tile_id`: only those under that parent tile). As
        TypeScript's getValuesAtPath."""
        rust_value = self._rust_core.get_values_at_path(path, filter_tile_id)
        return wrap_rust_pseudo(rust_value, self.wkri, self.model)

    async def get_view_models_at_path(self, path: str, filter_tile_id: Optional[str] = None) -> Any:
        """The view models at a dot-separated alias path, fetching the
        nodegroup's tiles first if they aren't loaded (and, for an on-load
        derived target, its sources). None for a resource that has no id to
        fetch by. As TypeScript's getViewModelsAtPath."""
        nodegroup_id = self._rust_core.resolve_path(path)["nodegroupId"]
        if not self._rust_core.is_nodegroup_loaded(nodegroup_id):
            if not self._rust_core.get_resource_id():
                return None
            await self.fetch_nodegroups(self._rust_core.nodegroups_to_fetch(nodegroup_id) or [nodegroup_id])
        pseudo = self.get_values_at_path(path, filter_tile_id)
        if pseudo is None:
            return None
        return await pseudo.get_value()

    async def ensure_tiles_loaded(self) -> None:
        """Load the resource's tiles if none are: from the resource itself,
        else the tile loader (alone, with no fallback), else core's resource
        registry. As TypeScript's ensureTilesLoaded."""
        if self._rust_core.tiles_loaded():
            return
        if self._resource is None and self._registry is not None:
            self._rust_core.load_from_registry(self.resource_id, self._registry)
            return
        resource = self.resource
        if resource is not None and resource.tiles:
            self._rust_core.load_tiles_from_resource(
                json.dumps(
                    {
                        "resourceinstance": resource.resourceinstance.to_dict(),
                        "tiles": [self._tile_to_dict(tile) for tile in resource.tiles],
                    }
                )
            )
            return
        if self._tile_loader is not None:
            tiles = await self._tile_loader(None) or []
            if tiles:
                self._rust_core.append_tiles(
                    json.dumps([tile if isinstance(tile, dict) else self._tile_to_dict(tile) for tile in tiles])
                )
            return
        from .view_models import viewContext

        resource_id = self._rust_core.get_resource_id() or self.resource_id
        registry = viewContext.graphManager.registry if viewContext.graphManager else None
        if resource_id and registry is not None and registry.has_full(resource_id):
            self._rust_core.load_from_registry(resource_id, registry)

    def to_display_json(self, language: Optional[str] = None) -> Any:
        """The resource's tree with display strings in `language` (default:
        the current language): core's, with the model's node configs and the
        resource registry for related resources' names, as TypeScript's
        forDisplayJson passes them."""
        from . import get_current_language, get_graph_json
        from .view_models import viewContext

        node_configs = _alizarin_rust.RustNodeConfigManager()
        node_configs.load_graph_json(get_graph_json(self.model.graph.graphid))
        registry = self._registry
        if registry is None and viewContext.graphManager:
            registry = viewContext.graphManager.registry
        return self._rust_core.to_display_json(node_configs, language or get_current_language(), registry)

    def prune_resource_tiles(self) -> None:
        """Drop the tiles of nodegroups the model doesn't permit. As
        TypeScript's pruneResourceTiles."""
        self._rust_core.prune_resource_tiles()

    def release(self) -> None:
        """Free everything loaded for this resource; the wrapper isn't to be
        used after. As TypeScript's release."""
        self.clear_caches()
        self._pending_edits = []
        self._pending_values = {}
        self._rust_core.release()
        self._resource = None

    def _tile_to_dict(self, tile: StaticTile) -> Dict[str, Any]:
        """
        Convert StaticTile to dictionary for Rust.

        Args:
            tile: The tile to convert

        Returns:
            Dictionary representation
        """
        return {
            "tileid": tile.tileid,
            "nodegroup_id": tile.nodegroup_id,
            "resourceinstance_id": tile.resourceinstance_id,
            "data": tile.data,
            "parenttile_id": tile.parenttile_id,
            "sortorder": tile.sortorder,
            "provisionaledits": getattr(tile, 'provisionaledits', None),
        }


class ResourceInstanceWrapperCore:
    """
    Core functionality for ResourceInstanceWrapper.

    Provides static methods that delegate to Rust implementations.
    """

    @staticmethod
    def matches_semantic_child(
        parent_tile_id: Optional[str],
        parent_nodegroup_id: Optional[str],
        child_node: StaticNode,
        tile: StaticTile,
    ) -> bool:
        """
        Check if a tile/node combination matches as a semantic child.

        Deprecated, and goes next release (it warns): the ORM reads semantic
        children through core, as on WASM and NAPI, which have no equivalent.

        Delegates to Rust implementation via alizarin.matches_semantic_child().

        Args:
            parent_tile_id: Parent tile ID (may be None for root)
            parent_nodegroup_id: Parent nodegroup ID
            child_node: The child node to check
            tile: The tile to check

        Returns:
            True if this is a matching semantic child
        """
        from alizarin import alizarin as alizarin_rust
        import json

        # Serialize node and tile to JSON for Rust binding
        child_node_json = json.dumps(child_node.to_dict())
        tile_json = json.dumps({
            "tileid": tile.tileid,
            "nodegroup_id": tile.nodegroup_id,
            "resourceinstance_id": tile.resourceinstance_id,
            "data": tile.data or {},
            "parenttile_id": tile.parenttile_id,
            "sortorder": tile.sortorder,
            "provisionaledits": getattr(tile, 'provisionaledits', None),
        })

        return alizarin_rust.matches_semantic_child(
            parent_tile_id,
            parent_nodegroup_id,
            child_node_json,
            tile_json,
        )


__all__ = [
    "ResourceInstanceWrapper",
    "ResourceInstanceWrapperCore",
    "GetMeta",
]
