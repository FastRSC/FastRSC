use crate::api::model::world::area::Area;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.world.Areas`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Areas(pub Handle);
handle!(Areas);
pub fn get_area(cx: &Cx, _name: &str) -> Result<Option<Area>> {
    crate::eng::api::model::world::areas::get_area(cx, _name)
}
