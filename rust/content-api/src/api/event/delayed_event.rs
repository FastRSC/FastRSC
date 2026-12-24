use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::entity::player::player::Player;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.DelayedEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct DelayedEvent(pub Handle);
handle!(DelayedEvent);
impl DelayedEvent {
    pub fn running(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::event::delayed_event::delayed_event_running(cx, self)
    }
    pub fn set_running(self, cx: &Cx, _value: bool) -> Result<()> {
        crate::eng::api::event::delayed_event::delayed_event_set_running(cx, self, _value)
    }
    pub fn get_owner(self, cx: &Cx) -> Result<Option<Player>> {
        crate::eng::api::event::delayed_event::delayed_event_get_owner(cx, self)
    }
    pub fn get_world(self, cx: &Cx) -> Result<World> {
        crate::eng::api::event::delayed_event::delayed_event_get_world(cx, self)
    }
    pub fn new_with(
        cx: &Cx,
        _world: World,
        _owner: Option<Player>,
        _delay_ms: i64,
        _descriptor: &str,
        _hooks: Rc<dyn DelayedEventHooks>,
    ) -> Result<DelayedEvent> {
        crate::eng::api::event::delayed_event::delayed_event_new_with(
            cx,
            _world,
            _owner,
            _delay_ms,
            _descriptor,
            _hooks,
        )
    }
    pub fn new_world_player_i64_str_duplication_strategy_with(
        cx: &Cx,
        _world: World,
        _owner: Player,
        _delay_ms: i64,
        _descriptor: &str,
        _duplication_strategy: DuplicationStrategy,
        _hooks: Rc<dyn DelayedEventHooks>,
    ) -> Result<DelayedEvent> {
        crate::eng::api::event::delayed_event::delayed_event_new_world_player_i64_str_duplication_strategy_with(
            cx,
            _world,
            _owner,
            _delay_ms,
            _descriptor,
            _duplication_strategy,
            _hooks,
        )
    }
    pub fn should_remove(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::event::delayed_event::delayed_event_should_remove(cx, self)
    }
    pub fn stop(self, cx: &Cx) -> Result<()> {
        crate::eng::api::event::delayed_event::delayed_event_stop(cx, self)
    }
}
/// What an anonymous class of `DelayedEvent` overrides; `this` is the object made.
pub trait DelayedEventHooks {
    /// The binary name of the Java anonymous class: `getClass().getName()`.
    fn java_class(&self) -> &'static str;
    fn run(&self, cx: &Cx, this: DelayedEvent) -> Result<()>;
}
impl From<DelayedEvent> for GameTickEvent {
    fn from(x: DelayedEvent) -> GameTickEvent {
        GameTickEvent(x.0)
    }
}
