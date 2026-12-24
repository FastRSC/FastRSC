use crate::api::event::rsc::game_tick_event::GameTickEvent;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.rsc.handler.GameEventHandler`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GameEventHandler(pub Handle);
handle!(GameEventHandler);
impl GameEventHandler {
    pub fn add(self, cx: &Cx, _event: Option<GameTickEvent>) -> Result<bool> {
        crate::eng::api::event::rsc::handler::game_event_handler::game_event_handler_add(cx, self, _event)
    }
    pub fn build_profiling_debug_information(self, cx: &Cx, _for_in_game: bool) -> Result<String> {
        crate::eng::api::event::rsc::handler::game_event_handler::game_event_handler_build_profiling_debug_information(
            cx,
            self,
            _for_in_game,
        )
    }
    pub fn get_events(self, cx: &Cx) -> Result<List<GameTickEvent>> {
        crate::eng::api::event::rsc::handler::game_event_handler::game_event_handler_get_events(cx, self)
    }
    pub fn get_events_class(self, cx: &Cx, _type_: &str) -> Result<List<GameTickEvent>> {
        crate::eng::api::event::rsc::handler::game_event_handler::game_event_handler_get_events_class(cx, self, _type_)
    }
    pub fn has_event(self, cx: &Cx, _type_: &str) -> Result<bool> {
        crate::eng::api::event::rsc::handler::game_event_handler::game_event_handler_has_event(cx, self, _type_)
    }
    pub fn remove(self, cx: &Cx, _event: Option<GameTickEvent>) -> Result<()> {
        crate::eng::api::event::rsc::handler::game_event_handler::game_event_handler_remove(cx, self, _event)
    }
    pub fn submit(self, cx: &Cx, _r: impl Fn(&Cx) -> Result<()> + 'static, _descriptor: &str) -> Result<()> {
        crate::eng::api::event::rsc::handler::game_event_handler::game_event_handler_submit(cx, self, _r, _descriptor)
    }
}
