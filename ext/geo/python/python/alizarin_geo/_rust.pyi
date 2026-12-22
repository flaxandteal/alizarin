# The native module's stub, written by hand. tests/test_native_stub.py
# checks its names and parameters against the build
# (scripts/guards/ext_python_stubs.py).

def get_geo_handler_capsule() -> object:
    """The `geojson-feature-collection` type handler's capsule, for
    `alizarin.register_extension_handler`."""

def get_utm_derive_capsule() -> object:
    """The UTM derive provider's capsule, for `alizarin.register_derive_provider`."""

def set_coord_limit(limit: int | None) -> None:
    """Set the maximum coordinate count per feature collection, or None to
    disable the check."""

def get_coord_limit() -> int | None:
    """The current coordinate limit, or None if the check is disabled."""

def reset_coord_limit() -> None:
    """Reset the coordinate limit to its default (1500)."""
