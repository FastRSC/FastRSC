use crate::api::event::rsc::game_tick_event::GameTickEvent;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.event.rsc.impl.ObjectRemover`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ObjectRemover(pub Handle);
handle!(ObjectRemover);
impl ObjectRemover {
    pub fn new(cx: &Cx, _world: World, _object: GameObject, _ticks: i32) -> Result<ObjectRemover> {
        crate::eng::api::event::rsc::impl_::object_remover::object_remover_new(cx, _world, _object, _ticks)
    }
}
impl From<ObjectRemover> for GameTickEvent {
    fn from(x: ObjectRemover) -> GameTickEvent {
        GameTickEvent(x.0)
    }
}
