#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.TelePoint`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TelePoint(pub Handle);
handle!(TelePoint);
impl TelePoint {
    pub fn get_x(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::tele_point::tele_point_get_x(cx, self)
    }
    pub fn get_y(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::tele_point::tele_point_get_y(cx, self)
    }
}
