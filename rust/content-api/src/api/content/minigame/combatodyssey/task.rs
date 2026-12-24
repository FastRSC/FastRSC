#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.minigame.combatodyssey.Task`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Task(pub Handle);
handle!(Task);
impl Task {
    pub fn get_description(self, cx: &Cx) -> Result<String> {
        crate::eng::api::content::minigame::combatodyssey::task::task_get_description(cx, self)
    }
    pub fn get_kills(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::content::minigame::combatodyssey::task::task_get_kills(cx, self)
    }
    pub fn get_monster_info_dialog(self, cx: &Cx) -> Result<Arr<Option<String>>> {
        crate::eng::api::content::minigame::combatodyssey::task::task_get_monster_info_dialog(cx, self)
    }
    pub fn get_npc_ids(self, cx: &Cx) -> Result<Arr<i32>> {
        crate::eng::api::content::minigame::combatodyssey::task::task_get_npc_ids(cx, self)
    }
    pub fn get_task_id(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::content::minigame::combatodyssey::task::task_get_task_id(cx, self)
    }
}
