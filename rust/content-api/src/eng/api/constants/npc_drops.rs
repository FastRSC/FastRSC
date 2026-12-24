//! `NpcDrops` (constants/NpcDrops.java).

use crate::api::constants::npc_drops::NpcDrops;
use crate::api::content::drop_table::DropTable;
use crate::cx::Cx;
use crate::fault::{Fault, Result};

/// `getDropTable` (NpcDrops.java:9-11).
pub fn npc_drops_get_drop_table(_cx: &Cx, _this: NpcDrops, _npc_id: i32) -> Result<DropTable> {
    Err(Fault::from(fastrsc_server::not_built::unreachable(
        "::droptest, the only caller, is refused before its plugin runs (UnsupportedCommands)",
    )))
}
