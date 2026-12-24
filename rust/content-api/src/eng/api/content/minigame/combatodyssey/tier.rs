//! `Tier` (content/minigame/combatodyssey/Tier.java), as `CombatOdysseyData.load` makes it.

use super::task::task;
use crate::api::content::minigame::combatodyssey::task::Task;
use crate::api::content::minigame::combatodyssey::tier::Tier;
use crate::cx::Cx;
use crate::fault::Result;
use crate::handle::HandleType;
use crate::lang::{Arr, List};
use std::rc::Rc;

/// The tier; its `tierId`, which nothing reads, is not kept.
pub(crate) struct TierObj {
    pub(crate) tasks: List<Task>,
    pub(crate) tier_master_id: i32,
    pub(crate) rewards: List<(i32, i32)>,
}

fn tier(cx: &Cx, this: Tier) -> Result<Rc<TierObj>> {
    cx.content().heap.get::<TierObj>(this.handle())
}

/// `getTask` (Tier.java:20-26): none past the tasks.
pub fn tier_get_task(cx: &Cx, this: Tier, task_id: i32) -> Result<Option<Task>> {
    let t = tier(cx, this)?;
    Ok(if (0..t.tasks.size()).contains(&task_id) { Some(t.tasks.get(task_id)?) } else { None })
}

/// `getTasks`: the tier's own list.
pub fn tier_get_tasks(cx: &Cx, this: Tier) -> Result<List<Task>> {
    Ok(tier(cx, this)?.tasks.clone())
}

/// `getTasksAndCounts` (Tier.java:36-44): each task's kills, a space, its description.
pub fn tier_get_tasks_and_counts(cx: &Cx, this: Tier) -> Result<Arr<Option<String>>> {
    let t = tier(cx, this)?;
    let mut out = Vec::new();
    for i in 0..t.tasks.size() {
        let k = task(cx, t.tasks.get(i)?)?;
        out.push(Some(format!("{} {}", k.kills, k.description)));
    }
    Ok(Arr::from_vec(out))
}

pub fn tier_get_total_tasks(cx: &Cx, this: Tier) -> Result<i32> {
    Ok(tier(cx, this)?.tasks.size())
}

pub fn tier_get_tier_master_id(cx: &Cx, this: Tier) -> Result<i32> {
    Ok(tier(cx, this)?.tier_master_id)
}

/// `getRewards`: the tier's own list.
pub fn tier_get_rewards(cx: &Cx, this: Tier) -> Result<List<(i32, i32)>> {
    Ok(tier(cx, this)?.rewards.clone())
}
