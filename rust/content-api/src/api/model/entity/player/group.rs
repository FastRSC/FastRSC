use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.entity.player.Group`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Group(pub Handle);
handle!(Group);
pub fn group_names(cx: &Cx) -> Result<Map<i32, String>> {
    crate::eng::api::model::entity::player::group::group_names(cx)
}
pub const USER: i32 = 10;
pub fn get_staff_prefix(cx: &Cx, _world: World, _group_id: i32) -> Result<String> {
    crate::eng::api::model::entity::player::group::get_staff_prefix(cx, _world, _group_id)
}
