//! Writes the type stub of alizarin's native module,
//! python/alizarin/alizarin.pyi, from the `gen_stub_*` attributes:
//! `cargo run --bin stub_gen` in crates/alizarin-python (see
//! scripts/guards/python_stubs.py, which sets up the interpreter).
//!
//! pyo3-stub-gen writes a dotted module (`alizarin.alizarin`) as a package,
//! `alizarin/alizarin/__init__.pyi`; the module is a file beside the
//! package's Python, so the stub is moved to `alizarin/alizarin.pyi`.

use std::path::Path;

fn main() -> pyo3_stub_gen::Result<()> {
    alizarin::stub_info()?.generate()?;
    let python = Path::new(env!("CARGO_MANIFEST_DIR")).join("python/alizarin");
    let written = python.join("alizarin/__init__.pyi");
    std::fs::rename(&written, python.join("alizarin.pyi"))?;
    std::fs::remove_dir(python.join("alizarin"))?;
    Ok(())
}
