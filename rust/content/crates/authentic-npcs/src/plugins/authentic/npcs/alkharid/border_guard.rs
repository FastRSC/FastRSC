// Translated from fastrsc/content/plugins/authentic/npcs/alkharid/BorderGuard.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct BorderGuard {
    me: Weak<BorderGuard>,
}
impl BorderGuard {
    pub fn new(cx: &Cx) -> Result<Rc<BorderGuard>> {
        Ok(Rc::new_cyclic(|me| BorderGuard { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<BorderGuard> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn walk_then_teleport(
        cx: &Cx,
        player: Player,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        bubble: bool,
    ) -> Result<()> {
        player.walk(cx, x1, y1)?;
        while !player.get_walking_queue(cx)?.finished(cx)? {
            delay_none(cx).await?;
        }
        player.teleport_i32_i32_bool(cx, x2, y2, bubble)?;
        Ok(())
    }
}
impl OpLocTrigger for BorderGuard {
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 180) && (command == "open") {
                player.message(cx, Some("You need to talk to the border guard"))?;
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 180) && (command == "open"));
    }
}
impl TalkNpcTrigger for BorderGuard {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PRINCE_ALI_RESCUE)? == (-1))
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PRINCE_ALI_RESCUE)? == 3)
            {
                say(cx, Some(player), Some(n), &["Can I come through this gate?"]).await?;
                npcsay(cx, Some(player), Some(n), &["You may pass for free, you are a friend of Al Kharid"]).await?;
                player.message(cx, Some("The gate swings open"))?;
                if player.get_x(cx)? > 91 {
                    player.teleport_i32_i32_bool(cx, 90, 649, false)?;
                } else {
                    player.teleport_i32_i32_bool(cx, 93, 649, false)?;
                }
                return Ok(());
            }
            say(cx, Some(player), Some(n), &["Can I come through this gate?"]).await?;
            npcsay(cx, Some(player), Some(n), &["You must pay a toll of 10 gold coins to pass"]).await?;
            let option: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["No thankyou, I'll walk round", "Who does my money go to?", "yes ok"],
            )
            .await?;
            match option {
                0 => {
                    // no thanks
                    say(cx, Some(player), Some(n), &["No thankyou"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Ok suit yourself"]).await?;
                }
                1 => {
                    // who does money go to
                    say(cx, Some(player), Some(n), &["Who does my money go to?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["The money goes to the city of Al Kharid"]).await?;
                }
                2 => {
                    say(cx, Some(player), Some(n), &["Yes ok"]).await?;
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 10)?))?
                        > ((-1) as i64)
                    {
                        player.message(cx, Some("You pay the guard"))?;
                        npcsay(cx, Some(player), Some(n), &["You may pass"]).await?;
                        player.message(cx, Some("The gate swings open"))?;
                        if player.get_x(cx)? > 91 {
                            BorderGuard::walk_then_teleport(cx, player, 92, 649, 91, 649, false).await?;
                        } else {
                            BorderGuard::walk_then_teleport(cx, player, 91, 649, 92, 649, false).await?;
                        }
                    } else {
                        say(cx, Some(player), Some(n), &["Oh dear I don't actually seem to have enough money"]).await?;
                    }
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::BORDER_GUARD_ALKHARID.id())
            || (n.get_id(cx)? == NpcId::BORDER_GUARD_LUMBRIDGE.id()));
    }
}
