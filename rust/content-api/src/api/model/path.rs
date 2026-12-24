use crate::api::model::entity::mob::Mob;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.Path`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Path(pub Handle);
handle!(Path);
impl Path {
    pub fn add_step(self, cx: &Cx, _x: i32, _y: i32) -> Result<()> {
        crate::eng::api::model::path::path_add_step(cx, self, _x, _y)
    }
    pub fn finish(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::path::path_finish(cx, self)
    }
    pub fn new(cx: &Cx, _mob: Mob, _type_: PathType) -> Result<Path> {
        crate::eng::api::model::path::path_new(cx, _mob, _type_)
    }
}

/// `fastrsc.content.api.model.Path.PathType`.
java_enum!(PathType { WALK_TO_POINT, WALK_TO_ENTITY });
