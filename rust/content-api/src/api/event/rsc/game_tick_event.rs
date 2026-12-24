#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.rsc.GameTickEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GameTickEvent(pub Handle);
handle!(GameTickEvent);
impl GameTickEvent {
    pub fn stop(self, cx: &Cx) -> Result<()> {
        crate::eng::api::event::rsc::game_tick_event::game_tick_event_stop(cx, self)
    }
}
