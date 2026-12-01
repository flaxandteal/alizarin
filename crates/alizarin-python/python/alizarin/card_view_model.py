"""
Card traversal: a resource read by its cards, the shape the Arches UI shows,
rather than its node tree. `instance_wrapper.traversal_mode = "card"` makes
the root view model a RootCardViewModel.

The cards are core's (`serialize_root_cards`): each card's slug, its widgets'
node aliases, and each instance's tile. A widget's value is the node view
model on that tile, from the instance wrapper's pseudo cache: the same value
node traversal gives, and assigning it records the same edit, applied by
`commit()`. A card's own details are `_card`, apart from the widgets and
child cards it names. TypeScript's are in js/cardViewModels.ts (`$card`).
"""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any, Dict, List, Optional, Union


@dataclass
class CardInfo:
    """A card's own details, as TypeScript's `$card`."""

    card_id: str
    name: Any
    slug: str
    cardinality: str
    # The card instance's tile, or None if it has none yet (not for a list).
    tile_id: Optional[str] = None
    # The widgets' node aliases, and the child cards, in card order.
    widgets: List[str] = field(default_factory=list)
    cards: List[Any] = field(default_factory=list)


def _wrap_card(wrapper: Any, card: Dict[str, Any], parent_tile_id: Optional[str]) -> Any:
    if card.get("cardinality") == "n":
        return CardListViewModel(wrapper, card)
    return CardViewModel(wrapper, card, parent_tile_id, "1")


def _by_slug(cards: List[Dict[str, Any]], vms: List[Any]) -> Dict[str, Any]:
    """Cards by slug and by card id."""
    index: Dict[str, Any] = {}
    for card, vm in zip(cards, vms):
        if card.get("slug"):
            index[card["slug"]] = vm
        if card.get("card_id"):
            index[card["card_id"]] = vm
    return index


async def _widget_value(wrapper: Any, alias: str, tile_id: Optional[str]) -> Any:
    """The node view model of `alias` on tile `tile_id`: a pending value first."""
    pending = wrapper.pending_value(tile_id, alias)
    if pending is not None:
        return pending[0]
    if tile_id is None:
        return None
    for value in await wrapper.retrieve_pseudo(alias) or []:
        if value.tile is not None and value.tile.tileid == tile_id:
            return await value.get_value()
    return None


class CardViewModel:
    """
    One card, or one instance of a cardinality-n card: its widgets' values
    and its child cards, by node alias and by card slug (or id); its own
    details as `_card`.
    """

    def __init__(self, wrapper: Any, card: Dict[str, Any], parent_tile_id: Optional[str], cardinality: str) -> None:
        tile_id = card.get("tile_id")
        children = card.get("cards") or []
        info = CardInfo(
            card_id=card.get("card_id", ""),
            name=card.get("name"),
            slug=card.get("slug", ""),
            cardinality=cardinality,
            tile_id=tile_id,
            widgets=[w["node_alias"] for w in card.get("widgets") or [] if w.get("node_alias")],
            cards=[_wrap_card(wrapper, child, tile_id) for child in children],
        )
        self.__dict__.update(
            _wrapper=wrapper,
            _parent_tile_id=parent_tile_id,
            _card=info,
            _children=_by_slug(children, info.cards),
        )

    def __getattr__(self, name: str) -> Any:
        if name.startswith("_"):
            raise AttributeError(name)
        if name in self._card.widgets:
            # Awaited, as a semantic child is.
            return _widget_value(self._wrapper, name, self._card.tile_id)
        if name in self._children:
            return self._children[name]
        raise AttributeError(
            f"Card '{self._card.slug}' has no widget or child card '{name}'. "
            f"Available: {', '.join(sorted(set(self._card.widgets) | set(self._children)))}"
        )

    def __setattr__(self, name: str, value: Any) -> None:
        card = self._card
        if name not in card.widgets:
            raise AttributeError(f"Card '{card.slug}' has no widget '{name}'")
        if card.tile_id is not None:
            self._wrapper.record_edit({"op": "set", "tile": card.tile_id, "alias": name, "value": value})
            self._wrapper.set_pending_value(card.tile_id, name, value)
        elif card.cardinality == "n":
            raise ValueError(f"{card.slug} is multi-valued: set values on one of its instances")
        else:
            # No tile yet: core adds it under the parent card's.
            self._wrapper.record_edit({"op": "set", "parent": self._parent_tile_id, "alias": name, "value": value})
            self._wrapper.set_pending_value(None, name, value)

    def __repr__(self) -> str:
        return f"<CardViewModel '{self._card.slug}' widgets={self._card.widgets}>"


class CardListViewModel(list):
    """A cardinality-n card: its instances, each a CardViewModel, in order;
    its own details as `_card`."""

    def __init__(self, wrapper: Any, card: Dict[str, Any]) -> None:
        super().__init__(
            CardViewModel(wrapper, {**card, **instance}, None, "n") for instance in card.get("instances") or []
        )
        self._card = CardInfo(
            card_id=card.get("card_id", ""), name=card.get("name"), slug=card.get("slug", ""), cardinality="n"
        )

    def __repr__(self) -> str:
        return f"<CardListViewModel '{self._card.slug}' instances={len(self)}>"


class RootCardViewModel:
    """The root cards, by slug (or id), and in order (iterate, or `_cards`)."""

    def __init__(self, wrapper: Any, root_cards: List[Dict[str, Any]]) -> None:
        self._cards: List[Union[CardViewModel, CardListViewModel]] = [
            _wrap_card(wrapper, card, None) for card in root_cards
        ]
        self._by_slug = _by_slug(root_cards, self._cards)

    def __getattr__(self, name: str) -> Any:
        if name.startswith("_"):
            raise AttributeError(name)
        if name in self._by_slug:
            return self._by_slug[name]
        raise AttributeError(f"No root card '{name}'. Available: {', '.join(sorted(self._by_slug))}")

    def __iter__(self):
        return iter(self._cards)

    def __len__(self) -> int:
        return len(self._cards)

    def __repr__(self) -> str:
        return f"<RootCardViewModel cards={[card._card.slug for card in self._cards]}>"
