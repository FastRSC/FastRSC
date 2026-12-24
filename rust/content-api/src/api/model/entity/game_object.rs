use crate::api::external::door_def::DoorDef;
use crate::api::external::game_object_def::GameObjectDef;
use crate::api::external::game_object_loc::GameObjectLoc;
use crate::api::model::entity::entity::Entity;
use crate::api::model::point::Point;
use crate::api::model::world::world::World;
use crate::api::server_configuration::ServerConfiguration;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.entity.GameObject`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GameObject(pub Handle);
handle!(GameObject);
impl GameObject {
    pub fn get_attribute<T: crate::handle::FromObj>(
        self,
        cx: &Cx,
        _string: &str,
        _fail: Option<T>,
    ) -> Result<Option<T>> {
        crate::eng::api::model::entity::game_object::game_object_get_attribute(cx, self, _string, _fail)
    }
    pub fn get_config(self, cx: &Cx) -> Result<ServerConfiguration> {
        crate::eng::api::model::entity::game_object::game_object_get_config(cx, self)
    }
    pub fn get_direction(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::game_object::game_object_get_direction(cx, self)
    }
    pub fn get_door_def(self, cx: &Cx) -> Result<Option<DoorDef>> {
        crate::eng::api::model::entity::game_object::game_object_get_door_def(cx, self)
    }
    pub fn get_game_object_def(self, cx: &Cx) -> Result<Option<GameObjectDef>> {
        crate::eng::api::model::entity::game_object::game_object_get_game_object_def(cx, self)
    }
    pub fn get_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::game_object::game_object_get_id(cx, self)
    }
    pub fn get_loc(self, cx: &Cx) -> Result<GameObjectLoc> {
        crate::eng::api::model::entity::game_object::game_object_get_loc(cx, self)
    }
    pub fn get_location(self, cx: &Cx) -> Result<Option<Point>> {
        crate::eng::api::model::entity::game_object::game_object_get_location(cx, self)
    }
    pub fn get_owner(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::model::entity::game_object::game_object_get_owner(cx, self)
    }
    pub fn get_type(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::game_object::game_object_get_type(cx, self)
    }
    pub fn get_world(self, cx: &Cx) -> Result<World> {
        crate::eng::api::model::entity::game_object::game_object_get_world(cx, self)
    }
    pub fn get_x(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::game_object::game_object_get_x(cx, self)
    }
    pub fn get_y(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::game_object::game_object_get_y(cx, self)
    }
    pub fn is_removed(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::game_object::game_object_is_removed(cx, self)
    }
    pub fn new(
        cx: &Cx,
        _world: World,
        _location: Option<Point>,
        _id: i32,
        _direction: i32,
        _type_: i32,
    ) -> Result<GameObject> {
        crate::eng::api::model::entity::game_object::game_object_new(cx, _world, _location, _id, _direction, _type_)
    }
    pub fn new_world_game_object_loc(cx: &Cx, _world: World, _loc: GameObjectLoc) -> Result<GameObject> {
        crate::eng::api::model::entity::game_object::game_object_new_world_game_object_loc(cx, _world, _loc)
    }
    pub fn new_world_point_i32_i32_i32_str(
        cx: &Cx,
        _world: World,
        _location: Option<Point>,
        _id: i32,
        _direction: i32,
        _type_: i32,
        _owner: Option<&str>,
    ) -> Result<GameObject> {
        crate::eng::api::model::entity::game_object::game_object_new_world_point_i32_i32_i32_str(
            cx, _world, _location, _id, _direction, _type_, _owner,
        )
    }
    pub fn remove_attribute(self, cx: &Cx, _string: &str) -> Result<()> {
        crate::eng::api::model::entity::game_object::game_object_remove_attribute(cx, self, _string)
    }
    pub fn set_attribute(self, cx: &Cx, _string: &str, _object: Obj) -> Result<()> {
        crate::eng::api::model::entity::game_object::game_object_set_attribute(cx, self, _string, _object)
    }
}
impl From<GameObject> for Entity {
    fn from(x: GameObject) -> Entity {
        Entity(x.0)
    }
}
