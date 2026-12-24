//! One stream (purpose, owner) of a world.

use super::sip_hash::{self, State};
use super::streams::Streams;
use crate::fault::Fault;

/// One stream (purpose, owner) of a world: draw `i` is `SipHash-2-4(K, utf8(purpose) || 0x00 || be64(owner) ||
/// be64(i))`, and its only state is the draw counter. The derived methods are the algorithms `java.util.Random`
/// specifies over [`Stream::next`], with the same number of `next` calls each, so a site keeps upstream's
/// distribution and its draw count (rng-streams §2). A stream the set keeps is drawn through the set
/// ([`Streams::next_int`]); one made by [`Streams::once`] is its caller's, and takes the set at each draw.
#[derive(Clone, Debug)]
pub struct Stream {
    /// The set's key generation this stream was made under ([`Streams::seed`] starts a new one).
    pub(super) generation: i32,
    pub(super) purpose: &'static str,
    pub(super) owner: i64,
    base: State,
    /// The prefix bytes past its last whole block, little-endian in the low bytes.
    prefix_tail: u64,
    prefix_rest: u32,
    /// The message length mod 256 in the top byte, as SipHash's last block carries it.
    length_byte: u64,
    pub(super) counter: i64,
    /// The digest span this stream was last listed in ([`Streams::drawn`]), and its place in that span's list.
    pub(super) epoch: i32,
    pub(super) listed: usize,
}

impl Stream {
    pub(super) fn new(generation: i32, purpose: &'static str, owner: i64, k0: u64, k1: u64) -> Stream {
        let name = purpose.as_bytes();
        let mut prefix = vec![0u8; name.len() + 9];
        prefix[..name.len()].copy_from_slice(name);
        prefix[name.len() + 1..].copy_from_slice(&owner.to_be_bytes());
        let mut base = State::new(k0, k1);
        let whole = prefix.len() & !7;
        for i in (0..whole).step_by(8) {
            base.block(sip_hash::le64(&prefix, i));
        }
        let prefix_rest = prefix.len() - whole;
        let mut tail = 0u64;
        for i in 0..prefix_rest {
            tail |= u64::from(prefix[whole + i]) << (8 * i);
        }
        Stream {
            generation,
            purpose,
            owner,
            base,
            prefix_tail: tail,
            prefix_rest: prefix_rest as u32,
            length_byte: ((prefix.len() + 8) as u64) << 56,
            counter: 0,
            epoch: -1,
            listed: 0,
        }
    }

    /// Draw `i` of this stream.
    pub(super) fn value(&self, i: i64) -> u64 {
        let counter_bytes = (i as u64).swap_bytes();
        let mut work = self.base;
        work.block(self.prefix_tail | counter_bytes << (8 * self.prefix_rest));
        let tail = if self.prefix_rest == 0 { 0 } else { counter_bytes >> (8 * (8 - self.prefix_rest)) };
        work.finish(tail | self.length_byte)
    }

    /// The top `bits` of the next draw: `java.util.Random.next`.
    pub fn next(&mut self, set: &mut Streams, bits: u32) -> i32 {
        let i = self.counter;
        self.counter += 1;
        set.drawn_by(self);
        (self.value(i) >> (64 - bits)) as i32
    }

    pub fn next_int(&mut self, set: &mut Streams) -> i32 {
        self.next(set, 32)
    }

    /// `java.util.Random.nextInt(int)`, its rejection loop included.
    pub fn next_int_below(&mut self, set: &mut Streams, bound: i32) -> Result<i32, Fault> {
        if bound <= 0 {
            return Err(Fault::illegal_argument("bound must be positive"));
        }
        let mut r = self.next(set, 31);
        let m = bound - 1;
        if bound & m == 0 {
            return Ok(((i64::from(bound) * i64::from(r)) >> 31) as i32);
        }
        let mut u = r;
        loop {
            r = u % bound;
            if u.wrapping_sub(r).wrapping_add(m) >= 0 {
                break;
            }
            u = self.next(set, 31);
        }
        Ok(r)
    }

    pub fn next_double(&mut self, set: &mut Streams) -> f64 {
        let high = i64::from(self.next(set, 26)) << 27;
        let low = i64::from(self.next(set, 27));
        (high + low) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    pub fn next_boolean(&mut self, set: &mut Streams) -> bool {
        self.next(set, 1) != 0
    }

    pub fn purpose(&self) -> &'static str {
        self.purpose
    }

    pub fn owner(&self) -> i64 {
        self.owner
    }

    /// Draws so far: the counter of the next draw.
    pub fn counter(&self) -> i64 {
        self.counter
    }

    /// Whether this stream belongs to the set's current key.
    pub fn current(&self, set: &Streams) -> bool {
        set.generation() == self.generation
    }
}
