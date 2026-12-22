# The native module's stub, written by hand. tests/test_native_stub.py
# checks its names and parameters against the build
# (scripts/guards/ext_python_stubs.py).

def get_linked_text_handler_capsule() -> object:
    """The handler's capsule, for `alizarin.register_extension_handler`."""

def get_linked_text_derive_capsule() -> object:
    """The render Derive function's capsule, for `alizarin.register_derive_provider`."""
