#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ObjectHarvestingDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ObjectHarvestingDef(pub Handle);
handle!(ObjectHarvestingDef);
impl ObjectHarvestingDef {
    pub fn get_exhaust(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_harvesting_def::object_harvesting_def_get_exhaust(cx, self)
    }
    pub fn get_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_harvesting_def::object_harvesting_def_get_exp(cx, self)
    }
    pub fn get_prod_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_harvesting_def::object_harvesting_def_get_prod_id(cx, self)
    }
    pub fn get_req_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_harvesting_def::object_harvesting_def_get_req_level(cx, self)
    }
    pub fn get_respawn_time(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_harvesting_def::object_harvesting_def_get_respawn_time(cx, self)
    }
}
