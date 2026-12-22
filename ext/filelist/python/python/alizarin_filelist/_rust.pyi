# The native module's stub, written by hand. tests/test_native_stub.py
# checks its names and parameters against the build
# (scripts/guards/ext_python_stubs.py).

def get_filelist_handler_capsule() -> object:
    """The `file-list` type handler's capsule, for `alizarin.register_extension_handler`."""
