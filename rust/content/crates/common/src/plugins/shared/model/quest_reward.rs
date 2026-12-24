// Translated from fastrsc/content/plugins/shared/model/QuestReward.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::shared::model::xp_reward::XPReward;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

/// The static fields of `QuestReward` that are no constants, one set per world.
pub struct QuestRewardStatics {
    pub none: Field<Rc<QuestReward>>,
}
impl Statics for QuestRewardStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_none: Rc<QuestReward> = QuestReward::new(cx, 0, Arr::filled(0, None)?)?;
        Ok(QuestRewardStatics { none: Field::new(st_none) })
    }
}
pub struct QuestReward {
    me: Weak<QuestReward>,
    pub quest_points: Field<i32>,
    pub xp_rewards: Field<Option<Arr<Rc<XPReward>>>>,
}
impl QuestReward {
    pub fn new(cx: &Cx, quest_points: i32, xp_rewards: Arr<Option<Rc<XPReward>>>) -> Result<Rc<QuestReward>> {
        #[allow(unused_mut)]
        let mut this_quest_points: i32 = 0;
        #[allow(unused_mut)]
        let mut this_xp_rewards: Option<Arr<Rc<XPReward>>> = None;
        this_quest_points = quest_points;
        this_xp_rewards = Some(Arr::from_vec(xp_rewards.to_vec()).present()?);
        Ok(Rc::new_cyclic(|me| QuestReward {
            me: me.clone(),
            quest_points: Field::new(this_quest_points),
            xp_rewards: Field::new(this_xp_rewards),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<QuestReward> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(self.quest_points.get());
    }
    pub fn get_xp_rewards(&self, cx: &Cx) -> Result<Option<Arr<Rc<XPReward>>>> {
        return Ok(self.xp_rewards.get());
    }
}
