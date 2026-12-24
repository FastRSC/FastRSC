#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.constants.Skills`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Skills(pub Handle);
handle!(Skills);
impl Skills {
    pub fn get_skill_index(self, cx: &Cx, _skill_name: &str) -> Result<i32> {
        crate::eng::api::constants::skills::skills_get_skill_index(cx, self, _skill_name)
    }
    pub fn get_skill_name(self, cx: &Cx, _skill_index: i32) -> Result<String> {
        crate::eng::api::constants::skills::skills_get_skill_name(cx, self, _skill_index)
    }
    pub fn get_skills_count(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::constants::skills::skills_get_skills_count(cx, self)
    }
}
pub const AGGRESSIVE_MODE: i32 = 1;
pub const CONTROLLED_MODE: i32 = 0;
pub const CRAFTING: &str = "CRAFTING";
pub const NONE: &str = "NONE";
