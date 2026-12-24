// Translated from fastrsc/content/plugins/authentic/npcs/alkharid/Tanner.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Tanner {
    me: Weak<Tanner>,
}
impl Tanner {
    pub fn new(cx: &Cx) -> Result<Rc<Tanner>> {
        Ok(Rc::new_cyclic(|me| Tanner { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Tanner> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Tanner {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            npcsay(cx, Some(player), Some(n), &["Greetings friend I'm a manufacturer of leather"]).await?;
            let option: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &[
                    "Can I buy some leather then?",
                    "Here's some cow hides, can I buy some leather now?",
                    "Leather is rather weak stuff",
                ],
            )
            .await?;
            //do not send over
            match option {
                0 => {
                    say(cx, Some(player), Some(n), &["Can I buy some leather then?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["I make leather from cow hides", "Bring me some of them and a gold coin per hide"],
                    )
                    .await?;
                }
                1 => {
                    say(cx, Some(player), Some(n), &["Here's some cow hides, Can I buy some leather"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Ok"]).await?;
                    loop {
                        delay_none(cx).await?;
                        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COW_HIDE.id())? < 1
                        {
                            say(cx, Some(player), Some(n), &["I don't have any cow hides left now"]).await?;
                            break;
                        } else if player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .count_id_i32(cx, ItemId::COINS.id())?
                            < 1
                        {
                            //message possibly non kosher
                            say(cx, Some(player), Some(n), &["I don't have any coins left now"]).await?;
                            break;
                        } else if (player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::COW_HIDE.id())?))?
                            > ((-1) as i64))
                            && (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::COINS.id())?))?
                                > ((-1) as i64))
                        {
                            player.message(cx, Some("You swap a cow hide for a piece of leather"))?;
                            give(cx, Some(player), ItemId::LEATHER.id(), 1)?;
                        } else {
                            break;
                        }
                    }
                }
                2 => {
                    say(cx, Some(player), Some(n), &["Leather is rather weak stuff"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Well yes if all you're concerned with how much it will protect you in a fight"],
                    )
                    .await?;
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::TANNER.id());
    }
}
