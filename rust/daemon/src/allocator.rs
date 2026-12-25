//! The process's allocator: the system's, or jemalloc or mimalloc as a feature of the build names it. With jemalloc
//! each thread's bytes allocated so far are read for the flight recorder's ticks ([`install`]). Content's count of
//! its regions goes to the metrics endpoint with whichever allocator.

#[cfg(all(feature = "jemalloc", feature = "mimalloc"))]
compile_error!("one allocator: jemalloc or mimalloc");

#[cfg(feature = "jemalloc")]
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// The allocator's name, for the boot's log.
pub const NAME: &str = if cfg!(feature = "jemalloc") {
    "jemalloc"
} else if cfg!(feature = "mimalloc") {
    "mimalloc"
} else {
    "system"
};

/// The calling thread's bytes allocated so far, where the allocator counts them.
#[cfg(feature = "jemalloc")]
fn thread_allocated() -> Option<u64> {
    tikv_jemalloc_ctl::thread::allocatedp::read().ok().map(|p| p.get())
}

/// jemalloc's heap after its statistics are refreshed: `stats.allocated`, and `stats.mapped`, which holds it.
#[cfg(feature = "jemalloc")]
fn heap() -> Option<fastrsc_server::host::allocations::Heap> {
    tikv_jemalloc_ctl::epoch::advance().ok()?;
    let used = tikv_jemalloc_ctl::stats::allocated::read().ok()?;
    let committed = tikv_jemalloc_ctl::stats::mapped::read().ok()?;
    Some(fastrsc_server::host::allocations::Heap { used: used as u64, committed: committed as u64 })
}

/// Content's regions, kept and freed.
fn regions() -> fastrsc_server::host::allocations::Regions {
    let (kept, freed) = fastrsc_content_api::regions::stats();
    fastrsc_server::host::allocations::Regions { kept, freed }
}

/// Hands the server what the allocator and content count: once, before any world boots.
pub fn install() {
    fastrsc_server::host::allocations::regions_by(regions);
    #[cfg(feature = "jemalloc")]
    {
        fastrsc_server::host::allocations::counted_by(thread_allocated);
        fastrsc_server::host::allocations::heap_by(heap);
    }
}
