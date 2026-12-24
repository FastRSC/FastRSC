//! `ObjectRemover` (event/rsc/impl/ObjectRemover.java): an object taken away once due.

use crate::api::event::rsc::duplication_strategy::DuplicationStrategy;
use crate::api::event::rsc::impl_::object_remover::ObjectRemover;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::api::event::rsc::game_tick_event::{self as event, ClassRun, Run};
use crate::eng::api::model::world::world as worlds;
use crate::fault::Result;
use crate::handle::Handle;
use std::rc::Rc;

struct Remove(GameObject);

impl ClassRun for Remove {
    fn java_class(&self) -> &'static str {
        "fastrsc.content.api.event.rsc.impl.ObjectRemover"
    }

    /// `run` (ObjectRemover.java:29-32).
    fn run(&self, cx: &Cx, this: Handle) -> Result<()> {
        worlds::handle().unregister_game_object(cx, Some(self.0))?;
        event::stop(cx, this)
    }
}

/// `new ObjectRemover(world, object, ticks)` (ObjectRemover.java:13-16): no owner, any number at once.
pub fn object_remover_new(cx: &Cx, _world: World, object: GameObject, ticks: i32) -> Result<ObjectRemover> {
    event::make(
        cx,
        None,
        i64::from(ticks),
        "Object Remover",
        DuplicationStrategy::ALLOW_MULTIPLE,
        Run::Class(Rc::new(Remove(object))),
    )
}
