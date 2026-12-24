use crate::api::model::point::Point;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.GameObjectLoc`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GameObjectLoc(pub Handle);
handle!(GameObjectLoc);
impl GameObjectLoc {
    pub fn get_location(self, cx: &Cx) -> Result<Option<Point>> {
        crate::eng::api::external::game_object_loc::game_object_loc_get_location(cx, self)
    }
    pub fn get_x(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::game_object_loc::game_object_loc_get_x(cx, self)
    }
    pub fn get_y(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::game_object_loc::game_object_loc_get_y(cx, self)
    }
    pub fn new(cx: &Cx, _id: i32, _location: Point, _direction: i32, _type_: i32) -> Result<GameObjectLoc> {
        crate::eng::api::external::game_object_loc::game_object_loc_new(cx, _id, _location, _direction, _type_)
    }
}
