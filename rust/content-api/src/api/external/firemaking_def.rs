#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.FiremakingDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FiremakingDef(pub Handle);
handle!(FiremakingDef);
impl FiremakingDef {
    pub fn get_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::firemaking_def::firemaking_def_get_exp(cx, self)
    }
    pub fn get_length(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::firemaking_def::firemaking_def_get_length(cx, self)
    }
    pub fn get_required_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::firemaking_def::firemaking_def_get_required_level(cx, self)
    }
}
