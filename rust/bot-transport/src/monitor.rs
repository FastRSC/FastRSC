//! A lock one thread may take again while it holds it, as a Java monitor: a channel's world writes to it, and what
//! carries the channel calls back into it, on the one thread.

use crate::Locked;
use std::sync::{Condvar, Mutex};
use std::thread::{self, ThreadId};

#[derive(Default)]
pub(crate) struct Monitor {
    held: Mutex<Held>,
    free: Condvar,
}

/// Its holder and how many times it took it, and how many threads wait for it: a release with none waiting wakes
/// nobody, which spares the world's thread a system call on each write.
#[derive(Default)]
struct Held {
    owner: Option<ThreadId>,
    depth: u32,
    waiting: u32,
}

pub(crate) struct Entered<'a>(&'a Monitor);

thread_local! {
    static ME: ThreadId = thread::current().id();
}

impl Monitor {
    pub(crate) fn enter(&self) -> Entered<'_> {
        let me = ME.with(|me| *me);
        let mut held = self.held.locked();
        loop {
            match held.owner {
                Some(owner) if owner == me => {
                    held.depth += 1;
                    return Entered(self);
                }
                None => {
                    held.owner = Some(me);
                    held.depth = 1;
                    return Entered(self);
                }
                Some(_) => {
                    held.waiting += 1;
                    held = self.free.wait(held).unwrap_or_else(std::sync::PoisonError::into_inner);
                    held.waiting -= 1;
                }
            }
        }
    }
}

impl Drop for Entered<'_> {
    fn drop(&mut self) {
        let mut held = self.0.held.locked();
        if held.depth > 1 {
            held.depth -= 1;
        } else {
            held.owner = None;
            held.depth = 0;
            if held.waiting > 0 {
                self.0.free.notify_one();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Monitor;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// It is taken again by its holder, and each other thread waits its turn, woken when it is let go.
    #[test]
    fn its_holder_takes_it_again_and_others_wait() {
        let m = Arc::new(Monitor::default());
        let inside = Arc::new(AtomicU32::new(0));
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let (m, inside) = (m.clone(), inside.clone());
                std::thread::spawn(move || {
                    for _ in 0..2000 {
                        let _a = m.enter();
                        let _b = m.enter();
                        assert_eq!(inside.fetch_add(1, Ordering::SeqCst), 0);
                        std::hint::spin_loop();
                        inside.fetch_sub(1, Ordering::SeqCst);
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(m.held.lock().unwrap().waiting, 0);
    }
}
