//! What the process's allocator counts, where it counts them: a thread's allocations for the flight recorder's
//! allocation per tick, and the heap's bytes for the metrics endpoint; and content's regions, which free what content
//! made ([`Regions`]). The process installs the counters before any world boots.

use std::sync::OnceLock;

static THREAD_ALLOCATED: OnceLock<fn() -> Option<u64>> = OnceLock::new();
static HEAP: OnceLock<fn() -> Option<Heap>> = OnceLock::new();
static REGIONS: OnceLock<fn() -> Regions> = OnceLock::new();

/// Content's regions so far, every world's together: those kept for their world's life, whose objects stay, and those
/// whose objects went with them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Regions {
    pub kept: u64,
    pub freed: u64,
}

/// Content's count of its regions.
pub fn regions_by(f: fn() -> Regions) {
    let _ = REGIONS.set(f);
}

/// Content's regions; none where no content counts them.
pub fn regions() -> Option<Regions> {
    REGIONS.get().map(|f| f())
}

/// The allocator's heap: the bytes the process holds allocated, and those the allocator has mapped for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heap {
    pub used: u64,
    pub committed: u64,
}

/// The allocator's figures of its heap.
pub fn heap_by(f: fn() -> Option<Heap>) {
    let _ = HEAP.set(f);
}

/// The heap's figures; none where the allocator does not count them.
pub fn heap() -> Option<Heap> {
    HEAP.get().and_then(|f| f())
}

/// The allocator's count of the calling thread's bytes allocated so far.
pub fn counted_by(f: fn() -> Option<u64>) {
    let _ = THREAD_ALLOCATED.set(f);
}

/// The calling thread's bytes allocated so far; none where the allocator does not count them.
pub fn thread_allocated() -> Option<u64> {
    THREAD_ALLOCATED.get().and_then(|f| f())
}
