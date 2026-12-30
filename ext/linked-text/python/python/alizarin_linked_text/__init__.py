"""
Alizarin linked-text extension.

Registers a handler for the ``linked-text`` datatype: translatable text with
links to other resources, ``[[model/key|label]]``, and embedded values of the
resource's own nodes, ``{{#path}}`` (absolute) or ``{{#.path}}`` (from the
node down). It also registers the ``linked-text`` Derive function, which
renders such a node for a reader into a ``string`` node, in ``on_render`` mode.

Usage:
    >>> import alizarin_linked_text  # registers both

Registration is over the C ABI, guarded by the extension ABI handshake.
"""

from __future__ import annotations

__version__ = "0.1.0"


def _register_rust_handler() -> bool:
    """Register the handler and the render Derive function with alizarin.

    Returns True if successful, False if the Rust extension or alizarin's
    registration hooks are unavailable.
    """
    try:
        from . import _rust as rust_ext

        import alizarin
        if getattr(alizarin, "register_extension_handler", None) is None:
            return False

        alizarin.register_extension_handler(rust_ext.get_linked_text_handler_capsule())
        if hasattr(alizarin, "register_derive_provider"):
            alizarin.register_derive_provider(rust_ext.get_linked_text_derive_capsule())
        return True
    except ImportError:
        # Rust extension not built yet.
        return False
    except Exception as e:
        raise RuntimeError(f"Failed to register linked-text Rust handler: {e}") from e


def _register_view_model() -> None:
    """A value is a ``string``'s shape (texts by language), so it reads as one,
    as in @alizarin/linked-text. Done whether or not the Rust extension is
    built: view models are the ORM's."""
    from alizarin.view_models import CUSTOM_DATATYPES

    CUSTOM_DATATYPES["linked-text"] = "string"


# Auto-register on import.
_register_view_model()
_rust_available = _register_rust_handler()


__all__ = ["__version__"]
