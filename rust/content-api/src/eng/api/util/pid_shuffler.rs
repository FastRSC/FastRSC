//! `PidShuffler` (util/PidShuffler.java): the world's PID order.

use crate::api::util::pid_shuffler::PidShuffler;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};

pub fn pid_shuffler_shuffle(cx: &Cx, this: PidShuffler) -> Result<()> {
    if !handles::is(this.0, Tag::PidShuffler) {
        return Err(Fault::null());
    }
    world(cx, |w| w.pid.shuffle(&mut w.streams));
    Ok(())
}
