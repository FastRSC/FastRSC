// Translated from fastrsc/content/plugins/shared/model/XPReward.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::skill::Skill;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct XPReward {
    me: Weak<XPReward>,
    pub skill: Field<Option<Skill>>,
    pub base_xp: Field<i32>,
    pub var_xp: Field<i32>,
}
impl XPReward {
    pub fn new(cx: &Cx, skill: Skill, base_xp: i32, var_xp: i32) -> Result<Rc<XPReward>> {
        #[allow(unused_mut)]
        let mut this_skill: Option<Skill> = None;
        #[allow(unused_mut)]
        let mut this_base_xp: i32 = 0;
        #[allow(unused_mut)]
        let mut this_var_xp: i32 = 0;
        this_skill = Some(skill);
        this_base_xp = base_xp;
        this_var_xp = var_xp;
        Ok(Rc::new_cyclic(|me| XPReward {
            me: me.clone(),
            skill: Field::new(this_skill),
            base_xp: Field::new(this_base_xp),
            var_xp: Field::new(this_var_xp),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<XPReward> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_skill(&self, cx: &Cx) -> Result<Option<Skill>> {
        return Ok(self.skill.get());
    }
    pub fn get_base_xp(&self, cx: &Cx) -> Result<i32> {
        return Ok(self.base_xp.get());
    }
    pub fn get_var_xp(&self, cx: &Cx) -> Result<i32> {
        return Ok(self.var_xp.get());
    }
    pub fn copy_to(&self, cx: &Cx, skill: Skill) -> Result<Rc<XPReward>> {
        return Ok(XPReward::new(cx, skill, self.base_xp.get(), self.var_xp.get())?);
    }
}
