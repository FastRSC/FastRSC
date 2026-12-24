use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::entity::player::player::Player;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.RestartableDelayedEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct RestartableDelayedEvent(pub Handle);
handle!(RestartableDelayedEvent);
impl RestartableDelayedEvent {
    pub fn new_with(
        cx: &Cx,
        _world: World,
        _owner: Player,
        _delay_ms: i32,
        _descriptor: &str,
        _hooks: Rc<dyn RestartableDelayedEventHooks>,
    ) -> Result<RestartableDelayedEvent> {
        crate::eng::api::event::restartable_delayed_event::restartable_delayed_event_new_with(
            cx,
            _world,
            _owner,
            _delay_ms,
            _descriptor,
            _hooks,
        )
    }
    pub fn reset(self, cx: &Cx) -> Result<()> {
        crate::eng::api::event::restartable_delayed_event::restartable_delayed_event_reset(cx, self)
    }
    pub fn stop(self, cx: &Cx) -> Result<()> {
        crate::eng::api::event::restartable_delayed_event::restartable_delayed_event_stop(cx, self)
    }
}
/// What an anonymous class of `RestartableDelayedEvent` overrides; `this` is the object made.
pub trait RestartableDelayedEventHooks {
    /// The binary name of the Java anonymous class: `getClass().getName()`.
    fn java_class(&self) -> &'static str;
    fn reset(&self, cx: &Cx, this: RestartableDelayedEvent) -> Result<()>;
    fn run(&self, cx: &Cx, this: RestartableDelayedEvent) -> Result<()>;
}
impl From<RestartableDelayedEvent> for GameTickEvent {
    fn from(x: RestartableDelayedEvent) -> GameTickEvent {
        GameTickEvent(x.0)
    }
}
