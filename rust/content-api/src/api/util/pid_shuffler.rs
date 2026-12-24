#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.PidShuffler`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PidShuffler(pub Handle);
handle!(PidShuffler);
impl PidShuffler {
    pub fn shuffle(self, cx: &Cx) -> Result<()> {
        crate::eng::api::util::pid_shuffler::pid_shuffler_shuffle(cx, self)
    }
}
