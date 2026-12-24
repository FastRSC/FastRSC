// Translated from fastrsc/content/plugins/authentic/skills/prayer/Prayer.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::get_max_level;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Prayer {
    me: Weak<Prayer>,
}
impl Prayer {
    pub fn new(cx: &Cx) -> Result<Rc<Prayer>> {
        Ok(Rc::new_cyclic(|me| Prayer { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Prayer> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for Prayer {
    fn on_op_loc<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        object: GameObject,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let wants_recharge: bool = fastrsc_java::string::equals_ignore_case(&command, "recharge at");
            let allow_recharge: bool = !player.get_config(cx)?.lacks_prayers(cx)?;
            if wants_recharge && (!allow_recharge) {
                player.message(cx, Some("World does not feature prayers!"))?;
            } else if wants_recharge && allow_recharge {
                let max_pray: i32 = get_max_level(cx, Some(player), skill::prayer(cx)?.id(cx)?)?
                    + (if object.get_id(cx)? == 200 { 2 } else { 0 });
                if get_current_level(cx, Some(player), skill::prayer(cx)?.id(cx)?)? == max_pray {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("You already have full prayer points"),
                    )?;
                // The drain's count is kept, a deliberate deviation (design §2, U200).
                } else {
                    player.player_server_message(cx, MessageType::QUEST, Some("You recharge your prayer points"))?;
                    player.play_sound(cx, "recharge")?;
                    let send_update: bool = player.get_client_limitations(cx)?.supports_skill_update(cx)?;
                    if get_current_level(cx, Some(player), skill::prayer(cx)?.id(cx)?)? < max_pray {
                        player.get_skills(cx)?.set_level_i32_i32_bool(
                            cx,
                            skill::prayer(cx)?.id(cx)?,
                            max_pray,
                            send_update,
                        )?;
                        if !send_update {
                            player.get_skills(cx)?.send_update_all(cx)?;
                        }
                    }
                }
            }
            // chaos altar in Yanille dungeon is a trapdoor
            if wants_recharge && ((object.get_id(cx)? == 625) && (object.get_y(cx)? == 3573)) {
                delay_none(cx).await?;
                mes(cx, &["Suddenly a trapdoor opens beneath you"])?;
                delay(cx, 3).await?;
                player.teleport(cx, 608, 3525)?;
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(command == "recharge at");
    }
}
