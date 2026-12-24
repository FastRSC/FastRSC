use crate::api::external::object_fish_def::ObjectFishDef;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.external.ObjectFishingDef`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ObjectFishingDef(pub Handle);
handle!(ObjectFishingDef);
impl ObjectFishingDef {
    pub fn fishing_attempt_result(self, cx: &Cx, _level: i32) -> Result<Option<ObjectFishDef>> {
        crate::eng::api::external::object_fishing_def::object_fishing_def_fishing_attempt_result(cx, self, _level)
    }
    pub fn get_bait_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_fishing_def::object_fishing_def_get_bait_id(cx, self)
    }
    pub fn get_depletion(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_fishing_def::object_fishing_def_get_depletion(cx, self)
    }
    pub fn get_fish_defs(self, cx: &Cx) -> Result<Arr<Option<ObjectFishDef>>> {
        crate::eng::api::external::object_fishing_def::object_fishing_def_get_fish_defs(cx, self)
    }
    pub fn get_net_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_fishing_def::object_fishing_def_get_net_id(cx, self)
    }
    pub fn get_req_level(self, cx: &Cx, _world: World) -> Result<i32> {
        crate::eng::api::external::object_fishing_def::object_fishing_def_get_req_level(cx, self, _world)
    }
    pub fn get_respawn_time(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::external::object_fishing_def::object_fishing_def_get_respawn_time(cx, self)
    }
}
