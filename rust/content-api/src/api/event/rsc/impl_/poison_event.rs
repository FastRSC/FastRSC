#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.rsc.impl.PoisonEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PoisonEvent(pub Handle);
handle!(PoisonEvent);
impl PoisonEvent {
    pub fn set_poison_power(self, cx: &Cx, _int1: i32) -> Result<()> {
        crate::eng::api::event::rsc::impl_::poison_event::poison_event_set_poison_power(cx, self, _int1)
    }
}
