use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::entity::mob::Mob;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.rsc.SingleTickEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SingleTickEvent(pub Handle);
handle!(SingleTickEvent);
impl SingleTickEvent {
    pub fn new_with(
        cx: &Cx,
        _world: World,
        _owner: Mob,
        _ticks: i32,
        _description: &str,
        _hooks: Rc<dyn SingleTickEventHooks>,
    ) -> Result<SingleTickEvent> {
        crate::eng::api::event::rsc::single_tick_event::single_tick_event_new_with(
            cx,
            _world,
            _owner,
            _ticks,
            _description,
            _hooks,
        )
    }
}
/// What an anonymous class of `SingleTickEvent` overrides; `this` is the object made.
pub trait SingleTickEventHooks {
    /// The binary name of the Java anonymous class: `getClass().getName()`.
    fn java_class(&self) -> &'static str;
    fn action(&self, cx: &Cx, this: SingleTickEvent) -> Result<()>;
}
impl From<SingleTickEvent> for GameTickEvent {
    fn from(x: SingleTickEvent) -> GameTickEvent {
        GameTickEvent(x.0)
    }
}
