#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.NPCDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NPCDef(pub Handle);
handle!(NPCDef);
impl NPCDef {
    pub fn combat_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::npc_def::npc_def_combat_level(cx, self)
    }
    pub fn hits(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::npc_def::npc_def_hits(cx, self)
    }
    pub fn get_hits(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::npc_def::npc_def_get_hits(cx, self)
    }
    pub fn get_name(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::external::npc_def::npc_def_get_name(cx, self)
    }
    pub fn get_ranged(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::npc_def::npc_def_get_ranged(cx, self)
    }
    pub fn get_sprite(self, cx: &Cx, _index: i32) -> Result<i32> {
        crate::eng::api::external::npc_def::npc_def_get_sprite(cx, self, _index)
    }
    pub fn is_members(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::external::npc_def::npc_def_is_members(cx, self)
    }
}
