#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ObjectWoodcuttingDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ObjectWoodcuttingDef(pub Handle);
handle!(ObjectWoodcuttingDef);
impl ObjectWoodcuttingDef {
    pub fn get_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_woodcutting_def::object_woodcutting_def_get_exp(cx, self)
    }
    pub fn get_fell(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_woodcutting_def::object_woodcutting_def_get_fell(cx, self)
    }
    pub fn get_log_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_woodcutting_def::object_woodcutting_def_get_log_id(cx, self)
    }
    pub fn get_rate(self, cx: &Cx, _level: i32, _axe: i32) -> Result<f64> {
        crate::eng::api::external::object_woodcutting_def::object_woodcutting_def_get_rate(cx, self, _level, _axe)
    }
    pub fn get_req_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_woodcutting_def::object_woodcutting_def_get_req_level(cx, self)
    }
    pub fn get_respawn_time(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_woodcutting_def::object_woodcutting_def_get_respawn_time(cx, self)
    }
}
