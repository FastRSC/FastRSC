// Translated from fastrsc/content/plugins/authentic/quests/free/ImpCatcher.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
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

pub struct ImpCatcher {
    me: Weak<ImpCatcher>,
}
impl ImpCatcher {
    pub fn new(cx: &Cx) -> Result<Rc<ImpCatcher>> {
        Ok(Rc::new_cyclic(|me| ImpCatcher { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ImpCatcher> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl QuestInterface for ImpCatcher {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::IMP_CATCHER);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Imp catcher".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.imp_catcher.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Well done. You have completed the Imp catcher quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.imp_catcher.get().reward(cx)?;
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
impl TalkNpcTrigger for ImpCatcher {
    /// // COORDS FOR KARAMJA CAVE: 425, 684
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::WIZARD_MIZGOG.id() {
                if player.get_quest_stage_quest_interface(cx, self.rc())? == 1 {
                    npcsay(cx, Some(player), Some(n), &["So how are you doing finding my beads?"]).await?;
                    if (((!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::RED_BEAD.id(), Some(false))?)
                        && (!player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::YELLOW_BEAD.id(),
                            Some(false),
                        )?))
                        && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BLACK_BEAD.id(), Some(false))?))
                        && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::WHITE_BEAD.id(), Some(false))?)
                    {
                        // NEED TO GET INFO PROBABLY SAME
                        // AS PRINCE ALI.
                        say(cx, Some(player), Some(n), &["I've not found any yet"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well get on with it",
                                "I've lost a white bead, a red bead, a black bead and a yellow bead",
                                "Go kill some imps",
                            ],
                        )
                        .await?;
                        return Ok(());
                    }
                    if ((player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::RED_BEAD.id(), Some(false))?
                        && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::YELLOW_BEAD.id(), Some(false))?)
                        && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BLACK_BEAD.id(), Some(false))?)
                        && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::WHITE_BEAD.id(), Some(false))?
                    {
                        say(cx, Some(player), Some(n), &["I've got all four beads", "It was hard work I can tell you"])
                            .await?;
                        npcsay(cx, Some(player), Some(n), &["Give them here and I'll sort out a reward"]).await?;
                        // 5 ticks after the hand-over and after the amulet's line, the beads taken with the amulet given,
                        // a deliberate deviation (design §2, U216).
                        mes(cx, &["You give four coloured beads to Wizard Mizgog"])?;
                        delay(cx, 5).await?;
                        npcsay(cx, Some(player), Some(n), &["Here's you're reward then", "An Amulet of accuracy"])
                            .await?;
                        mes(cx, &["The Wizard hands you an amulet"])?;
                        delay(cx, 5).await?;
                        // The beads may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                        if (((!ifheld(cx, player, ItemId::RED_BEAD.id(), 1)?)
                            || (!ifheld(cx, player, ItemId::YELLOW_BEAD.id(), 1)?))
                            || (!ifheld(cx, player, ItemId::BLACK_BEAD.id(), 1)?))
                            || (!ifheld(cx, player, ItemId::WHITE_BEAD.id(), 1)?)
                        {
                            return Ok(());
                        }
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RED_BEAD.id())?))?;
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::YELLOW_BEAD.id())?))?;
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BLACK_BEAD.id())?))?;
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::WHITE_BEAD.id())?))?;
                        give(cx, Some(player), ItemId::AMULET_OF_ACCURACY.id(), 1)?;
                        player
                            .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::IMP_CATCHER)
                            .await?;
                    } else if ((player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::RED_BEAD.id(),
                        Some(false),
                    )? || player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::YELLOW_BEAD.id(),
                        Some(false),
                    )?) || player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::BLACK_BEAD.id(),
                        Some(false),
                    )?) || player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::WHITE_BEAD.id(),
                        Some(false),
                    )? {
                        say(cx, Some(player), Some(n), &["I have found some of your beads"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Come back when you have them all",
                                "The four colours of beads I need",
                                "Are red,yellow,black and white",
                                "Go chase some imps",
                            ],
                        )
                        .await?;
                    }
                    return Ok(());
                } else if player.get_quest_stage_quest_interface(cx, self.rc())? == 0 {
                    npcsay(cx, Some(player), Some(n), &["Hello there"]).await?;
                    let choice: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Give me a quest!", "Most of your friends are pretty quiet aren't they?"],
                    )
                    .await?;
                    if choice == 0 {
                        npcsay(cx, Some(player), Some(n), &["Give me a quest what?"]).await?;
                        let choice2: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Give me a quest please",
                                "Give me a quest or else",
                                "Just stop messing around and give me a quest",
                            ],
                        )
                        .await?;
                        if choice2 == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well seeing as you asked nicely",
                                    "I could do with some help",
                                    "The wizard Grayzag next door decided he didn't like me",
                                    "So he cast of spell of summoning",
                                    "And summoned hundreds of little imps",
                                    "These imps stole all sorts of my things",
                                    "Most of these things I don't really care about",
                                    "They're just eggs and balls of string and things",
                                    "But they stole my 4 magical beads",
                                    "There was a red one, a yellow one, a black one and a white one",
                                    "These imps have now spread out all over the kingdom",
                                    "Could you get my beads back for me",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["I'll try"]).await?;
                            player.update_quest_stage(
                                cx,
                                fastrsc_content_api::api::constants::quests::IMP_CATCHER,
                                1,
                            )?;
                        } else if choice2 == 1 {
                            npcsay(cx, Some(player), Some(n), &["Or else what? You'll attack me?", "Hahaha"]).await?;
                        } else if choice2 == 2 {
                            npcsay(cx, Some(player), Some(n), &["Ah now you're assuming I have one to give"]).await?;
                        }
                    } else if choice == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Yes they've mostly got their heads in the clouds", "Thinking about magic"],
                        )
                        .await?;
                    }
                } else if player.get_quest_stage_quest_interface(cx, self.rc())? == (-1) {
                    // Complete
                    say(cx, Some(player), Some(n), &["Most of your friends are pretty quiet aren't they?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Yes they've mostly got their heads in the clouds", "Thinking about magic"],
                    )
                    .await?;
                    let choice: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Got any more quests?", "Most of your friends are pretty quiet aren't they?"],
                    )
                    .await?;
                    if choice == 0 {
                        npcsay(cx, Some(player), Some(n), &["No Everything is good with the world today"]).await?;
                    } else if choice == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Yes they've mostly got their heads in the clouds", "Thinking about magic"],
                        )
                        .await?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::WIZARD_MIZGOG.id());
    }
}
