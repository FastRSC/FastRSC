use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.rsc.ImmediateEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ImmediateEvent(pub Handle);
handle!(ImmediateEvent);
impl ImmediateEvent {
    pub fn new_with(
        cx: &Cx,
        _world: World,
        _descriptor: &str,
        _hooks: Rc<dyn ImmediateEventHooks>,
    ) -> Result<ImmediateEvent> {
        crate::eng::api::event::rsc::immediate_event::immediate_event_new_with(cx, _world, _descriptor, _hooks)
    }
}
/// What an anonymous class of `ImmediateEvent` overrides; `this` is the object made.
pub trait ImmediateEventHooks {
    /// The binary name of the Java anonymous class: `getClass().getName()`.
    fn java_class(&self) -> &'static str;
    fn action(&self, cx: &Cx, this: ImmediateEvent) -> Result<()>;
}
impl From<ImmediateEvent> for GameTickEvent {
    fn from(x: ImmediateEvent) -> GameTickEvent {
        GameTickEvent(x.0)
    }
}
