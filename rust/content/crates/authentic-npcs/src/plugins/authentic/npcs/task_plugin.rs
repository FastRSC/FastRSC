// Translated from fastrsc/content/plugins/authentic/npcs/TaskPlugin.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::content::achievement::achievement::Achievement;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::menu::menu::Menu;
use fastrsc_content_api::api::plugins::menu::option::OptionHooks;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct TaskPlugin {
    me: Weak<TaskPlugin>,
}
impl TaskPlugin {
    pub fn new(cx: &Cx) -> Result<Rc<TaskPlugin>> {
        Ok(Rc::new_cyclic(|me| TaskPlugin { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<TaskPlugin> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for TaskPlugin {
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let available_tasks: List<Achievement> = player
                .get_world(cx)?
                .get_server(cx)?
                .get_achievement_system(cx)?
                .get_available_quests_for_entity(cx, player, obj.into())?;
            if available_tasks.size() > 1 {
                player.message(cx, Some("You can get multiple tasks from this object"))?;
                let menu: Menu = Menu::new(cx)?;
                for task in available_tasks.to_vec() {
                    menu.add_option(
                        cx,
                        fastrsc_content_api::api::plugins::menu::option::Option::new_with(
                            cx,
                            &task.get_name(cx)?,
                            Rc::new(TaskPluginAnon1 { outer: self.rc() }),
                        )?,
                    )?;
                }
                menu.show_menu(cx, player)?;
            } else if available_tasks.size() == 1 {
                //AchievementSystem.triggerTask(player, obj, availableTasks.get(0));
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(player
            .get_world(cx)?
            .get_server(cx)?
            .get_achievement_system(cx)?
            .get_available_quests_for_entity(cx, player, obj.into())?
            .size()
            > 0);
    }
}
impl TalkNpcTrigger for TaskPlugin {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let available_tasks: List<Achievement> = player
                .get_world(cx)?
                .get_server(cx)?
                .get_achievement_system(cx)?
                .get_available_quests_for_entity(cx, player, n.into())?;
            if available_tasks.size() > 1 {
                player.message(cx, Some("You can get multiple tasks from this character"))?;
                let menu: Menu = Menu::new(cx)?;
                for task in available_tasks.to_vec() {
                    menu.add_option(
                        cx,
                        fastrsc_content_api::api::plugins::menu::option::Option::new_with(
                            cx,
                            &task.get_name(cx)?,
                            Rc::new(TaskPluginAnon2 { outer: self.rc() }),
                        )?,
                    )?;
                }
                menu.show_menu(cx, player)?;
            } else if available_tasks.size() == 1 {
                //AchievementSystem.triggerTask(p, n, availableTasks.get(0));
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(player
            .get_world(cx)?
            .get_server(cx)?
            .get_achievement_system(cx)?
            .get_available_quests_for_entity(cx, player, n.into())?
            .size()
            > 0);
    }
}
pub struct TaskPluginAnon1 {
    outer: Rc<TaskPlugin>,
}
impl OptionHooks for TaskPluginAnon1 {
    fn action(&self, cx: &Cx, this: fastrsc_content_api::api::plugins::menu::option::Option) -> Result<()> {
        Ok(())
        //AchievementSystem.triggerTask(player, obj, task);
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.npcs.TaskPlugin$1"
    }
}
pub struct TaskPluginAnon2 {
    outer: Rc<TaskPlugin>,
}
impl OptionHooks for TaskPluginAnon2 {
    fn action(&self, cx: &Cx, this: fastrsc_content_api::api::plugins::menu::option::Option) -> Result<()> {
        Ok(())
        //AchievementSystem.triggerTask(p, n, task);
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.npcs.TaskPlugin$2"
    }
}
