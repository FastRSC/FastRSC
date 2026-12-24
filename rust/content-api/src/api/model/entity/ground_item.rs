use crate::api::external::item_definition::ItemDefinition;
use crate::api::external::item_loc::ItemLoc;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.entity.GroundItem`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GroundItem(pub Handle);
handle!(GroundItem);
impl GroundItem {
    pub fn get_amount(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::ground_item::ground_item_get_amount(cx, self)
    }
    pub fn get_attribute<T: crate::handle::FromObj>(
        self,
        cx: &Cx,
        _string: &str,
        _fail: Option<T>,
    ) -> Result<Option<T>> {
        crate::eng::api::model::entity::ground_item::ground_item_get_attribute(cx, self, _string, _fail)
    }
    pub fn get_def(self, cx: &Cx) -> Result<Option<ItemDefinition>> {
        crate::eng::api::model::entity::ground_item::ground_item_get_def(cx, self)
    }
    pub fn get_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::ground_item::ground_item_get_id(cx, self)
    }
    pub fn get_loc(self, cx: &Cx) -> Result<Option<ItemLoc>> {
        crate::eng::api::model::entity::ground_item::ground_item_get_loc(cx, self)
    }
    pub fn get_location(self, cx: &Cx) -> Result<Option<Point>> {
        crate::eng::api::model::entity::ground_item::ground_item_get_location(cx, self)
    }
    pub fn get_x(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::ground_item::ground_item_get_x(cx, self)
    }
    pub fn get_y(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::ground_item::ground_item_get_y(cx, self)
    }
    pub fn is_removed(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::ground_item::ground_item_is_removed(cx, self)
    }
    pub fn new(
        cx: &Cx,
        _world: World,
        _id: i32,
        _x: i32,
        _y: i32,
        _amount: i32,
        _owner: Option<Player>,
    ) -> Result<GroundItem> {
        crate::eng::api::model::entity::ground_item::ground_item_new(cx, _world, _id, _x, _y, _amount, _owner)
    }
    pub fn new_world_i32_i32_i32_i32_player_bool(
        cx: &Cx,
        _world: World,
        _id: i32,
        _x: i32,
        _y: i32,
        _amount: i32,
        _owner: Option<Player>,
        _noted: bool,
    ) -> Result<GroundItem> {
        crate::eng::api::model::entity::ground_item::ground_item_new_world_i32_i32_i32_i32_player_bool(
            cx, _world, _id, _x, _y, _amount, _owner, _noted,
        )
    }
    pub fn new_world_item_loc(cx: &Cx, _world: World, _loc: ItemLoc) -> Result<GroundItem> {
        crate::eng::api::model::entity::ground_item::ground_item_new_world_item_loc(cx, _world, _loc)
    }
    pub fn remove(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::ground_item::ground_item_remove(cx, self)
    }
    pub fn set_attribute(self, cx: &Cx, _string: &str, _object: Obj) -> Result<()> {
        crate::eng::api::model::entity::ground_item::ground_item_set_attribute(cx, self, _string, _object)
    }
}
