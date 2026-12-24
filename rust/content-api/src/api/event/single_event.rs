use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::entity::player::player::Player;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.SingleEvent`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SingleEvent(pub Handle);
handle!(SingleEvent);
impl SingleEvent {
    pub fn get_owner(self, cx: &Cx) -> Result<Option<Player>> {
        crate::eng::api::event::single_event::single_event_get_owner(cx, self)
    }
    pub fn get_world(self, cx: &Cx) -> Result<World> {
        crate::eng::api::event::single_event::single_event_get_world(cx, self)
    }
    pub fn new_with(
        cx: &Cx,
        _world: World,
        _owner: Option<Player>,
        _delay: i32,
        _descriptor: &str,
        _hooks: Rc<dyn SingleEventHooks>,
    ) -> Result<SingleEvent> {
        crate::eng::api::event::single_event::single_event_new_with(cx, _world, _owner, _delay, _descriptor, _hooks)
    }
    pub fn new_world_player_i32_str_duplication_strategy_with(
        cx: &Cx,
        _world: World,
        _owner: Option<Player>,
        _delay: i32,
        _descriptor: &str,
        _duplication_strategy: DuplicationStrategy,
        _hooks: Rc<dyn SingleEventHooks>,
    ) -> Result<SingleEvent> {
        crate::eng::api::event::single_event::single_event_new_world_player_i32_str_duplication_strategy_with(
            cx,
            _world,
            _owner,
            _delay,
            _descriptor,
            _duplication_strategy,
            _hooks,
        )
    }
    pub fn stop(self, cx: &Cx) -> Result<()> {
        crate::eng::api::event::single_event::single_event_stop(cx, self)
    }
}
/// What an anonymous class of `SingleEvent` overrides; `this` is the object made.
pub trait SingleEventHooks {
    /// The binary name of the Java anonymous class: `getClass().getName()`.
    fn java_class(&self) -> &'static str;
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()>;
}
impl From<SingleEvent> for GameTickEvent {
    fn from(x: SingleEvent) -> GameTickEvent {
        GameTickEvent(x.0)
    }
}
