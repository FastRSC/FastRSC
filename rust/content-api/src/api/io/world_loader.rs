#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.io.WorldLoader`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct WorldLoader(pub Handle);
handle!(WorldLoader);
impl WorldLoader {
    pub fn load_world(self, cx: &Cx) -> Result<()> {
        crate::eng::api::io::world_loader::world_loader_load_world(cx, self)
    }
}
