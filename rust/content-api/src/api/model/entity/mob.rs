use crate::api::model::point::Point;
use crate::api::model::walking_queue::WalkingQueue;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.entity.Mob`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Mob(pub Handle);
handle!(Mob);
impl Mob {
    pub fn get_index(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::model::entity::mob::mob_get_index(cx, self)
    }
    pub fn get_location(self, cx: &Cx) -> Result<Option<Point>> {
        crate::eng::api::model::entity::mob::mob_get_location(cx, self)
    }
    pub fn get_walking_queue(self, cx: &Cx) -> Result<WalkingQueue> {
        crate::eng::api::model::entity::mob::mob_get_walking_queue(cx, self)
    }
    pub fn get_world(self, cx: &Cx) -> Result<World> {
        crate::eng::api::model::entity::mob::mob_get_world(cx, self)
    }
    pub fn is_npc(self, cx: &Cx) -> Result<bool> {
        crate::eng::api::model::entity::mob::mob_is_npc(cx, self)
    }
    pub fn reset_path(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::entity::mob::mob_reset_path(cx, self)
    }
    pub fn set_location_point_bool(self, cx: &Cx, _point: Option<Point>, _teleported: bool) -> Result<()> {
        crate::eng::api::model::entity::mob::mob_set_location_point_bool(cx, self, _point, _teleported)
    }
}
