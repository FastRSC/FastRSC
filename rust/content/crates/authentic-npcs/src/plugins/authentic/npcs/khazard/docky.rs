// Translated from fastrsc/content/plugins/authentic/npcs/khazard/Docky.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Docky {
    me: Weak<Docky>,
}
impl Docky {
    pub fn new(cx: &Cx) -> Result<Rc<Docky>> {
        Ok(Rc::new_cyclic(|me| Docky { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Docky> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Docky {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::DOCKY.id() {
                say(cx, Some(player), Some(n), &["hello there"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["ah hoy there, wanting", "to travel on the beatiful", "lady valentine are we"],
                )
                .await?;
                let menu: i32 =
                    multi(cx, player, Some(n), &["not really, just looking around", "where are you travelling to"])
                        .await?;
                if menu == 0 {
                    npcsay(cx, Some(player), Some(n), &["o.k land lover"]).await?;
                } else if menu == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "we sail direct to Birmhaven port",
                            "it really is a speedy crossing",
                            "so would you like to come",
                            "it cost's 30 gold coin's",
                        ],
                    )
                    .await?;
                    let travel: i32 =
                        multi_player_npc_bool_strs(cx, player, Some(n), false, &["no thankyou", "ok"]).await?;
                    //do not send over
                    if travel == 0 {
                        say(cx, Some(player), Some(n), &["no thankyou"]).await?;
                    } else if travel == 1 {
                        say(cx, Some(player), Some(n), &["Ok"]).await?;
                        if ifheld(cx, player, ItemId::COINS.id(), 30)? {
                            mes(cx, &["You pay 30 gold"])?;
                            delay(cx, 3).await?;
                            // The coins may be gone by the end of the line, a deliberate deviation (design §2, U182).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 30)?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            mes(cx, &["You board the ship"])?;
                            delay(cx, 5).await?;
                            player.teleport(cx, 467, 647)?;
                            delay(cx, 3).await?;
                            player.message(cx, Some("The ship arrives at Port Birmhaven"))?;
                        } else {
                            say(cx, Some(player), Some(n), &["Oh dear I don't seem to have enough money"]).await?;
                        }
                    }
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::DOCKY.id());
    }
}
