use crate::api::content::minigame::combatodyssey::task::Task;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.minigame.combatodyssey.Tier`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Tier(pub Handle);
handle!(Tier);
impl Tier {
    pub fn get_rewards(self, cx: &Cx) -> Result<List<(i32, i32)>> {
        crate::eng::api::content::minigame::combatodyssey::tier::tier_get_rewards(cx, self)
    }
    pub fn get_task(self, cx: &Cx, _task_id: i32) -> Result<Option<Task>> {
        crate::eng::api::content::minigame::combatodyssey::tier::tier_get_task(cx, self, _task_id)
    }
    pub fn get_tasks(self, cx: &Cx) -> Result<List<Task>> {
        crate::eng::api::content::minigame::combatodyssey::tier::tier_get_tasks(cx, self)
    }
    pub fn get_tasks_and_counts(self, cx: &Cx) -> Result<Arr<Option<String>>> {
        crate::eng::api::content::minigame::combatodyssey::tier::tier_get_tasks_and_counts(cx, self)
    }
    pub fn get_tier_master_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::content::minigame::combatodyssey::tier::tier_get_tier_master_id(cx, self)
    }
    pub fn get_total_tasks(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::content::minigame::combatodyssey::tier::tier_get_total_tasks(cx, self)
    }
}
