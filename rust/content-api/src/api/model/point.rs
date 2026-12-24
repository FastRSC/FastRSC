use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.Point`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Point(pub Handle);
handle!(Point);
impl Point {
    pub fn to_java_string(self, cx: &Cx) -> Result<String> {
        crate::eng::api::model::point::point_to_java_string(cx, self)
    }
    pub fn around_tutorial_rat_zone(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_around_tutorial_rat_zone(cx, self)
    }
    pub fn equals(self, cx: &Cx, _o: Obj) -> Result<bool> {
        crate::eng::api::model::point::point_equals(cx, self, _o)
    }
    pub fn from_hopper(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_from_hopper(cx, self)
    }
    pub fn furthest_walkable_tile(self, cx: &Cx, _world: World, _radius: i32) -> Result<Point> {
        crate::eng::api::model::point::point_furthest_walkable_tile(cx, self, _world, _radius)
    }
    pub fn get_x(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::point::point_get_x(cx, self)
    }
    pub fn get_y(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::point::point_get_y(cx, self)
    }
    pub fn in_ardougne(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_in_ardougne(cx, self)
    }
    pub fn in_bounds(self, cx: &Cx, _x1: i32, _y1: i32, _x2: i32, _y2: i32) -> Result<bool> {
        crate::eng::api::model::point::point_in_bounds(cx, self, _x1, _y1, _x2, _y2)
    }
    pub fn in_dwarf_area(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_in_dwarf_area(cx, self)
    }
    pub fn in_free_wild(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_in_free_wild(cx, self)
    }
    pub fn in_hero_quest_range_room(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_in_hero_quest_range_room(cx, self)
    }
    pub fn in_karamja(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_in_karamja(cx, self)
    }
    pub fn in_mage_arena(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_in_mage_arena(cx, self)
    }
    pub fn in_mod_room(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_in_mod_room(cx, self)
    }
    pub fn in_platform_area(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_in_platform_area(cx, self)
    }
    pub fn in_tourist_trap_cave(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_in_tourist_trap_cave(cx, self)
    }
    pub fn in_varrock(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_in_varrock(cx, self)
    }
    pub fn in_wilderness(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_in_wilderness(cx, self)
    }
    pub fn is_around_boulder_rock(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_is_around_boulder_rock(cx, self)
    }
    pub fn is_around_totem_pole(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_is_around_totem_pole(cx, self)
    }
    pub fn is_in_bank(self, cx: &Cx, _map_data: i32) -> Result<bool> {
        crate::eng::api::model::point::point_is_in_bank(cx, self, _map_data)
    }
    pub fn is_in_fisher_king_realm(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_is_in_fisher_king_realm(cx, self)
    }
    pub fn is_in_saradomin_monks_place(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_is_in_saradomin_monks_place(cx, self)
    }
    pub fn is_in_seers_party_hall(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_is_in_seers_party_hall(cx, self)
    }
    pub fn is_in_seers_party_hall_downstairs(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_is_in_seers_party_hall_downstairs(cx, self)
    }
    pub fn is_in_seers_party_hall_upstairs(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_is_in_seers_party_hall_upstairs(cx, self)
    }
    pub fn is_in_watchtower_pedestal(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_is_in_watchtower_pedestal(cx, self)
    }
    pub fn is_in_zamorak_monks_place(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_is_in_zamorak_monks_place(cx, self)
    }
    pub fn is_inside_flame_wall(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_is_inside_flame_wall(cx, self)
    }
    pub fn is_inside_grand_tree_ground(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_is_inside_grand_tree_ground(cx, self)
    }
    pub fn new(cx: &Cx, _x: i32, _y: i32) -> Result<Point> {
        crate::eng::api::model::point::point_new(cx, _x, _y)
    }
    pub fn on_black_hole(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_on_black_hole(cx, self)
    }
    pub fn on_tutorial_island(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::point::point_on_tutorial_island(cx, self)
    }
    pub fn point_to_jagex_point(self, cx: &Cx) -> Result<String> {
        crate::eng::api::model::point::point_point_to_jagex_point(cx, self)
    }
    pub fn return_location_name(self, cx: &Cx) -> Result<String> {
        crate::eng::api::model::point::point_return_location_name(cx, self)
    }
    pub fn to_string(self, cx: &Cx) -> Result<String> {
        crate::eng::api::model::point::point_to_string(cx, self)
    }
    pub fn wilderness_level(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::point::point_wilderness_level(cx, self)
    }
    pub fn within_range(self, cx: &Cx, _point: Option<Point>, _radius: i32) -> Result<bool> {
        crate::eng::api::model::point::point_within_range(cx, self, _point, _radius)
    }
}
pub const BAD_COORDINATE_LENGTH: i32 = 0;
pub const NOT_A_NUMBER: i32 = 1;
pub const UNABLE_TO_CONVERT: i32 = -10000;
pub fn jagex_point_to_point(cx: &Cx, _jagex_point: Option<&str>) -> Result<Point> {
    crate::eng::api::model::point::jagex_point_to_point(cx, _jagex_point)
}
pub fn location(cx: &Cx, _x: i32, _y: i32) -> Result<Point> {
    crate::eng::api::model::point::location(cx, _x, _y)
}
