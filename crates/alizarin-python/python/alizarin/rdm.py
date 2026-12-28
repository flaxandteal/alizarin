"""
Reference data for the ORM's concept view models: collections by id, as
TypeScript's ReferenceDataManager (js/rdm.ts).

A collection added here (``RDM.add_collection``) is used as it is. Any other
id resolves through core's global RDM cache, where Python loads collections
(``set_global_rdm_cache``, the ``add_*_to_global_cache`` functions), so a
concept reads with the labels core serialises it with.
"""

from __future__ import annotations

import json
from typing import Any, Dict, List, Optional, Union

from .alizarin import (
    add_to_global_rdm_cache_from_skos_json,
    collections_for_tree,
    global_rdm_concept_pref_label,
    global_rdm_get_parent_id,
    global_rdm_has_collection,
    global_rdm_lookup_value,
)
from .static_types import StaticValue


def _static_value(found: Optional[Dict[str, Any]]) -> Optional[StaticValue]:
    if not found:
        return None
    return StaticValue(id=found["id"], value=found["value"], _concept_id=found.get("conceptId"))


def _skos_dict(collection: Any) -> Dict[str, Any]:
    """A StaticCollection as Alizarin's collection JSON (core's SkosCollection),
    as TypeScript's stringifies. (dataclasses.asdict would follow each value's
    link back to its concept.)"""

    def values(by_lang: Dict[str, Any]) -> Dict[str, Any]:
        return {lang: value.to_dict() for lang, value in by_lang.items()}

    def value_lists(by_lang: Dict[str, Any]) -> Dict[str, Any]:
        return {lang: [value.to_dict() for value in vals] for lang, vals in by_lang.items()}

    def concept(c: Any) -> Dict[str, Any]:
        return {
            "id": c.id,
            "prefLabels": values(c.prefLabels),
            "altLabels": value_lists(c.altLabels),
            "hiddenLabels": value_lists(c.hiddenLabels),
            "scopeNotes": value_lists(c.scopeNotes),
            "definitions": value_lists(c.definitions),
            "source": c.source,
            "sortOrder": c.sortOrder,
            "children": [concept(child) for child in c.children] if c.children else None,
        }

    return {
        "id": collection.id,
        "uri": collection.uri,
        "prefLabels": values(collection.prefLabels),
        "altLabels": value_lists(collection.altLabels),
        "scopeNotes": values(collection.scopeNotes),
        "nodeType": collection.nodeType,
        "concepts": {cid: concept(c) for cid, c in collection.concepts.items()},
    }


class CoreCollection:
    """A collection in core's global RDM cache, looked up there in place."""

    def __init__(self, collection_id: str):
        self.id = collection_id

    def get_concept_value(self, value_id: str) -> Optional[StaticValue]:
        """The value `value_id`, with its concept's id, or None."""
        return _static_value(global_rdm_lookup_value(self.id, value_id))

    def get_parent_id(self, concept_id: str) -> Optional[str]:
        """The parent of concept `concept_id`, or None at the top."""
        return global_rdm_get_parent_id(self.id, concept_id)

    def get_pref_label(self, concept_id: str, language: str = "en") -> Optional[StaticValue]:
        """Concept `concept_id`'s preferred label in `language` (else its first)."""
        return _static_value(global_rdm_concept_pref_label(self.id, concept_id, language))


class ReferenceDataManager:
    """Collections by id: those added here, else core's global RDM cache."""

    def __init__(self) -> None:
        self._collections: Dict[str, Any] = {}

    def add_collection(self, collection: Any) -> None:
        """Use `collection` (a StaticCollection) for its id."""
        self._collections[collection.id] = collection

    def has_collection(self, collection_id: str) -> bool:
        return collection_id in self._collections or global_rdm_has_collection(collection_id)

    def clear(self) -> None:
        """Forget the collections added here (core's cache is untouched)."""
        self._collections.clear()

    async def retrieve_collection(self, collection_id: str) -> Any:
        """The collection `collection_id`, as added here or in core's cache."""
        if collection_id in self._collections:
            return self._collections[collection_id]
        if global_rdm_has_collection(collection_id):
            return CoreCollection(collection_id)
        raise KeyError(
            f"Collection {collection_id} not found: add it with RDM.add_collection, "
            "or load it into core's RDM cache (set_global_rdm_cache)"
        )

    async def load_collections_for_tree(
        self, tree: Union[Dict[str, Any], str], graph_id: str
    ) -> List[str]:
        """Load the collections a tree's values are looked up in, before tree
        to tiles reads it: each resolvable node's collection (extension
        datatypes included) where the tree has a value, against registered
        graph `graph_id`. Those not yet in core's global RDM cache are
        retrieved, as `retrieve_collection` does (KeyError for one not added
        here), and added to it. The ids the tree needs, sorted. As
        TypeScript's `RDM.loadCollectionsForTree`."""
        tree_json = tree if isinstance(tree, str) else json.dumps(tree)
        ids: List[str] = collections_for_tree(tree_json, graph_id)
        missing = [cid for cid in ids if not global_rdm_has_collection(cid)]
        collections = [await self.retrieve_collection(cid) for cid in missing]
        if collections:
            add_to_global_rdm_cache_from_skos_json(json.dumps([_skos_dict(c) for c in collections]))
        return ids

    async def add_to_global_cache(self) -> None:
        """Put every collection added here that core's global RDM cache
        doesn't hold yet into it, for core's own lookups (its renderers, as
        `load_collections_for_tree` does for tree to tiles). As TypeScript's
        `RDM.addToGlobalCache`."""
        missing = [c for cid, c in self._collections.items() if not global_rdm_has_collection(cid)]
        if missing:
            add_to_global_rdm_cache_from_skos_json(json.dumps([_skos_dict(c) for c in missing]))

    # TypeScript's names, as the view models were written with them.
    addCollection = add_collection
    hasCollection = has_collection
    retrieveCollection = retrieve_collection
    loadCollectionsForTree = load_collections_for_tree


RDM = ReferenceDataManager()
