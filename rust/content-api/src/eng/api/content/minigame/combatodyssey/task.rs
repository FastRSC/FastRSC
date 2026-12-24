//! `Task` (content/minigame/combatodyssey/Task.java), as `CombatOdysseyData.load` makes it.

use crate::api::content::minigame::combatodyssey::task::Task;
use crate::cx::Cx;
use crate::fault::Result;
use crate::handle::HandleType;
use crate::lang::Arr;
use std::rc::Rc;

pub(crate) struct TaskObj {
    pub(crate) task_id: i32,
    pub(crate) description: String,
    pub(crate) npc_ids: Arr<i32>,
    pub(crate) kills: i32,
    pub(crate) monster_info_dialog: Arr<Option<String>>,
}

pub(crate) fn task(cx: &Cx, this: Task) -> Result<Rc<TaskObj>> {
    cx.content().heap.get::<TaskObj>(this.handle())
}

pub fn task_get_task_id(cx: &Cx, this: Task) -> Result<i32> {
    Ok(task(cx, this)?.task_id)
}

pub fn task_get_description(cx: &Cx, this: Task) -> Result<String> {
    Ok(task(cx, this)?.description.clone())
}

/// `getNpcIds`: the task's own array.
pub fn task_get_npc_ids(cx: &Cx, this: Task) -> Result<Arr<i32>> {
    Ok(task(cx, this)?.npc_ids.clone())
}

pub fn task_get_kills(cx: &Cx, this: Task) -> Result<i32> {
    Ok(task(cx, this)?.kills)
}

/// `getMonsterInfoDialog`: the task's own array.
pub fn task_get_monster_info_dialog(cx: &Cx, this: Task) -> Result<Arr<Option<String>>> {
    Ok(task(cx, this)?.monster_info_dialog.clone())
}
