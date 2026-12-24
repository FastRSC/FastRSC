// Translated from fastrsc/content/plugins/authentic/npcs/falador/WysonTheGardener.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct WysonTheGardener {
    me: Weak<WysonTheGardener>,
}
impl WysonTheGardener {
    pub fn new(cx: &Cx) -> Result<Rc<WysonTheGardener>> {
        Ok(Rc::new_cyclic(|me| WysonTheGardener { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WysonTheGardener> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for WysonTheGardener {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::WYSON_THE_GARDENER.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut option: i32 = 0;
            let mut op: i32 = 0;
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GOBLIN_DIPLOMACY)? == (-1) {
                npcsay(cx, Some(player), Some(n), &["Hey i have heard you are looking for woad leaves"]).await?;
                op = multi(cx, player, Some(n), &["Well yes I am. Can you get some?", "Who told you that?"]).await?;
                if op == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I can't remember now. Someone who visits this park",
                            "I happen to have some woad leaves lying around",
                            "Would you like to buy some?",
                        ],
                    )
                    .await?;
                    let op2: i32 = multi(cx, player, Some(n), &["Oh yes please", "No thanks not right now"]).await?;
                    if op2 == 1 {
                        return Ok(());
                    }
                }
            } else {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["I am the gardener round here", "Do you have any gardening that needs doing?"],
                )
                .await?;
                option = multi(cx, player, Some(n), &["I'm looking for woad leaves", "Not right now thanks"]).await?;
            }
            if option == 0 {
                // from "Well yes I am. Can you get some?"
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GOBLIN_DIPLOMACY)? == (-1))
                    && (op == 0)
                {
                    npcsay(cx, Some(player), Some(n), &["Yes I have some somewhere"]).await?;
                    say(cx, Some(player), Some(n), &["Can I buy one please?"]).await?;
                    say(cx, Some(player), Some(n), &["Can I buy one please?"]).await?;
                } else {
                    // from "I'm looking for woad leaves"
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::GOBLIN_DIPLOMACY)? > 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Well luckily for you I may have some around here somewhere"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Can I buy one please?"]).await?;
                    }
                }
                npcsay(cx, Some(player), Some(n), &["How much are you willing to pay?"]).await?;
                let sub_option: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["How about 5 coins?", "How about 10 coins?", "How about 15 coins?", "How about 20 coins?"],
                )
                .await?;
                if sub_option == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "No No thats far too little. Woad leaves are hard to get you know",
                            "I used to have plenty but someone kept stealing them off me",
                        ],
                    )
                    .await?;
                } else if sub_option == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "No No thats far to little. Woad leaves are hard to get you know",
                            "I used to have plenty but someone kept stealing them off me",
                        ],
                    )
                    .await?;
                } else if sub_option == 2 {
                    npcsay(cx, Some(player), Some(n), &["Mmmm Ok that sounds fair."]).await?;
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 15)?))?
                        != ((-1) as i64)
                    {
                        give(cx, Some(player), ItemId::WOAD_LEAF.id(), 1)?;
                        player.message(cx, Some("You give wyson 15 coins"))?;
                        player.message(cx, Some("Wyson the gardener gives you some woad leaves"))?;
                    } else {
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["I dont have enough coins to buy the leaves. I'll come back later"],
                        )
                        .await?;
                    }
                } else if sub_option == 3 {
                    npcsay(cx, Some(player), Some(n), &["Ok that's more than fair."]).await?;
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 20)?))?
                        != ((-1) as i64)
                    {
                        player.message(cx, Some("You give wyson 20 coins"))?;
                        player.message(cx, Some("Wyson the gardener gives you some woad leaves"))?;
                        give(cx, Some(player), ItemId::WOAD_LEAF.id(), 2)?;
                        npcsay(cx, Some(player), Some(n), &["Here have some more you're a generous person"]).await?;
                        player.message(cx, Some("Wyson the gardener gives you some more leaves"))?;
                    } else {
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["I dont have enough coins to buy the leaves. I'll come back later"],
                        )
                        .await?;
                    }
                }
            }
            Ok(())
        })
    }
}
