// Translated from fastrsc/content/plugins/authentic/misc/Dummy.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Dummy {
    me: Weak<Dummy>,
}
impl Dummy {
    pub fn new(cx: &Cx) -> Result<Rc<Dummy>> {
        Ok(Rc::new_cyclic(|me| Dummy { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Dummy> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for Dummy {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 49) || (obj.get_id(cx)? == 562));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 49 {
                // Dummy
                mes(cx, &["You swing at the dummy"])?;
                delay(cx, 5).await?;
                player.player_server_message(cx, MessageType::QUEST, Some("You hit the dummy"))?;
                action_sender::send_sound(cx, player, Some("combat1"))?;
                if player.get_skills(cx)?.get_level(cx, skill::attack(cx)?.id(cx)?)? <= 7 {
                    // this situation not found in replays
                    player.inc_exp(cx, skill::attack(cx)?.id(cx)?, 20, true)?;
                } else {
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("There is nothing more you can learn from hitting a dummy"),
                    )?;
                }
            } else if obj.get_id(cx)? == 562 {
                // fight Dummy
                let mut grant_xp: bool = false;
                if player.get_cache(cx)?.has_key(cx, Some("combat_dummy"))? {
                    if player.get_cache(cx)?.get_int(cx, "combat_dummy")? < 10 {
                        player.get_cache(cx)?.set(
                            cx,
                            "combat_dummy",
                            player.get_cache(cx)?.get_int(cx, "combat_dummy")? + 1,
                        )?;
                        grant_xp = true;
                    }
                } else {
                    player.get_cache(cx)?.set(cx, "combat_dummy", 1)?;
                    grant_xp = true;
                }
                if grant_xp {
                    player.inc_exp(cx, skill::attack(cx)?.id(cx)?, 200, true)?;
                }
                mes(cx, &["You swing at the dummy"])?;
                delay(cx, 5).await?;
                player.player_server_message(cx, MessageType::QUEST, Some("You hit the dummy"))?;
                action_sender::send_sound(cx, player, Some("combat1"))?;
                if !grant_xp {
                    // this situation not found in replays
                    player.player_server_message(
                        cx,
                        MessageType::QUEST,
                        Some("There is nothing more you can learn from hitting this dummy"),
                    )?;
                }
            }
            Ok(())
        })
    }
}
