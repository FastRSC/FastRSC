//! The engine's monotonic clock, in ns from any origin, which times what a tick's parts took and nothing they decide:
//! a native host's `Instant`, and a WebAssembly host's own, which has no clock of its own (wasm32's `Instant` panics),
//! the module's import `clock.now_ms` (the lab's page's `performance.now`).

#[cfg(not(target_arch = "wasm32"))]
pub fn now_ns() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_nanos() as u64
}

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "clock")]
unsafe extern "C" {
    /// The host's monotonic clock, in ms.
    fn now_ms() -> f64;
}

#[cfg(target_arch = "wasm32")]
pub fn now_ns() -> u64 {
    // SAFETY: an import of no arguments.
    (unsafe { now_ms() } * 1e6) as u64
}
