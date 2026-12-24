use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::ground_item::GroundItem;
use crate::api::model::entity::npc::npc::Npc;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.ViewArea`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ViewArea(pub Handle);
handle!(ViewArea);
impl ViewArea {
    pub fn get_game_object(self, cx: &Cx, _id: i32, _x: i32, _y: i32) -> Result<Option<GameObject>> {
        crate::eng::api::model::view_area::view_area_get_game_object(cx, self, _id, _x, _y)
    }
    pub fn get_game_object_point(self, cx: &Cx, _location: Option<Point>) -> Result<Option<GameObject>> {
        crate::eng::api::model::view_area::view_area_get_game_object_point(cx, self, _location)
    }
    pub fn get_game_objects_in_view(self, cx: &Cx) -> Result<List<GameObject>> {
        crate::eng::api::model::view_area::view_area_get_game_objects_in_view(cx, self)
    }
    pub fn get_ground_item(self, cx: &Cx, _location: Point) -> Result<Option<GroundItem>> {
        crate::eng::api::model::view_area::view_area_get_ground_item(cx, self, _location)
    }
    pub fn get_npcs_in_view(self, cx: &Cx) -> Result<List<Npc>> {
        crate::eng::api::model::view_area::view_area_get_npcs_in_view(cx, self)
    }
    pub fn get_players_in_view(self, cx: &Cx) -> Result<List<Player>> {
        crate::eng::api::model::view_area::view_area_get_players_in_view(cx, self)
    }
}
