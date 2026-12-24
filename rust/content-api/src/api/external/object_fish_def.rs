#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ObjectFishDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ObjectFishDef(pub Handle);
handle!(ObjectFishDef);
impl ObjectFishDef {
    pub fn rate(self, cx: &Cx) -> Result<Option<Arr<f64>>> {
        crate::eng::api::external::object_fish_def::object_fish_def_rate(cx, self)
    }
    pub fn get_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_fish_def::object_fish_def_get_exp(cx, self)
    }
    pub fn get_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_fish_def::object_fish_def_get_id(cx, self)
    }
    pub fn get_req_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_fish_def::object_fish_def_get_req_level(cx, self)
    }
}
