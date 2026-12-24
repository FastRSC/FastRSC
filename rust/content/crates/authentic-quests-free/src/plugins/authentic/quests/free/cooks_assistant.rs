// Translated from fastrsc/content/plugins/authentic/quests/free/CooksAssistant.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct CooksAssistant {
    me: Weak<CooksAssistant>,
}
impl CooksAssistant {
    pub fn new(cx: &Cx) -> Result<Rc<CooksAssistant>> {
        Ok(Rc::new_cyclic(|me| CooksAssistant { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CooksAssistant> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn cook_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                0 => {
                    npcsay(cx, Some(player), Some(n), &["What am I to do?"]).await?;
                    let choice: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "What's wrong?",
                            "Well you could give me all your money",
                            "You don't look very happy",
                            "Nice hat",
                        ],
                    )
                    .await?;
                    if choice == 0 {
                        Box::pin(self.cook_dialogue(cx, player, n, Cook::TERRIBLE_MESS)).await?;
                    } else if choice == 1 {
                        npcsay(cx, Some(player), Some(n), &["HaHa very funny"]).await?;
                    } else if choice == 2 {
                        npcsay(cx, Some(player), Some(n), &["No, i'm not"]).await?;
                        let choice2: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["What's wrong?", "I'd take the rest of the day off if I were you"],
                        )
                        .await?;
                        if choice2 == 0 {
                            Box::pin(self.cook_dialogue(cx, player, n, Cook::TERRIBLE_MESS)).await?;
                        } else if choice2 == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["No, that's the worst thing I could do - I'd get in terrible trouble"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["What's wrong?"]).await?;
                            Box::pin(self.cook_dialogue(cx, player, n, Cook::TERRIBLE_MESS)).await?;
                        }
                    } else if choice == 3 {
                        npcsay(cx, Some(player), Some(n), &["Err thank you -it's a pretty ordinary cooks hat really"])
                            .await?;
                    }
                }
                1 => {
                    npcsay(cx, Some(player), Some(n), &["How are you getting on with finding the ingredients?"])
                        .await?;
                    if (player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EGG.id())?
                        && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::POT_OF_FLOUR.id())?)
                        && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::MILK.id())?
                    {
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["I now have everything you need for your cake", "Milk, flour, and an egg!"],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["I am saved thankyou!"]).await?;
                        mes(cx, &["You give some milk, an egg and some flour to the cook"])?;
                        // 5 ticks to the hand-in, a deliberate deviation (design §2, U216).
                        delay(cx, 5).await?;
                        // The ingredients may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                        if ((!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EGG.id())?)
                            || (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::POT_OF_FLOUR.id())?))
                            || (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::MILK.id())?)
                        {
                            return Ok(());
                        }
                        // The milk, the flour, then the egg, as the recordings show, a deliberate deviation (design §2, U222).
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MILK.id())?))?;
                        let _ = player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::POT_OF_FLOUR.id())?))?;
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::EGG.id())?))?;
                        player
                            .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::COOKS_ASSISTANT)
                            .await?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, -1)?;
                    } else if (player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EGG.id())?
                        || player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::POT_OF_FLOUR.id())?)
                        || player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::MILK.id())?
                    {
                        say(cx, Some(player), Some(n), &["I have found some of the things you asked for:"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::MILK.id())? {
                            say(cx, Some(player), Some(n), &["I have some milk"]).await?;
                        }
                        if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::POT_OF_FLOUR.id())? {
                            say(cx, Some(player), Some(n), &["I have some flour"]).await?;
                        }
                        if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EGG.id())? {
                            say(cx, Some(player), Some(n), &["I have an egg"]).await?;
                        }
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Great, but can you get the other ingredients as well?", "You still need to find"],
                        )
                        .await?;
                        if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::MILK.id())? {
                            npcsay(cx, Some(player), Some(n), &["Some milk"]).await?;
                        }
                        if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::POT_OF_FLOUR.id())? {
                            npcsay(cx, Some(player), Some(n), &["Some flour"]).await?;
                        }
                        if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EGG.id())? {
                            npcsay(cx, Some(player), Some(n), &["An egg"]).await?;
                        }
                        say(cx, Some(player), Some(n), &["OK I'll try and find that for you"]).await?;
                    } else {
                        say(cx, Some(player), Some(n), &["I'm afraid I don't have any yet!"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Oh dear oh dear!", "I need flour, eggs, and milk", "Without them I am doomed!"],
                        )
                        .await?;
                    }
                }
                -1 => {
                    npcsay(cx, Some(player), Some(n), &["Hello friend, how is the adventuring going?"]).await?;
                    let choice4: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["I am getting strong and mighty", "I keep on dying", "Nice hat", "Can I use your range?"],
                    )
                    .await?;
                    if choice4 == 0 {
                        npcsay(cx, Some(player), Some(n), &["Glad to hear it"]).await?;
                    } else if choice4 == 1 {
                        npcsay(cx, Some(player), Some(n), &["Ah well at least you keep coming back to life!"]).await?;
                    } else if choice4 == 2 {
                        npcsay(cx, Some(player), Some(n), &["Err thank you -it's a pretty ordinary cooks hat really"])
                            .await?;
                    } else if choice4 == 3 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Go ahead", "It's a very good range", "It's easier to use than most other ranges"],
                        )
                        .await?;
                    }
                }
                _ => {}
            }
        } else if c_id == Cook::TERRIBLE_MESS {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Ooh dear I'm in a terrible mess",
                    "It's the duke's birthday today",
                    "I'm meant to be making him a big cake for this evening",
                    "Unfortunately, I've forgotten to buy some of the ingredients",
                    "I'll never get them in time now",
                    "I don't suppose you could help me?",
                ],
            )
            .await?;
            let choice: i32 =
                multi(cx, player, Some(n), &["Yes, I'll help you", "No, I don't feel like it. Maybe later"]).await?;
            if choice == 0 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Oh thank you, thank you",
                        "I need milk, eggs and flour",
                        "I'd be very grateful if you can get them to me",
                    ],
                )
                .await?;
                player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
            } else if choice == 1 {
                npcsay(cx, Some(player), Some(n), &["OK, suit yourself"]).await?;
            }
        }
        Ok(())
    }
}
impl QuestInterface for CooksAssistant {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::COOKS_ASSISTANT);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Cook's assistant".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.cooks_assistant.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Well done. You have completed the cook's assistant quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.cooks_assistant.get().reward(cx)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            Ok(())
        })
    }
}
impl TalkNpcTrigger for CooksAssistant {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::COOK.id() {
                self.cook_dialogue(cx, player, n, -1).await?;
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::COOK.id());
    }
}
pub struct Cook {
    me: Weak<Cook>,
}
impl Cook {
    pub const TERRIBLE_MESS: i32 = 0;
    pub fn new(cx: &Cx) -> Result<Rc<Cook>> {
        Ok(Rc::new_cyclic(|me| Cook { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Cook> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
