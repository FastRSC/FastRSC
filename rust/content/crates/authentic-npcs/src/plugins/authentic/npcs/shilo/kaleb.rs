// Translated from fastrsc/content/plugins/authentic/npcs/shilo/Kaleb.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Kaleb {
    me: Weak<Kaleb>,
}
impl Kaleb {
    pub fn new(cx: &Cx) -> Result<Rc<Kaleb>> {
        Ok(Rc::new_cyclic(|me| Kaleb { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Kaleb> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Kaleb {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::KALEB.id() {
                say(cx, Some(player), Some(n), &["Hello."]).await?;
                npcsay(cx, Some(player), Some(n), &["Hello Bwana,", "What can I do for you today?"]).await?;
                let menu: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "Can you tell me a bit about this place?",
                        "Buy some wine : 1 Gold.",
                        "Buy some Beer: 2 Gold.",
                        "Buy a nights rest: 35 Gold",
                        "Buy a pack of 5 Dorm tickets: 175 Gold",
                    ],
                )
                .await?;
                //do not send over
                if menu == 0 {
                    say(cx, Some(player), Some(n), &["Can you tell me a bit about this place?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Of course Bwana, you look like a traveler!"]).await?;
                    say(cx, Some(player), Some(n), &["Yes I am actually!"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well, I am a traveller myself, and I have set up this hostel",
                            "for adventurers and travellers who are weary from their journey",
                            "There is a dormitory upstairs if you are tired, it costs 35 gold",
                            "pieces which covers the costs of laundry and cleaning.",
                        ],
                    )
                    .await?;
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &[Some(player.get_text(cx, "KalebVeryGood")?)]).await?;
                    if ifheld(cx, player, ItemId::COINS.id(), 1)? {
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::COINS.id())?))?;
                        give(cx, Some(player), ItemId::WINE.id(), 1)?;
                        player.message(cx, Some("You purchase a jug of wine."))?;
                    } else {
                        npcsay(cx, Some(player), Some(n), &["Sorry Bwana, you don't have enough money."]).await?;
                    }
                } else if menu == 2 {
                    npcsay(cx, Some(player), Some(n), &[Some(player.get_text(cx, "KalebVeryGood")?)]).await?;
                    if ifheld(cx, player, ItemId::COINS.id(), 2)? {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 2)?))?;
                        give(cx, Some(player), ItemId::BEER.id(), 1)?;
                        player.message(cx, Some("You purchase a frothy glass of beer."))?;
                    } else {
                        npcsay(cx, Some(player), Some(n), &["Sorry Bwana, you don't have enough money."]).await?;
                    }
                } else if menu == 3 {
                    npcsay(cx, Some(player), Some(n), &[Some(player.get_text(cx, "KalebVeryGood")?)]).await?;
                    if ifheld(cx, player, ItemId::COINS.id(), 35)? {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 35)?))?;
                        give(cx, Some(player), ItemId::PARAMAYA_REST_TICKET.id(), 1)?;
                        player.message(cx, Some("You purchase a ticket to access the dormitory."))?;
                    } else {
                        npcsay(cx, Some(player), Some(n), &["Sorry Bwana, you don't have enough money."]).await?;
                    }
                } else if menu == 4 {
                    // The pack is the fifth option, answered 4, a deliberate deviation (design §2, U183).
                    npcsay(cx, Some(player), Some(n), &[Some(player.get_text(cx, "KalebVeryGood")?)]).await?;
                    if ifheld(cx, player, ItemId::COINS.id(), 175)? {
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 175)?))?;
                        give(cx, Some(player), ItemId::PARAMAYA_REST_TICKET.id(), 5)?;
                        player.message(cx, Some("You purchase 5 tickets to access the dormitory."))?;
                    } else {
                        npcsay(cx, Some(player), Some(n), &["Sorry Bwana, you don't have enough money."]).await?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::KALEB.id());
    }
}
