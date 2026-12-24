#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.CerterDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CerterDef(pub Handle);
handle!(CerterDef);
impl CerterDef {
    pub fn get_cert_id(self, cx: &Cx, _index: i32) -> Result<i32> {
        crate::eng::api::external::certer_def::certer_def_get_cert_id(cx, self, _index)
    }
    pub fn get_cert_names(self, cx: &Cx) -> Result<Arr<Option<String>>> {
        crate::eng::api::external::certer_def::certer_def_get_cert_names(cx, self)
    }
    pub fn get_from_cert_opts(self, cx: &Cx) -> Result<Arr<Option<String>>> {
        crate::eng::api::external::certer_def::certer_def_get_from_cert_opts(cx, self)
    }
    pub fn get_item_id(self, cx: &Cx, _index: i32) -> Result<i32> {
        crate::eng::api::external::certer_def::certer_def_get_item_id(cx, self, _index)
    }
    pub fn get_to_cert_opts(self, cx: &Cx) -> Result<Arr<Option<String>>> {
        crate::eng::api::external::certer_def::certer_def_get_to_cert_opts(cx, self)
    }
    pub fn get_type(self, cx: &Cx) -> Result<String> {
        crate::eng::api::external::certer_def::certer_def_get_type(cx, self)
    }
}
