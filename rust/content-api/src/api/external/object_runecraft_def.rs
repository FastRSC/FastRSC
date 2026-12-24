#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ObjectRunecraftDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ObjectRunecraftDef(pub Handle);
handle!(ObjectRunecraftDef);
impl ObjectRunecraftDef {
    pub fn get_exp(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_runecraft_def::object_runecraft_def_get_exp(cx, self)
    }
    pub fn get_required_lvl(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_runecraft_def::object_runecraft_def_get_required_lvl(cx, self)
    }
    pub fn get_rune_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_runecraft_def::object_runecraft_def_get_rune_id(cx, self)
    }
    pub fn get_rune_name(self, cx: &Cx) -> Result<String> {
        crate::eng::api::external::object_runecraft_def::object_runecraft_def_get_rune_name(cx, self)
    }
}
