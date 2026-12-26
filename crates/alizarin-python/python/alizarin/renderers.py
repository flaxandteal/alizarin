"""
Markdown renderers: thin wrappers over core's (``render_markdown`` /
``render_flat_markdown`` on a resource), as TypeScript's js/renderers.ts.
Core serialises the resource, or a view model's subtree, as a render tree
and renders it; links come from URL templates, then one batched callback.
"""

from __future__ import annotations

import inspect
from typing import Any, Callable, Dict, List, Optional, Tuple

from .pseudos import PseudoList, PseudoValue
from .semantic import SemanticViewModel
from .view_models import ResourceInstanceViewModel

LinkCallback = Callable[[List[Dict[str, Any]]], List[Optional[str]]]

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
    ``max_depth``, ``language``, ``format_dates``, ``resource_id``);
    ``link_callback`` answers, in one call, the links no template gives."""

    def __init__(self, link_callback: Optional[LinkCallback] = None, **options: Any):
        removed = [key for key in _REMOVED_CALLBACKS if key in options]
        if removed:
            raise TypeError(
                f"MarkdownRenderer no longer takes {', '.join(removed)}: give URL templates "
                "(templates) and one link_callback over plain requests instead (see the 2.0 "
                "CHANGELOG)"
            )
        self._link_callback = link_callback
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
        return _to_cleanables(await resource.render_markdown(request, self._link_callback))


class FlatMarkdownRenderer(MarkdownRenderer):
    """A resource as one markdown block: each semantic node its name, then
    each child's name (linked by the ``node`` template or callback), alias
    and value."""

    async def _render_selected(self, resource: Any, request: Dict[str, Any]) -> Any:
        return await resource.render_flat_markdown(request, self._link_callback)


__all__ = ["Cleanable", "MarkdownRenderer", "FlatMarkdownRenderer"]
