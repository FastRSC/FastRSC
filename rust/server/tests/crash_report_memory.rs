//! A crash report names a panic's frames from the binary's debug information, and keeps none of it after: a process
//! that reports a failure now and then holds no more for it.

use fastrsc_server::host::crash_reports::{Thrown, keep_panic_traces};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Counting;

static LIVE: AtomicUsize = AtomicUsize::new(0);

// SAFETY: System's, with the live bytes counted.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        LIVE.fetch_add(l.size(), Ordering::Relaxed);
        // SAFETY: the caller's.
        unsafe { System.alloc(l) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        // SAFETY: the caller's.
        unsafe { System.dealloc(p, l) }
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        LIVE.fetch_add(size, Ordering::Relaxed);
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        // SAFETY: the caller's.
        unsafe { System.realloc(p, l, size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[inline(never)]
fn a_bug_in_the_game() {
    panic!("a bug");
}

#[test]
fn naming_a_panic_s_frames_keeps_none_of_the_debug_information() {
    keep_panic_traces();
    assert!(std::panic::catch_unwind(a_bug_in_the_game).is_err());
    let t = Thrown::panic("a bug");
    let before = LIVE.load(Ordering::SeqCst);
    let text = t.text();
    let kept = LIVE.load(Ordering::SeqCst).saturating_sub(before + text.len());
    assert!(text.contains("stack backtrace:\n") && text.contains("a_bug_in_the_game"), "{text}");
    assert!(kept < 256 << 10, "naming the frames kept {kept} bytes");
}
