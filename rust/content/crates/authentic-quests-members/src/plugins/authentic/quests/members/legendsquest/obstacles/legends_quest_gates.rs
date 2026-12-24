// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/obstacles/LegendsQuestGates.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_door_game_object_player_i32;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LegendsQuestGates {
    me: Weak<LegendsQuestGates>,
}
impl LegendsQuestGates {
    pub const LEGENDS_HALL_DOOR: i32 = 1080;
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestGates>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestGates { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestGates> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for LegendsQuestGates {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == LegendsQuestGates::LEGENDS_HALL_DOOR);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == LegendsQuestGates::LEGENDS_HALL_DOOR {
                if fastrsc_java::string::equals_ignore_case(&command, "open") {
                    if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 11)
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)?
                            == (-1))
                    {
                        do_door_game_object_player_i32(cx, obj, player, 497)?;
                        player.message(cx, Some("You open the impressive wooden doors."))?;
                        if player.get_y(cx)? <= 539 {
                            player.teleport(cx, 513, 541)?;
                        } else {
                            player.teleport(cx, 513, 539)?;
                        }
                    } else {
                        mes(cx, &["You need to complete the Legends Guild Quest"])?;
                        delay(cx, 2).await?;
                        mes(cx, &["before you can enter the Legends Guild"])?;
                        delay(cx, 2).await?;
                    }
                } else if fastrsc_java::string::equals_ignore_case(&command, "search") {
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            }
            Ok(())
        })
    }
}
