//! A lock one thread may take again while it holds it, as a Java monitor: a channel's world writes to it, and what
//! carries the channel calls back into it, on the one thread.

use crate::Locked;
use std::sync::{Condvar, Mutex};
use std::thread::{self, ThreadId};

#[derive(Default)]
pub(crate) struct Monitor {
    held: Mutex<Option<(ThreadId, u32)>>,
    free: Condvar,
}

pub(crate) struct Entered<'a>(&'a Monitor);

impl Monitor {
    pub(crate) fn enter(&self) -> Entered<'_> {
        let me = thread::current().id();
        let mut held = self.held.locked();
        loop {
            match *held {
                Some((owner, n)) if owner == me => {
                    *held = Some((owner, n + 1));
                    return Entered(self);
                }
                None => {
                    *held = Some((me, 1));
                    return Entered(self);
                }
                Some(_) => held = self.free.wait(held).unwrap_or_else(std::sync::PoisonError::into_inner),
            }
        }
    }
}

impl Drop for Entered<'_> {
    fn drop(&mut self) {
        let mut held = self.0.held.locked();
        match *held {
            Some((owner, n)) if n > 1 => *held = Some((owner, n - 1)),
            _ => {
                *held = None;
                self.0.free.notify_one();
            }
        }
    }
}
