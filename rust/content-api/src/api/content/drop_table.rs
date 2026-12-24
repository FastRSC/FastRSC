use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.DropTable`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct DropTable(pub Handle);
handle!(DropTable);
impl DropTable {
    pub fn add_item_drop(self, cx: &Cx, _item_id: i32, _amount: i32, _weight: i32, _noted: bool) -> Result<()> {
        crate::eng::api::content::drop_table::drop_table_add_item_drop(cx, self, _item_id, _amount, _weight, _noted)
    }
    pub fn add_item_drop_i32_i32_i32(self, cx: &Cx, _item_id: i32, _amount: i32, _weight: i32) -> Result<()> {
        crate::eng::api::content::drop_table::drop_table_add_item_drop_i32_i32_i32(cx, self, _item_id, _amount, _weight)
    }
    pub fn add_table_drop(self, cx: &Cx, _table: Option<DropTable>, _weight: i32) -> Result<()> {
        crate::eng::api::content::drop_table::drop_table_add_table_drop(cx, self, _table, _weight)
    }
    pub fn new(cx: &Cx) -> Result<DropTable> {
        crate::eng::api::content::drop_table::drop_table_new(cx)
    }
    pub fn roll_item(self, cx: &Cx, _ring_of_wealth: bool, _owner: Option<Player>) -> Result<List<Item>> {
        crate::eng::api::content::drop_table::drop_table_roll_item(cx, self, _ring_of_wealth, _owner)
    }
}
