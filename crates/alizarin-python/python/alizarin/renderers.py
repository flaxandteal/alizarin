"""
Renderers: a resource's values as markdown (or plain values), walking its
view models.

Matches TypeScript js/renderers.ts. The markup for each value is core's
(``render_markdown_fragment``), so both ORMs give the same text; the walk and
the host's URL callbacks are here.
"""

from __future__ import annotations

import inspect
import json
from abc import ABC, abstractmethod
from typing import Any, Awaitable, Callable, Dict, List, Optional, Union

from .alizarin import render_markdown_fragment
from .pseudos import PseudoList
from .semantic import SemanticViewModel
from .view_models import (
    BooleanViewModel,
    ConceptValueViewModel,
    DateViewModel,
    DomainValueViewModel,
    GeoJSONViewModel,
    NonLocalizedStringViewModel,
    NumberViewModel,
    ResourceInstanceViewModel,
    StringViewModel,
    UrlViewModel,
)

Callback = Optional[Callable[[Any], Union[str, Awaitable[str]]]]


async def _resolve(value: Any) -> Any:
    return await value if inspect.isawaitable(value) else value


class Cleanable(str):
    """Rendered markdown, with its plain text as ``__clean`` (as TypeScript's;
    read it with ``getattr(value, "__clean")`` inside a class body)."""

    def __new__(cls, text: str, clean: Optional[str] = None):
        return str.__new__(cls, text)

    def __init__(self, text: str, clean: Optional[str] = None):
        setattr(self, "__clean", clean)


class BaseRenderer(ABC):
    def __init__(self, render_extension: Optional[Callable[[Any, int], Awaitable[Any]]] = None):
        self.render_extension = render_extension

    async def render(self, asset: ResourceInstanceViewModel) -> Any:
        if not asset._i:
            raise ValueError("Cannot render unloaded asset - do you want to await asset.retrieve()?")
        root = await asset._i.get_root_view_model()
        return await self.render_value(root, 0)

    @abstractmethod
    async def render_domain_value(self, value: DomainValueViewModel, depth: int) -> Any: ...

    @abstractmethod
    async def render_date(self, value: DateViewModel, depth: int) -> Any: ...

    @abstractmethod
    async def render_concept_value(self, value: ConceptValueViewModel, depth: int) -> Any: ...

    @abstractmethod
    async def render_resource_reference(self, value: ResourceInstanceViewModel, depth: int) -> Any: ...

    @abstractmethod
    async def render_semantic(self, value: SemanticViewModel, depth: int) -> Any: ...

    @abstractmethod
    async def render_block(self, block: Dict[str, Any], depth: int) -> Any: ...

    @abstractmethod
    async def render_array(self, value: List[Any], depth: int) -> Any: ...

    @abstractmethod
    async def render_string(self, value: str, depth: int) -> Any: ...

    @abstractmethod
    async def render_boolean(self, value: BooleanViewModel, depth: int) -> Any: ...

    @abstractmethod
    async def render_number(self, value: NumberViewModel, depth: int) -> Any: ...

    @abstractmethod
    async def render_url(self, value: UrlViewModel, depth: int) -> Any: ...

    @abstractmethod
    async def render_geo_json(self, value: GeoJSONViewModel, depth: int) -> Any: ...

    async def render_value(self, value: Any, depth: int) -> Any:
        """Each kind of value to its renderer, in TypeScript's order."""
        value = await _resolve(value)
        if value is None:
            return None
        if isinstance(value, DomainValueViewModel):
            return await self.render_domain_value(value, depth)
        if isinstance(value, DateViewModel):
            return await self.render_date(value, depth)
        if isinstance(value, ConceptValueViewModel):
            return await self.render_concept_value(value, depth)
        if isinstance(value, ResourceInstanceViewModel):
            return await self.render_resource_reference(value, depth)
        if isinstance(value, SemanticViewModel):
            return await self.render_semantic(value, depth)
        if isinstance(value, list):
            return await self.render_array(value, depth)
        if isinstance(value, (StringViewModel, NonLocalizedStringViewModel)) or type(value) is str:
            return await self.render_string(value, depth)
        if isinstance(value, BooleanViewModel):
            return await self.render_boolean(value, depth)
        if isinstance(value, NumberViewModel):
            return await self.render_number(value, depth)
        if isinstance(value, GeoJSONViewModel):
            return await self.render_geo_json(value, depth)
        if isinstance(value, UrlViewModel):
            return await self.render_url(value, depth)
        if self.render_extension:
            rendered = await self.render_extension(value, depth)
            if rendered is not None:
                return rendered
        if isinstance(value, str) and hasattr(value, "for_json"):
            # A view model on a string (EDTF, an extension's): its text.
            return str(value)
        if hasattr(value, "get_display"):
            return await _resolve(value.get_display())
        if hasattr(value, "for_json"):
            return await self.render_block(await value.for_json(), depth)
        if isinstance(value, dict):
            return await self.render_block(value, depth)
        return value


class Renderer(BaseRenderer):
    async def render_domain_value(self, value: DomainValueViewModel, depth: int) -> Any:
        return value

    async def render_string(self, value: str, depth: int) -> Any:
        return f"{value}"

    async def render_number(self, value: NumberViewModel, depth: int) -> Any:
        return f"{value}"

    async def render_boolean(self, value: BooleanViewModel, depth: int) -> Any:
        return str(value)

    async def render_date(self, value: DateViewModel, depth: int) -> Any:
        return value

    async def render_concept_value(self, value: ConceptValueViewModel, depth: int) -> Any:
        return value

    async def render_resource_reference(self, value: ResourceInstanceViewModel, depth: int) -> Any:
        return value

    async def render_semantic(self, value: SemanticViewModel, depth: int) -> Any:
        return await self.render_block(await value.to_object(), depth)

    async def render_url(self, value: UrlViewModel, depth: int) -> Any:
        return value

    async def render_geo_json(self, value: GeoJSONViewModel, depth: int) -> Any:
        return await value.for_json()

    async def render_block(self, block: Dict[str, Any], depth: int) -> Any:
        return {key: await self.render_value(value, depth + 1) for key, value in block.items()}

    async def render_array(self, value: List[Any], depth: int) -> Any:
        return [await self.render_value(item, depth + 1) for item in value]


class MarkdownRenderer(Renderer):
    """Values as markdown with inline HTML; each callback (sync or async)
    gives a value's link, or None for none."""

    def __init__(
        self,
        concept_value_to_url: Callback = None,
        date_to_text: Callback = None,
        domain_value_to_url: Callback = None,
        resource_reference_to_url: Callback = None,
        geojson_to_url: Callback = None,
        node_to_url: Callback = None,
        extension_to_markdown: Optional[Callable[[Any, int], Awaitable[Any]]] = None,
    ):
        super().__init__(extension_to_markdown)
        self.concept_value_to_url = concept_value_to_url
        self.date_to_text = date_to_text
        self.domain_value_to_url = domain_value_to_url
        self.resource_reference_to_url = resource_reference_to_url
        self.geojson_to_url = geojson_to_url
        self.node_to_url = node_to_url

    @staticmethod
    def _fragment(**fragment: Any) -> Cleanable:
        rendered = render_markdown_fragment(json.dumps(fragment))
        return Cleanable(rendered["text"], rendered["clean"])

    @staticmethod
    async def _url(callback: Callback, value: Any) -> Optional[str]:
        return (await _resolve(callback(value)) or None) if callback else None

    async def render_url(self, value: UrlViewModel, depth: int) -> Any:
        return self._fragment(kind="url", text=f"{value}", href=value.href())

    async def render_domain_value(self, domain_value: DomainValueViewModel, depth: int) -> Any:
        value = await _resolve(domain_value.getValue())
        return self._fragment(
            kind="domain_value", id=value.id, text=str(value),
            url=await self._url(self.domain_value_to_url, domain_value), clean=str(domain_value),
        )

    async def render_date(self, date: DateViewModel, depth: int) -> Any:
        text = await _resolve(self.date_to_text(date)) if self.date_to_text else await date.for_json()
        return self._fragment(kind="date", text=text)

    async def render_concept_value(self, concept_value: ConceptValueViewModel, depth: int) -> Any:
        value = await _resolve(concept_value.getValue())
        concept = getattr(value, "_concept", None)
        return self._fragment(
            kind="concept_value", id=value.id, text=value.value,
            url=await self._url(self.concept_value_to_url, concept_value),
            concept_id=concept.id if concept else getattr(value, "_concept_id", None),
            concept_source=concept.source if concept else None,
            clean=str(concept_value),
        )

    async def render_resource_reference(self, rivm: ResourceInstanceViewModel, depth: int) -> Any:
        value = await rivm.for_json(False)
        return self._fragment(
            kind="resource_reference", id=value["id"], graph_id=value.get("graphId") or "",
            title=value.get("title") or value.get("type") or "Resource",
            url=await self._url(self.resource_reference_to_url, rivm), clean=str(rivm),
        )

    async def render_geo_json(self, geojson: GeoJSONViewModel, depth: int) -> Any:
        label = str(geojson)
        url = await self._url(self.geojson_to_url, geojson)
        if url:
            return self._fragment(kind="geojson", label=label, url=url)
        return await geojson.for_json()


class FlatMarkdownRenderer(MarkdownRenderer):
    """Semantic nodes as nested markdown lists of each child's name, alias and value."""

    async def render_semantic(self, vm: SemanticViewModel, depth: int) -> Any:
        node = vm._SemanticViewModel__node
        model = vm._SemanticViewModel__parent_wkri._i.model
        block = await super().render_semantic(vm, depth)
        entries = []
        for key, value in block.items():
            child = model.get_node_object_from_alias(key)
            entries.append({
                "name": child.name,
                "url": self.node_to_url(child) if self.node_to_url else None,
                "alias": child.alias,
                # Text as is; anything else (a GeoJSON without a URL) as JSON.
                "value": value if isinstance(value, str) else (
                    json.dumps(value, separators=(",", ":"), ensure_ascii=False)
                    if isinstance(value, (dict, list)) else _js_text(value)
                ),
            })
        return render_markdown_fragment(json.dumps({
            "kind": "flat_semantic", "node_name": node.name, "entries": entries,
        }))["text"]

    async def render_array(self, value: List[Any], depth: int) -> Any:
        rows = await super().render_array(value, depth)
        # A nodegroup's list of values, one per line; a list node's, inline.
        if type(value) is list or isinstance(value, PseudoList):
            return "\n".join(f"{row}" for row in rows)
        return ", ".join(f"{row}" for row in rows)

    async def render_string(self, value: str, depth: int) -> Any:
        if "\n" in value:
            return "\n    " + "\n    ".join(value.split("\n"))
        return value


def _js_text(value: Any) -> str:
    """A plain value as JavaScript's template literal writes it."""
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "true" if value else "false"
    return str(value)


__all__ = ["Cleanable", "BaseRenderer", "Renderer", "MarkdownRenderer", "FlatMarkdownRenderer"]
