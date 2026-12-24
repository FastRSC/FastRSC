#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.server.model.GameWorld`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GameWorld(pub Handle);
handle!(GameWorld);
impl GameWorld {
    pub fn uncapped_experience(self, cx: &Cx) -> Result<bool> {
        crate::eng::ext::fastrsc::server::model::game_world::game_world_uncapped_experience(cx, self)
    }
}
