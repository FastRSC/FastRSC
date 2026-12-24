//! `java.util.Random` as content holds one: a view over a stream (`StreamRandom`), whose `next(bits)` is the
//! stream's, so each method keeps `Random`'s algorithm and draw count.

use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::{engine, world};
use crate::ext::java::util::random::Random;
use crate::fault::{Fault, Result};
use fastrsc_server::rng::StreamId;

fn stream(this: Random) -> Result<StreamId> {
    if !handles::is(this.0, Tag::Random) {
        return Err(Fault::null());
    }
    handles::stream_of(this.0).ok_or_else(Fault::null)
}

pub fn random_next_int_i32(cx: &Cx, this: Random, bound: i32) -> Result<i32> {
    let s = stream(this)?;
    engine(cx, |w| w.streams.next_int_below(s, bound))
}

pub fn random_next_boolean(cx: &Cx, this: Random) -> Result<bool> {
    let s = stream(this)?;
    Ok(world(cx, |w| w.streams.next_boolean(s)))
}
