#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.achievement.Achievement`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Achievement(pub Handle);
handle!(Achievement);
impl Achievement {
    pub fn get_name(self, cx: &Cx) -> Result<String> {
        crate::eng::api::content::achievement::achievement::achievement_get_name(cx, self)
    }
}
