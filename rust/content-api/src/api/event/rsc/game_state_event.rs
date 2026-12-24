use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::entity::mob::Mob;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.rsc.GameStateEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GameStateEvent(pub Handle);
handle!(GameStateEvent);
impl GameStateEvent {
    pub fn add_state<R0: Into<Option<StateEventContext>>>(
        self,
        cx: &Cx,
        _state: i32,
        _block: impl Fn(&Cx) -> Result<R0> + 'static,
    ) -> Result<()> {
        crate::eng::api::event::rsc::game_state_event::game_state_event_add_state(cx, self, _state, _block)
    }
    pub fn invoke_next_state(self, cx: &Cx, _delay: i32) -> Result<StateEventContext> {
        crate::eng::api::event::rsc::game_state_event::game_state_event_invoke_next_state(cx, self, _delay)
    }
    pub fn new_with(
        cx: &Cx,
        _world: World,
        _owner: Mob,
        _init_tick_delay: i32,
        _descriptor: &str,
        _hooks: Rc<dyn GameStateEventHooks>,
    ) -> Result<GameStateEvent> {
        crate::eng::api::event::rsc::game_state_event::game_state_event_new_with(
            cx,
            _world,
            _owner,
            _init_tick_delay,
            _descriptor,
            _hooks,
        )
    }
}
/// What an anonymous class of `GameStateEvent` overrides; `this` is the object made.
pub trait GameStateEventHooks {
    /// The binary name of the Java anonymous class: `getClass().getName()`.
    fn java_class(&self) -> &'static str;
    fn init(&self, cx: &Cx, this: GameStateEvent) -> Result<()>;
}
impl From<GameStateEvent> for GameTickEvent {
    fn from(x: GameStateEvent) -> GameTickEvent {
        GameTickEvent(x.0)
    }
}

/// `fastrsc.content.api.event.rsc.GameStateEvent.StateEventContext`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct StateEventContext(pub Handle);
handle!(StateEventContext);
