//! The room a thread's stack has for the content it runs. A plugin's method is a future whose every poll is one
//! frame, and one that calls itself nests them as Java nests its frames: the game thread is given the room that
//! takes ([`GAME_STACK`]), and a recursion that would still run out of it unwinds with [`Exhausted`] before the
//! stack's end is reached, as Java's unwinds with a `StackOverflowError`.

use std::cell::Cell;

/// The game thread's stack. The longest plugin methods poll in frames of a third of a megabyte unoptimized, and
/// the stock content nests them seven deep; pages never reached are never committed.
pub const GAME_STACK: usize = 256 << 20;

/// What is kept free below the frames [`check`] lets through: the frames between two checks and the unwinding.
pub const GAME_RESERVE: usize = 16 << 20;

/// What unwinds a thread whose stack [`check`] found spent.
#[derive(Debug)]
pub struct Exhausted;

impl Exhausted {
    pub const MESSAGE: &'static str = "the content ran out of the thread's stack";
}

thread_local! {
    /// The lowest address this thread's frames may reach; 0 on a thread whose stack nobody has sized.
    static FLOOR: Cell<usize> = const { Cell::new(0) };
}

#[inline(never)]
fn here() -> usize {
    let mark = 0u8;
    std::hint::black_box(&raw const mark) as usize
}

/// Says that the calling thread, at its start, has a stack of `size` bytes, of which `reserve` stay free.
pub fn sized(size: usize, reserve: usize) {
    FLOOR.set(here().saturating_sub(size.saturating_sub(reserve)));
}

/// Unwinds with [`Exhausted`] when the calling thread's frames have passed what [`sized`] leaves them. The unwind
/// runs no panic hook: who polls a script catches it as the script's failure, and anywhere else it is the game
/// thread's programming bug.
pub fn check() {
    let floor = FLOOR.get();
    if floor != 0 && here() < floor {
        std::panic::resume_unwind(Box::new(Exhausted));
    }
}
