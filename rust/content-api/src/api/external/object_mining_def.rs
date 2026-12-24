#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ObjectMiningDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ObjectMiningDef(pub Handle);
handle!(ObjectMiningDef);
impl ObjectMiningDef {
    pub fn get_depletion(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_mining_def::object_mining_def_get_depletion(cx, self)
    }
    pub fn get_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_mining_def::object_mining_def_get_exp(cx, self)
    }
    pub fn get_ore_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_mining_def::object_mining_def_get_ore_id(cx, self)
    }
    pub fn get_req_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_mining_def::object_mining_def_get_req_level(cx, self)
    }
    pub fn get_respawn_time(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_mining_def::object_mining_def_get_respawn_time(cx, self)
    }
}
