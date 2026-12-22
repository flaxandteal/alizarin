# The native module's stub, written by hand. tests/test_native_stub.py
# checks its names and parameters against the build
# (scripts/guards/ext_python_stubs.py).

def set_clm_base_uri(uri: str) -> None: ...
def get_clm_base_uri() -> str | None: ...
def clear_clm_base_uri() -> None: ...
def build_item_uri(item_id: str) -> str:
    """Build a reference item URI from a UUID, using the configured base or the
    process-wide default. Raises ValueError on a malformed UUID."""

def get_reference_handler_capsule() -> object:
    """The `reference` type handler's capsule, for `alizarin.register_extension_handler`."""

def get_reference_change_collection_capsule() -> object:
    """The `clm.reference_change_collection` mutation's capsule."""
