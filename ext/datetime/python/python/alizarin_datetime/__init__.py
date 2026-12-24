"""
Alizarin datetime extension.

Registers handlers for the ``duration`` and ``relative-time`` datatypes: a
length of time, and a position counted from a named epoch. Both are held as
whole ticks on the node's scale (its config's ``unit`` and ``precision``), and
read and shown as ISO 8601 durations.

Usage:
    >>> import alizarin_datetime  # registers both

Registration is over the C ABI, guarded by the extension ABI handshake.
"""

from __future__ import annotations

__version__ = "0.1.0"


def _register_rust_handlers() -> bool:
    """Register both handlers with alizarin.

    Returns True if successful, False if the Rust extension or alizarin's
    registration hook is unavailable.
    """
    try:
        from . import _rust as rust_ext

        import alizarin
        if getattr(alizarin, "register_extension_handler", None) is None:
            return False

        alizarin.register_extension_handler(rust_ext.get_duration_handler_capsule())
        alizarin.register_extension_handler(rust_ext.get_relative_time_handler_capsule())
        return True
    except ImportError:
        # Rust extension not built yet.
        return False
    except Exception as e:
        raise RuntimeError(f"Failed to register the datetime Rust handlers: {e}") from e


# Auto-register on import.
_rust_available = _register_rust_handlers()


__all__ = ["__version__"]
