use crate::api::constants::skill::Skill;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.model.Skills`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Skills(pub Handle);
handle!(Skills);
impl Skills {
    pub fn decrement_level(self, cx: &Cx, _skill: i32) -> Result<()> {
        crate::eng::api::model::skills::skills_decrement_level(cx, self, _skill)
    }
    pub fn get_experience(self, cx: &Cx, _skill: i32) -> Result<i32> {
        crate::eng::api::model::skills::skills_get_experience(cx, self, _skill)
    }
    pub fn get_level(self, cx: &Cx, _skill: i32) -> Result<i32> {
        crate::eng::api::model::skills::skills_get_level(cx, self, _skill)
    }
    pub fn get_magic_skills(self, cx: &Cx) -> Result<Arr<Skill>> {
        crate::eng::api::model::skills::skills_get_magic_skills(cx, self)
    }
    pub fn get_max_stat(self, cx: &Cx, _skill: i32) -> Result<i32> {
        crate::eng::api::model::skills::skills_get_max_stat(cx, self, _skill)
    }
    pub fn get_max_stats(self, cx: &Cx) -> Result<Arr<i32>> {
        crate::eng::api::model::skills::skills_get_max_stats(cx, self)
    }
    pub fn get_prayer_skills(self, cx: &Cx) -> Result<Arr<Skill>> {
        crate::eng::api::model::skills::skills_get_prayer_skills(cx, self)
    }
    pub fn normalize(self, cx: &Cx, _skill: i32) -> Result<()> {
        crate::eng::api::model::skills::skills_normalize(cx, self, _skill)
    }
    pub fn send_update_all(self, cx: &Cx) -> Result<()> {
        crate::eng::api::model::skills::skills_send_update_all(cx, self)
    }
    pub fn set_experience(self, cx: &Cx, _skill: i32, _exp: i32) -> Result<()> {
        crate::eng::api::model::skills::skills_set_experience(cx, self, _skill, _exp)
    }
    pub fn set_experience_i32_i64(self, cx: &Cx, _skill: i32, _exp: i64) -> Result<()> {
        crate::eng::api::model::skills::skills_set_experience_i32_i64(cx, self, _skill, _exp)
    }
    pub fn set_level(self, cx: &Cx, _skill: i32, _level: i32) -> Result<()> {
        crate::eng::api::model::skills::skills_set_level(cx, self, _skill, _level)
    }
    pub fn set_level_i32_i32_bool(self, cx: &Cx, _skill: i32, _level: i32, _send_update: bool) -> Result<()> {
        crate::eng::api::model::skills::skills_set_level_i32_i32_bool(cx, self, _skill, _level, _send_update)
    }
    pub fn set_level_to(self, cx: &Cx, _skill: i32, _level: i32) -> Result<()> {
        crate::eng::api::model::skills::skills_set_level_to(cx, self, _skill, _level)
    }
    pub fn subtract_level(self, cx: &Cx, _skill: i32, _amount: i32) -> Result<()> {
        crate::eng::api::model::skills::skills_subtract_level(cx, self, _skill, _amount)
    }
}
