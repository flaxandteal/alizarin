"""
Renderers: thin wrappers over core's (``render_markdown`` /
``render_flat_markdown`` / ``render_elements`` on a resource), as
TypeScript's js/renderers.ts.
Core serialises the resource, or a view model's subtree, as a render tree
and renders it; links come from URL templates. To change a value's link or
markup, edit the tree (``edit_tree``): set a leaf's ``url``, change its
``text``, or replace it with ``{"@kind": "markup", "text", "clean"}``.
"""

from __future__ import annotations

import inspect
import json
from typing import Any, Callable, Dict, Optional, Tuple

from .pseudos import PseudoList, PseudoValue
from .semantic import SemanticViewModel
from .view_models import ResourceInstanceViewModel

# The render tree before it is rendered, changed however the consumer likes
# (sync or async), with the request: the tree to render.
EditTree = Callable[[Any, Dict[str, Any]], Any]

# The view-model callbacks the renderers took before core rendered.
_REMOVED_CALLBACKS = (
    "concept_value_to_url", "date_to_text", "domain_value_to_url",
    "resource_reference_to_url", "geojson_to_url", "node_to_url", "extension_to_markdown",
)


async def _resolve(value: Any) -> Any:
    return await value if inspect.isawaitable(value) else value


def _parent_pseudo(vm: Any) -> Any:
    """A view model's parent pseudo, under its class's mangled name (as
    view_models._set_parent_pseudo sets it)."""
    for cls in type(vm).__mro__:
        for name in (f"_{cls.__name__}__parentPseudo", f"_{cls.__name__}__parent_pseudo"):
            if hasattr(vm, name):
                return getattr(vm, name)
    return None


def _selector(value: Any) -> Optional[Tuple[Any, Optional[str], Optional[str]]]:
    """A view model's resource, and its node and tile, for a subtree render."""
    def tile_id(tile: Any) -> Optional[str]:
        return getattr(tile, "tileid", None) if tile is not None else None

    if isinstance(value, SemanticViewModel):
        wkri = value._SemanticViewModel__parent_wkri
        node = value._SemanticViewModel__node
        if wkri is None:
            return None
        return wkri, node.alias or node.nodeid, tile_id(value._SemanticViewModel__tile)
    if isinstance(value, PseudoList):
        return (value._parent_wkri, value.alias, None) if value._parent_wkri else None
    # A value (a related resource's view model too) by the pseudo holding it.
    pseudo = value if isinstance(value, PseudoValue) else _parent_pseudo(value)
    if pseudo is not None and getattr(pseudo, "_parent_wkri", None) is not None:
        return pseudo._parent_wkri, pseudo.node.alias or pseudo.node.nodeid, tile_id(pseudo.tile)
    if isinstance(value, ResourceInstanceViewModel):
        return value, None, None
    return None


def _to_cleanables(rendered: Any) -> Any:
    """Core's ``{text, clean}`` fragments as Cleanables, in the tree's shape."""
    if isinstance(rendered, list):
        return [_to_cleanables(item) for item in rendered]
    if isinstance(rendered, dict):
        if isinstance(rendered.get("text"), str) and isinstance(rendered.get("clean"), str):
            return Cleanable(rendered["text"], rendered["clean"])
        return {key: _to_cleanables(value) for key, value in rendered.items()}
    return rendered


class Cleanable(str):
    """Rendered markdown, with its plain text as ``__clean`` (as TypeScript's;
    read it with ``getattr(value, "__clean")`` inside a class body)."""

    def __new__(cls, text: str, clean: Optional[str] = None):
        return str.__new__(cls, text)

    def __init__(self, text: str, clean: Optional[str] = None):
        setattr(self, "__clean", clean)


class MarkdownRenderer:
    """A resource as markdown in its tree's shape: each node by alias, each
    value a Cleanable (its plain text as ``__clean``), a node's own value
    beside its children's under ``"_"``.

    ``options`` is a render request without its start node (``templates``,
    ``max_depth``, ``language``, ``resource_id``); ``edit_tree`` gets the
    render tree first and gives back the tree to render."""

    #: What it renders as: "markdown" in the tree's shape, "flat_markdown"
    #: (one block) or "elements".
    format = "markdown"

    def __init__(self, edit_tree: Optional[EditTree] = None, **options: Any):
        removed = [key for key in _REMOVED_CALLBACKS if key in options]
        if removed:
            raise TypeError(
                f"MarkdownRenderer no longer takes {', '.join(removed)}: give URL templates "
                "(templates), or change links and markup in the render tree (edit_tree) "
                "instead (see the 2.0 CHANGELOG)"
            )
        self._edit_tree = edit_tree
        self.options = options

    async def render(self, target: Any) -> Any:
        """A resource, or a view model's subtree (a semantic node, a value)."""
        return await self.render_value(target)

    async def render_value(self, value: Any, depth: int = 0) -> Any:
        """As render; any other value as its text. (``depth`` is unused.)"""
        value = await _resolve(value)
        if value is None:
            return None
        selector = _selector(value)
        if selector is None:
            if isinstance(value, list):
                return [await self.render_value(item) for item in value]
            return str(value)
        resource, node, tile = selector
        request = {**self.options, "node": node, "tile": tile}
        return await self._render_selected(resource, request)

    async def _render_selected(self, resource: Any, request: Dict[str, Any]) -> Any:
        if self._edit_tree is None:
            if self.format == "flat_markdown":
                return await resource.render_flat_markdown(request)
            if self.format == "elements":
                return await resource.render_elements(request)
            return _to_cleanables(await resource.render_markdown(request))
        # What the resource's own render fills in (its language and, for
        # GeoJSON links and the elements, its id), so an edited tree renders
        # as an unedited one would.
        from . import get_current_language

        full = dict(request)
        full.setdefault("language", get_current_language())
        if "resource_id" not in full and "resourceId" not in full:
            full["resource_id"] = resource.id
        tree = await _resolve(self._edit_tree(await resource.to_render_json(request), full))
        graph_id = resource.__.wkrm.graph_id
        if self.format == "elements":
            return render_elements_tree(tree, graph_id, full)
        flat = self.format == "flat_markdown"
        rendered = render_markdown_tree(tree, graph_id, full, flat=flat)
        return rendered if flat else _to_cleanables(rendered)


class FlatMarkdownRenderer(MarkdownRenderer):
    """A resource as one markdown block: each semantic node its name, then
    each child's name (linked by the ``node`` template), alias and value."""

    format = "flat_markdown"


class ElementsRenderer(MarkdownRenderer):
    """A resource as custom elements, one str, well-formed XML and HTML both
    (``<az-resource>``, ``<az-node alias name>``, ``<az-concept-value id
    href>``, ...): define them as web components, transform them as XML, or
    show them undefined, when they read as text and links.
    ``element_prefix`` for another prefix; ``edit_tree`` as for the markdown
    renderers."""

    format = "elements"


def render_markdown_tree(
    tree: Any, graph_id: str, options: Optional[Dict[str, Any]] = None, flat: bool = False
) -> Any:
    """A render tree (as ``to_render_json`` gives it, edited or not) of a
    resource of registered graph ``graph_id``, rendered by core: markdown in
    its shape, or ``flat`` as FlatMarkdownRenderer's one block. A leaf's own
    ``url`` wins over its template; a markup leaf is output as given. As
    TypeScript's renderMarkdownTree."""
    from . import alizarin as _rust

    tree_json = tree if isinstance(tree, str) else json.dumps(tree)
    render = _rust.render_flat_markdown_tree if flat else _rust.render_markdown_tree
    return render(tree_json, graph_id, options)


def render_elements_tree(tree: Any, graph_id: str, options: Optional[Dict[str, Any]] = None) -> str:
    """As ``render_markdown_tree``, as custom elements: one str, well-formed
    XML and HTML both (``options["element_prefix"]`` for another prefix). As
    TypeScript's renderElementsTree."""
    from . import alizarin as _rust

    tree_json = tree if isinstance(tree, str) else json.dumps(tree)
    rendered: str = _rust.render_elements_tree(tree_json, graph_id, options)
    return rendered


async def render_resource(
    resource: Any, graph_id: str, options: Optional[Dict[str, Any]] = None
) -> Any:
    """A resource's JSON (``{resourceinstance, tiles}``) of registered graph
    ``graph_id`` (plain or layered) rendered by core with no model or view
    model: ``options["format"]`` ``tree`` (default), ``markdown``,
    ``flat_markdown``, ``elements`` or ``value``, the rest a render request (language
    default the current one). As TypeScript's renderers.renderResource."""
    from . import alizarin as _rust
    from . import get_current_language
    from .rdm import RDM
    from .view_models import viewContext

    await RDM.add_to_global_cache()
    options = dict(options or {})
    options.setdefault("language", get_current_language())
    registry = viewContext.graphManager.registry if viewContext.graphManager else None
    resource_json = resource if isinstance(resource, str) else json.dumps(resource)
    return _rust.render_resource(resource_json, graph_id, options, registry)


__all__ = [
    "Cleanable", "MarkdownRenderer", "FlatMarkdownRenderer", "ElementsRenderer",
    "render_markdown_tree", "render_elements_tree", "render_resource",
]
