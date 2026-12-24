// Translated from fastrsc/content/plugins/authentic/npcs/shilo/Serevel.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Serevel {
    me: Weak<Serevel>,
}
impl Serevel {
    pub fn new(cx: &Cx) -> Result<Rc<Serevel>> {
        Ok(Rc::new_cyclic(|me| Serevel { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Serevel> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Serevel {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::SEREVEL.id() {
                say(cx, Some(player), Some(n), &["Hello"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Hello Bwana.",
                        "Are you interested in buying a ticket for the 'Lady of the Waves'?",
                        "It's a ship that can take you to either Port Sarim or Khazard Port",
                        "The ship lies west of Shilo Village and south of Cairn Island.",
                        "The tickets cost 100 Gold Pieces.",
                        "Would you like to purchase a ticket Bwana?",
                    ],
                )
                .await?;
                let menu: i32 = multi(cx, player, Some(n), &["Yes, that sounds great!", "No thanks."]).await?;
                if menu == 0 {
                    if ifheld(cx, player, ItemId::COINS.id(), 100)? {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 100)?))?;
                        npcsay(cx, Some(player), Some(n), &["Great, nice doing business with you."]).await?;
                        give(cx, Some(player), ItemId::SHIP_TICKET.id(), 1)?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Sorry Bwana, you don't have enough money.", "Come back when you have 100 Gold Pieces."],
                        )
                        .await?;
                    }
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["Fair enough Bwana, let me know if you change your mind."])
                        .await?;
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::SEREVEL.id());
    }
}
