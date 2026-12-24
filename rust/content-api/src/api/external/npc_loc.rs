#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.NPCLoc`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NPCLoc(pub Handle);
handle!(NPCLoc);
impl NPCLoc {
    pub fn start_x(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::npc_loc::npc_loc_start_x(cx, self)
    }
    pub fn start_y(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::npc_loc::npc_loc_start_y(cx, self)
    }
}
