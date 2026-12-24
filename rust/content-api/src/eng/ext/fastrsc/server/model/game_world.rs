//! `fastrsc.server.model.GameWorld`, as content reaches it through `World.engine`.

use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::ext::fastrsc::server::model::game_world::GameWorld;
use crate::fault::{Fault, Result};
use crate::handle::HandleType;

/// The engine's world: one, the world's part.
pub(crate) fn handle() -> GameWorld {
    GameWorld::of(handles::make(Tag::GameWorld, 0))
}

/// `uncappedExperience` (GameWorld.java:378, :687): `Xp.uncapped(config)`.
pub fn game_world_uncapped_experience(cx: &Cx, this: GameWorld) -> Result<bool> {
    if !handles::is(this.handle(), Tag::GameWorld) {
        return Err(Fault::null());
    }
    Ok(world(cx, |w| fastrsc_server::player::xp::uncapped(&w.config)))
}
