//! `PoisonEvent` (event/rsc/impl/PoisonEvent.java): a view of a mob's running poison, which the engine runs.

use crate::api::event::rsc::impl_::poison_event::PoisonEvent;
use crate::cx::Cx;
use crate::eng::engine;
use crate::fault::Result;
use crate::handle::Handle;
use fastrsc_server::combat::poison;
use fastrsc_server::model::MobRef;

/// The view's mob.
pub(crate) struct PoisonView(pub(crate) MobRef);

/// The `poisonEvent` attribute of a mob whose poison runs: a view of it.
pub(crate) fn view(cx: &Cx, m: MobRef) -> Handle {
    cx.content().heap.alloc::<PoisonEvent, _>(PoisonView(m)).0
}

/// PoisonEvent.java:38-40.
pub fn poison_event_set_poison_power(cx: &Cx, this: PoisonEvent, int1: i32) -> Result<()> {
    let m = cx.content().heap.get::<PoisonView>(this.0)?.0;
    engine(cx, |w| poison::set_power(w, m, int1))
}
