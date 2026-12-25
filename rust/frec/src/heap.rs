//! jemalloc's heap profile, written on demand: `prof.dump` to a file `jeprof` reads. Only a build whose allocator is
//! jemalloc with `prof:true` in its malloc_conf has one.

/// Writes the heap profile to `path`.
pub fn dump(path: &str) -> Result<(), String> {
    let c = std::ffi::CString::new(path).map_err(|e| e.to_string())?;
    // SAFETY: prof.dump takes a pointer to a NUL-terminated path, which `c` holds until the call returns.
    let dumped = unsafe { tikv_jemalloc_ctl::raw::write(b"prof.dump\0", c.as_ptr()) };
    dumped.map_err(|e| format!("prof.dump: {e} (a build with heap profiling, `prof:true` in its malloc_conf, dumps)"))
}
