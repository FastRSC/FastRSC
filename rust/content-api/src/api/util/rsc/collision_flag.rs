#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.rsc.CollisionFlag`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct CollisionFlag(pub Handle);
handle!(CollisionFlag);
pub fn east_blocked(cx: &Cx) -> Result<i32> {
    crate::eng::api::util::rsc::collision_flag::east_blocked(cx)
}
pub fn full_block(cx: &Cx) -> Result<i32> {
    crate::eng::api::util::rsc::collision_flag::full_block(cx)
}
pub fn north_blocked(cx: &Cx) -> Result<i32> {
    crate::eng::api::util::rsc::collision_flag::north_blocked(cx)
}
pub fn south_blocked(cx: &Cx) -> Result<i32> {
    crate::eng::api::util::rsc::collision_flag::south_blocked(cx)
}
pub fn west_blocked(cx: &Cx) -> Result<i32> {
    crate::eng::api::util::rsc::collision_flag::west_blocked(cx)
}
