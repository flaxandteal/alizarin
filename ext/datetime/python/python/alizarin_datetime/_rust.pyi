# The native module's stub, written by hand. tests/test_native_stub.py
# checks its names and parameters against the build
# (scripts/guards/ext_python_stubs.py).

def get_duration_handler_capsule() -> object:
    """The `duration` handler's capsule, for `alizarin.register_extension_handler`."""

def get_relative_time_handler_capsule() -> object:
    """The `relative-time` handler's capsule, for `alizarin.register_extension_handler`."""
