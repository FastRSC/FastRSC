#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.rsc.AppearanceRetroConverter`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct AppearanceRetroConverter(pub Handle);
handle!(AppearanceRetroConverter);
pub fn convert(cx: &Cx, _modern_id: i32) -> Result<i32> {
    crate::eng::api::util::rsc::appearance_retro_converter::convert(cx, _modern_id)
}
