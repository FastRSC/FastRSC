use crate::api::model::entity::entity::Entity;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::player::player::Player;
use crate::api::model::point::Point;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.world.region.Region`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Region(pub Handle);
handle!(Region);
impl Region {
    pub fn get_game_object(self, cx: &Cx, _location: Point, _entity: Entity) -> Result<Option<GameObject>> {
        crate::eng::api::model::world::region::region::region_get_game_object(cx, self, _location, _entity)
    }
    pub fn get_game_object_point(self, cx: &Cx, _location: Point) -> Result<Option<GameObject>> {
        crate::eng::api::model::world::region::region::region_get_game_object_point(cx, self, _location)
    }
    pub fn get_players(self, cx: &Cx) -> Result<List<Player>> {
        crate::eng::api::model::world::region::region::region_get_players(cx, self)
    }
    pub fn to_string(
        self,
        cx: &Cx,
        _debug_players: bool,
        _debug_npcs: bool,
        _debug_items: bool,
        _debug_objects: bool,
    ) -> Result<String> {
        crate::eng::api::model::world::region::region::region_to_string(
            cx,
            self,
            _debug_players,
            _debug_npcs,
            _debug_items,
            _debug_objects,
        )
    }
}
