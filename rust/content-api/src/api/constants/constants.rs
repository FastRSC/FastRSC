use crate::api::constants::skills::Skills;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.constants.Constants`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Constants(pub Handle);
handle!(Constants);
impl Constants {
    pub fn get_skills(self, cx: &Cx) -> Result<Skills> {
        crate::eng::api::constants::constants::constants_get_skills(cx, self)
    }
}
pub const GLORY_TELEPORT_LIMIT: i32 = 30;
