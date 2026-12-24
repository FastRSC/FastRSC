//! The order players are processed in each tick.

use crate::rng::{Streams, purpose};

/// `EntityList.DEFAULT_CAPACITY`.
pub const SLOTS: usize = 2000;

/// The order players are processed in each tick: a Fisher-Yates over every one of the 2,000 slots, whatever the
/// player count (`PidShuffler.java:14-28`), from the world's `pid-shuffle` stream.
pub struct PidOrder {
    order: Vec<i32>,
}

impl Default for PidOrder {
    fn default() -> PidOrder {
        PidOrder { order: vec![0; SLOTS] }
    }
}

impl PidOrder {
    /// `PidShuffler.init`: the identity, then a shuffle.
    pub fn init(&mut self, streams: &mut Streams) {
        for (i, slot) in self.order.iter_mut().enumerate() {
            *slot = i as i32;
        }
        self.shuffle(streams);
    }

    pub fn shuffle(&mut self, streams: &mut Streams) {
        let random = streams.stream(purpose::PID_SHUFFLE, 0);
        for i in (2..=self.order.len()).rev() {
            let j = streams.next_int_below(random, i as i32).expect("a positive bound") as usize;
            self.order.swap(i - 1, j);
        }
    }

    pub fn order(&self) -> &[i32] {
        &self.order
    }
}
