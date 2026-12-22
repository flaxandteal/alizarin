# The native module's stub, written by hand. tests/test_native_stub.py
# checks its names and parameters against the build
# (scripts/guards/ext_python_stubs.py).

from collections.abc import Sequence
from typing import Any, TypedDict

class PgCopyBatch(TypedDict):
    tiles_copy: str
    resources_copy: str
    errors: list[Any]
    error_count: int

def batch_trees_to_pg_copy(
    trees_json: str,
    graph_id: str,
    graph_publication_id: str | None = None,
    lifecycle_state_id: str | None = None,
    created_time: str | None = None,
    from_camel: bool = False,
    strict: bool = True,
    id_keys: Sequence[str] | None = None,
    resolve_markers: bool = True,
    random_ids: bool = False,
) -> PgCopyBatch:
    """Convert a batch of trees to PostgreSQL COPY text for the tiles and
    resource-instance tables, through alizarin's `batch_trees_to_row_sink`."""
