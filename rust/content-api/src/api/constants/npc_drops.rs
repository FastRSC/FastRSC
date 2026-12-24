use crate::api::content::drop_table::DropTable;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.constants.NpcDrops`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NpcDrops(pub Handle);
handle!(NpcDrops);
impl NpcDrops {
    pub fn get_drop_table(self, cx: &Cx, _npc_id: i32) -> Result<DropTable> {
        crate::eng::api::constants::npc_drops::npc_drops_get_drop_table(cx, self, _npc_id)
    }
}
