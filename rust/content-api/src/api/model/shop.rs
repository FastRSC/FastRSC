use crate::api::model::container::item::Item;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.Shop`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Shop(pub Handle);
handle!(Shop);
impl Shop {
    pub fn owner_ids(self, cx: &Cx) -> Result<Option<Arr<i32>>> {
        crate::eng::api::model::shop::shop_owner_ids(cx, self)
    }
    pub fn new(
        cx: &Cx,
        _general: bool,
        _respawn_rate: i32,
        _buy_modifier: i32,
        _sell_modifier: i32,
        _price_modifier: i32,
        _items: &[Item],
    ) -> Result<Shop> {
        crate::eng::api::model::shop::shop_new(
            cx,
            _general,
            _respawn_rate,
            _buy_modifier,
            _sell_modifier,
            _price_modifier,
            _items,
        )
    }
    pub fn new_shop_str_i32s(cx: &Cx, _old_shop: Option<Shop>, _name: &str, _ids: &[i32]) -> Result<Shop> {
        crate::eng::api::model::shop::shop_new_shop_str_i32s(cx, _old_shop, _name, _ids)
    }
}
