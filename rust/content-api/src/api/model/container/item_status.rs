#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.container.ItemStatus`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemStatus(pub Handle);
handle!(ItemStatus);
impl ItemStatus {
    pub fn get_noted(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::container::item_status::item_status_get_noted(cx, self)
    }
    pub fn set_amount(self, cx: &Cx, _amount: i32) -> Result<()> {
        crate::eng::api::model::container::item_status::item_status_set_amount(cx, self, _amount)
    }
    pub fn set_noted(self, cx: &Cx, _noted: bool) -> Result<()> {
        crate::eng::api::model::container::item_status::item_status_set_noted(cx, self, _noted)
    }
}
