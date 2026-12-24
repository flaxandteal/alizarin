//! Alizarin datetime extension (Python binding): capsules over the
//! `duration` and `relative-time` handlers' `TypeHandlerInfo`s, both in
//! `alizarin-datetime-core`, shared with the napi binding.

#[cfg(feature = "pyo3-ext")]
mod python_module {
    use std::ffi::c_void;

    use pyo3::types::{PyCapsule, PyModule, PyModuleMethods};
    use pyo3::{pyfunction, pymodule, wrap_pyfunction, Bound, Py, PyErr, PyResult, Python};

    /// A capsule over a `'static` pointer, under a `'static`, null-terminated
    /// name (`PyCapsule_New` does not copy it).
    fn capsule(py: Python<'_>, ptr: *const c_void, name: &'static [u8]) -> PyResult<Py<PyCapsule>> {
        // SAFETY: `ptr` is to the extension's static info and `name` is
        // 'static and null-terminated.
        unsafe {
            let capsule = pyo3::ffi::PyCapsule_New(
                ptr as *mut c_void,
                name.as_ptr() as *const std::os::raw::c_char,
                None,
            );
            if capsule.is_null() {
                return Err(PyErr::fetch(py));
            }
            Ok(Bound::from_owned_ptr(py, capsule)
                .cast_into_unchecked::<PyCapsule>()
                .unbind())
        }
    }

    /// The `duration` handler's capsule, for `alizarin.register_extension_handler`.
    #[pyfunction]
    pub fn get_duration_handler_capsule(py: Python<'_>) -> PyResult<Py<PyCapsule>> {
        capsule(
            py,
            alizarin_datetime_core::c_abi::duration_handler_type_info() as *const c_void,
            b"alizarin_datetime.duration\0",
        )
    }

    /// The `relative-time` handler's capsule, for `alizarin.register_extension_handler`.
    #[pyfunction]
    pub fn get_relative_time_handler_capsule(py: Python<'_>) -> PyResult<Py<PyCapsule>> {
        capsule(
            py,
            alizarin_datetime_core::c_abi::relative_time_handler_type_info() as *const c_void,
            b"alizarin_datetime.relative_time\0",
        )
    }

    #[pymodule(gil_used = true)]
    pub fn _rust(m: &Bound<'_, PyModule>) -> PyResult<()> {
        m.add_function(wrap_pyfunction!(get_duration_handler_capsule, m)?)?;
        m.add_function(wrap_pyfunction!(get_relative_time_handler_capsule, m)?)?;
        Ok(())
    }
}
