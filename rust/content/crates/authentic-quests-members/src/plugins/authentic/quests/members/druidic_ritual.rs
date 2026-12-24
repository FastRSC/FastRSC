// Translated from fastrsc/content/plugins/authentic/quests/members/DruidicRitual.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct DruidicRitual {
    me: Weak<DruidicRitual>,
}
impl DruidicRitual {
    pub fn new(cx: &Cx) -> Result<Rc<DruidicRitual>> {
        Ok(Rc::new_cyclic(|me| DruidicRitual { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DruidicRitual> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn kaqemeex_dialogue(&self, cx: &Cx, player: Player, npc: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                0 => {
                    rune_script::npcsay(cx, &["What brings you to our holy Monument"]).await?;
                    let first: i32 =
                        rune_script::multi(cx, &["Who are you?", "I'm in search of a quest", "Did you build this?"])
                            .await?;
                    if first == 0 {
                        rune_script::npcsay(
                            cx,
                            &["We are the druids of Guthix", "We worship our God at our famous stone circles"],
                        )
                        .await?;
                        let third: i32 = rune_script::multi_bool_strs(
                            cx,
                            false,
                            &[
                                "What about the stone circle full of dark wizards?",
                                "So whats so good about Guthix",
                                "Well I'll be on my way now",
                            ],
                        )
                        .await?;
                        //do not send over
                        if third == 0 {
                            rune_script::say(cx, &["What about the stone circle full of dark wizards?"]).await?;
                            Box::pin(self.kaqemeex_dialogue(cx, player, npc, kaqemeex::STONE_CIRCLE)).await?;
                        } else if third == 1 {
                            rune_script::say(cx, &["So what's so good abou Guthix?"]).await?;
                            rune_script::npcsay(
                                cx,
                                &[
                                    "Guthix is very important to this world",
                                    "He is the God of nature and balance",
                                    "He is in the trees and he is in the rock",
                                ],
                            )
                            .await?;
                        } else if third == 2 {
                            rune_script::say(cx, &["Well I'll be on my way now"]).await?;
                            Box::pin(self.kaqemeex_dialogue(cx, player, npc, kaqemeex::ON_MY_WAY_NOW)).await?;
                        }
                    } else if first == 1 {
                        Box::pin(self.kaqemeex_dialogue(cx, player, npc, kaqemeex::SEARCH_OF_QUEST)).await?;
                    } else if first == 2 {
                        rune_script::npcsay(
                            cx,
                            &[
                                "Well I didn't build it personally",
                                "Our forebearers did",
                                "The first druids of Guthix built many stone circles 800 years ago",
                                "Only 2 that we know of remain",
                                "And this is the only 1 we can use any more",
                            ],
                        )
                        .await?;
                        let second: i32 = rune_script::multi(
                            cx,
                            &[
                                "What about the stone circle full of dark wizards?",
                                "I'm in search of a quest",
                                "Well I'll be on my way now",
                            ],
                        )
                        .await?;
                        if second == 0 {
                            Box::pin(self.kaqemeex_dialogue(cx, player, npc, kaqemeex::STONE_CIRCLE)).await?;
                        } else if second == 1 {
                            Box::pin(self.kaqemeex_dialogue(cx, player, npc, kaqemeex::SEARCH_OF_QUEST)).await?;
                        } else if second == 2 {
                            Box::pin(self.kaqemeex_dialogue(cx, player, npc, kaqemeex::ON_MY_WAY_NOW)).await?;
                        }
                    }
                }
                1 | 2 => {
                    rune_script::say(cx, &["Hello again"]).await?;
                    rune_script::npcsay(
                        cx,
                        &["You need to speak to Sanfew in the village south of here", "To continue with your quest"],
                    )
                    .await?;
                }
                3 => {
                    rune_script::npcsay(cx, &["I've heard you were very helpful to Sanfew"]).await?;
                    rune_script::npcsay(cx, &["I will teach you the herblaw you need to know now"]).await?;
                    player.send_quest_complete(cx, fastrsc_content_api::api::constants::quests::DRUIDIC_RITUAL).await?;
                }
                -1 => {
                    rune_script::npcsay(cx, &["Hello how is the herblaw going?"]).await?;
                    let end_menu: i32 =
                        rune_script::multi(cx, &["Very well thankyou", "I need more practice at it"]).await?;
                    if end_menu == 0 {
                        // Herblaw cape
                        if nn(&config(cx)?)?.want_custom_sprites(cx)?
                            && (player.get_skills(cx)?.get_max_stat(cx, skill::herblaw(cx)?.id(cx)?)? >= 99)
                        {
                            rune_script::npcsay(
                                cx,
                                &[
                                    "Very well indeed!",
                                    "It looks like you have mastered Herblaw!",
                                    "For this achievement, I'd be willing to sell you a Herblaw cape",
                                    "Like the one I'm wearing",
                                    "I can sell you one for 99,000 coins",
                                ],
                            )
                            .await?;
                            let mut choice: i32 = 1;
                            // Loop until they either agree to buy the cape, decline, or leave
                            while choice == 1 {
                                rune_script::npcsay(cx, &["Would you like one?"]).await?;
                                choice =
                                    rune_script::multi(cx, &["Definitely!", "What does it do?", "No thankyou"]).await?;
                                if choice == 1 {
                                    rune_script::npcsay(
                                        cx,
                                        &[
                                            "This cape is blessed by Guthix",
                                            "It gives you a chance to save ingredients while mixing potions",
                                            "Comes in quite handy",
                                        ],
                                    )
                                    .await?;
                                }
                            }
                            if choice == 0 {
                                if rune_script::ifheld(cx, ItemId::COINS.id(), 99000)? {
                                    rune_script::mes(cx, &["You give Kaqemeex the gold"])?;
                                    rune_script::remove(cx, ItemId::COINS.id(), 99000)?;
                                    rune_script::delay(cx, 3).await?;
                                    rune_script::mes(cx, &["He gives you a Herblaw cape in return"])?;
                                    rune_script::give(cx, ItemId::HERBLAW_CAPE.id(), 1)?;
                                    rune_script::delay(cx, 3).await?;
                                    rune_script::npcsay(cx, &["May Guthix guide you"]).await?;
                                } else {
                                    rune_script::npcsay(
                                        cx,
                                        &["I'm sorry friend, it looks like you don't have enough coins on you."],
                                    )
                                    .await?;
                                }
                            }
                        }
                    } else if end_menu == 1 {
                        // NOTHING
                    }
                }
                _ => {}
            }
        }
        match c_id {
            kaqemeex::SEARCH_OF_QUEST => {
                rune_script::npcsay(
                    cx,
                    &[
                        "I think I may have a worthwhile quest for you actually",
                        "I don't know if you are familair withe the stone circle south of Varrock",
                    ],
                )
                .await?;
                Box::pin(self.kaqemeex_dialogue(cx, player, npc, kaqemeex::STONE_CIRCLE)).await?;
            }
            kaqemeex::STONE_CIRCLE => {
                rune_script::npcsay(
                    cx,
                    &[
                        "That used to be our stone circle",
                        "Unfortunatley  many years ago dark wizards cast a wicked spell on it",
                        "Corrupting it for their own evil purposes",
                        "and making it useless for us",
                        "We need someone who will go on a quest for us",
                        "to help us purify the circle of Varrock",
                    ],
                )
                .await?;
                let four: i32 = rune_script::multi_bool_strs(
                    cx,
                    false,
                    &[
                        "Ok, I will try and help",
                        "No that doesn't sound very interesting",
                        "So is there anything in this for me?",
                    ],
                )
                .await?;
                //do not send over
                if four == 0 {
                    rune_script::say(cx, &["Ok I will try and help"]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "Ok go and speak to our Elder druid, Sanfew",
                            "He lives in our village to the south of here",
                            "He knows better what we need than I",
                        ],
                    )
                    .await?;
                    player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                } else if four == 1 {
                    rune_script::say(cx, &["No that doesn't sound very interesting"]).await?;
                    rune_script::npcsay(cx, &["Well suit yourself, we'll have to find someone else"]).await?;
                } else if four == 2 {
                    rune_script::say(cx, &["So is there anything in this for me?"]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "We are skilled in the art of herblaw",
                            "We can teach you some of our skill if you complete your quest",
                        ],
                    )
                    .await?;
                    let five: i32 = rune_script::multi_bool_strs(
                        cx,
                        false,
                        &["Ok, I will try and help", "No that doesn't sound very interesting"],
                    )
                    .await?;
                    //do not send over
                    if five == 0 {
                        rune_script::say(cx, &["Ok I will try and help"]).await?;
                        rune_script::npcsay(cx, &["Ok go and speak to our Elder druid, Sanfew"]).await?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
                    } else if five == 1 {
                        rune_script::say(cx, &["No that doesn't sound very interesting"]).await?;
                        rune_script::npcsay(cx, &["Well suit yourself, we'll have to find someone else"]).await?;
                    }
                }
            }
            kaqemeex::ON_MY_WAY_NOW => {
                rune_script::npcsay(cx, &["good bye"]).await?;
            }
            _ => {}
        }
        Ok(())
    }
}
impl QuestInterface for DruidicRitual {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::DRUIDIC_RITUAL);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Druidic ritual (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.druidic_ritual.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Well done you have completed the druidic ritual quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.druidic_ritual.get().reward(cx)?;
            inc_qp(cx, player, nn(&reward)?.get_quest_points(cx)?, !player.is_using_client_before_qp(cx)?)?;
            for xp_reward in nn(&nn(&reward)?.get_xp_rewards(cx)?)?.to_vec() {
                inc_stat(
                    cx,
                    player,
                    nn(&xp_reward.get_skill(cx)?)?.id(cx)?,
                    xp_reward.get_base_xp(cx)?,
                    xp_reward.get_var_xp(cx)?,
                )?;
            }
            Ok(())
        })
    }
}
impl OpBoundTrigger for DruidicRitual {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == 63) && (obj.get_y(cx)? == 3332))
            || ((obj.get_id(cx)? == 64) && ((obj.get_y(cx)? == 3336) || (obj.get_y(cx)? == 3332))));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 63) && (obj.get_y(cx)? == 3332) {
                let suit: Option<Npc> =
                    player.get_world(cx)?.get_npc(cx, NpcId::SUIT_OF_ARMOUR.id(), 374, 374, 3330, 3334)?;
                if suit.is_some() && (!(player.get_x(cx)? <= 373)) {
                    player.message(cx, Some("Suddenly the suit of armour comes to life!"))?;
                    nn(&suit)?.set_chasing(cx, Some(player))?;
                } else {
                    do_door(cx, obj, player)?;
                }
            } else if (obj.get_id(cx)? == 64) && ((obj.get_y(cx)? == 3336) || (obj.get_y(cx)? == 3332)) {
                do_door(cx, obj, player)?;
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for DruidicRitual {
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::KAQEMEEX.id()) || (npc.get_id(cx)? == NpcId::SANFEW.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::KAQEMEEX.id() {
                self.kaqemeex_dialogue(cx, player, npc, -1).await?;
            } else if npc.get_id(cx)? == NpcId::SANFEW.id() {
                let mut first: i32;
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        rune_script::npcsay(cx, &["What can I do for you young 'un?"]).await?;
                        first = rune_script::multi(
                            cx,
                            &[
                                "I've heard you druids might be able to teach me herblaw",
                                "Actually I don't need to speak to you",
                            ],
                        )
                        .await?;
                        if first == 0 {
                            rune_script::npcsay(
                                cx,
                                &[
                                    "You should go to speak to kaqemeex",
                                    "He is probably our best teacher of herblaw at the moment",
                                    "I believe he is at our stone circle to the north of here",
                                ],
                            )
                            .await?;
                        } else if first == 1 {
                            rune_script::mes(cx, &["Sanfew grunts"])?;
                            rune_script::delay(cx, 3).await?;
                        }
                    }
                    1 => {
                        rune_script::npcsay(cx, &["What can I do for you young 'un?"]).await?;
                        first = rune_script::multi(
                            cx,
                            &[
                                "I've been sent to help purify the varrock stone circle",
                                "Actually I don't need to speak to you",
                            ],
                        )
                        .await?;
                        if first == 0 {
                            rune_script::npcsay(
                                cx,
                                &[
                                    "Well what I'm struggling with",
                                    "Is the meats I needed for the sacrifice to Guthix",
                                    "I need the raw meat from 4 different animals",
                                    "Which all need to be dipped in the cauldron of thunder",
                                ],
                            )
                            .await?;
                            let second: i32 = rune_script::multi_bool_strs(
                                cx,
                                false,
                                &["Where can I find this cauldron?", "Ok I'll do that then"],
                            )
                            .await?;
                            //do not send over
                            if second == 0 {
                                rune_script::say(cx, &["Where can I find this cauldron"]).await?;
                                rune_script::npcsay(
                                    cx,
                                    &[
                                        "It is in the mysterious underground halls",
                                        "which are somewhere in the woods to the south of here",
                                    ],
                                )
                                .await?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                            } else if second == 1 {
                                rune_script::say(cx, &["Ok I'll do that then"]).await?;
                                player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                            }
                        } else if first == 1 {
                            rune_script::mes(cx, &["Sanfew grunts"])?;
                            rune_script::delay(cx, 3).await?;
                        }
                    }
                    2 => {
                        rune_script::npcsay(cx, &["Have you got what I need yet?"]).await?;
                        if ((player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::ENCHANTED_CHICKEN_MEAT.id(),
                            Some(false),
                        )? && player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::ENCHANTED_BEAR_MEAT.id(),
                            Some(false),
                        )?) && player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::ENCHANTED_RAT_MEAT.id(),
                            Some(false),
                        )?) && player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::ENCHANTED_BEEF.id(),
                            Some(false),
                        )? {
                            rune_script::say(cx, &["Yes I have everything"]).await?;
                            rune_script::mes(cx, &["You give the meats to Sanfew"])?;
                            rune_script::delay(cx, 3).await?;
                            // The meats may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                            if (((!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::ENCHANTED_CHICKEN_MEAT.id(),
                                Some(false),
                            )?) || (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::ENCHANTED_BEAR_MEAT.id(),
                                Some(false),
                            )?)) || (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::ENCHANTED_RAT_MEAT.id(),
                                Some(false),
                            )?)) || (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::ENCHANTED_BEEF.id(),
                                Some(false),
                            )?) {
                                return Ok(());
                            }
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::ENCHANTED_CHICKEN_MEAT.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::ENCHANTED_BEAR_MEAT.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::ENCHANTED_RAT_MEAT.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::ENCHANTED_BEEF.id())?))?;
                            rune_script::npcsay(
                                cx,
                                &[
                                    "thank you, that has brought us much closer to reclaiming our stone circle",
                                    "Now go and talk to kaqemeex",
                                    "He will show you what you need to know about herblaw",
                                ],
                            )
                            .await?;
                            player.update_quest_stage(cx, self.get_quest_id(cx)?, 3)?;
                        } else {
                            rune_script::say(cx, &["no not yet"]).await?;
                            let menu: i32 =
                                rune_script::multi(cx, &["What was I meant to be doing again?", "I'll get on with it"])
                                    .await?;
                            if menu == 0 {
                                rune_script::npcsay(
                                    cx,
                                    &[
                                        "I need the raw meat from 4 different animals",
                                        "Which all need to be dipped in the cauldron of thunder",
                                    ],
                                )
                                .await?;
                                let second_menu: i32 = rune_script::multi_bool_strs(
                                    cx,
                                    false,
                                    &["Where can I find this cauldron?", "Ok I'll do that then"],
                                )
                                .await?;
                                //do not send over
                                if second_menu == 0 {
                                    rune_script::say(cx, &["Where can I find this cauldron"]).await?;
                                    rune_script::npcsay(
                                        cx,
                                        &[
                                            "It is in the mysterious underground halls",
                                            "which are somewhere in the woods to the south of here",
                                        ],
                                    )
                                    .await?;
                                } else if second_menu == 1 {
                                    rune_script::say(cx, &["Ok I'll do that then"]).await?;
                                }
                            } else if menu == 1 {
                                // NOTHING
                            }
                        }
                    }
                    3 | -1 => {
                        rune_script::npcsay(cx, &["What can I do for you young 'un?"]).await?;
                        let final_menu: i32 = rune_script::multi(
                            cx,
                            &[
                                "Have you any more work for me, to help reclaim the circle?",
                                "Actually I don't need to speak to you",
                            ],
                        )
                        .await?;
                        if final_menu == 0 {
                            rune_script::npcsay(
                                cx,
                                &["Not at the moment", "I need to make some more preparations myself now"],
                            )
                            .await?;
                        } else if final_menu == 1 {
                            rune_script::mes(cx, &["Sanfew grunts"])?;
                            rune_script::delay(cx, 3).await?;
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for DruidicRitual {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 236)
            && ((((item.get_catalog_id(cx)? == ItemId::RAW_CHICKEN.id())
                || (item.get_catalog_id(cx)? == ItemId::RAW_RAT_MEAT.id()))
                || (item.get_catalog_id(cx)? == ItemId::RAW_BEEF.id()))
                || (item.get_catalog_id(cx)? == ItemId::RAW_BEAR_MEAT.id())));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 236)
                && ((((item.get_catalog_id(cx)? == ItemId::RAW_CHICKEN.id())
                    || (item.get_catalog_id(cx)? == ItemId::RAW_RAT_MEAT.id()))
                    || (item.get_catalog_id(cx)? == ItemId::RAW_BEEF.id()))
                    || (item.get_catalog_id(cx)? == ItemId::RAW_BEAR_MEAT.id()))
            {
                if player.get_quest_stage_quest_interface(cx, self.rc())? <= 0 {
                    player.player_server_message(cx, MessageType::QUEST, Some("Nothing interesting happens"))?;
                    return Ok(());
                }
                if item.get_catalog_id(cx)? == ItemId::RAW_CHICKEN.id() {
                    rune_script::mes(cx, &["You dip the chicken in the cauldron"])?;
                    rune_script::delay(cx, 3).await?;
                    // The raw chicken may be gone by the end of the dip, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RAW_CHICKEN.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    rune_script::give(cx, ItemId::ENCHANTED_CHICKEN_MEAT.id(), 1)?;
                } else if item.get_catalog_id(cx)? == ItemId::RAW_BEAR_MEAT.id() {
                    rune_script::mes(cx, &["You dip the bear meat in the cauldron"])?;
                    rune_script::delay(cx, 3).await?;
                    // The bear meat may be gone by the end of the dip, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RAW_BEAR_MEAT.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    rune_script::give(cx, ItemId::ENCHANTED_BEAR_MEAT.id(), 1)?;
                } else if item.get_catalog_id(cx)? == ItemId::RAW_RAT_MEAT.id() {
                    rune_script::mes(cx, &["You dip the rat meat in the cauldron"])?;
                    rune_script::delay(cx, 3).await?;
                    // The rat meat may be gone by the end of the dip, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RAW_RAT_MEAT.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    rune_script::give(cx, ItemId::ENCHANTED_RAT_MEAT.id(), 1)?;
                } else if item.get_catalog_id(cx)? == ItemId::RAW_BEEF.id() {
                    rune_script::mes(cx, &["You dip the beef in the cauldron"])?;
                    rune_script::delay(cx, 3).await?;
                    // The beef may be gone by the end of the dip, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RAW_BEEF.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    rune_script::give(cx, ItemId::ENCHANTED_BEEF.id(), 1)?;
                }
            }
            Ok(())
        })
    }
}
pub struct kaqemeex {
    me: Weak<kaqemeex>,
}
impl kaqemeex {
    pub const STONE_CIRCLE: i32 = 0;
    pub const ON_MY_WAY_NOW: i32 = 1;
    pub const SEARCH_OF_QUEST: i32 = 2;
    pub fn new(cx: &Cx) -> Result<Rc<kaqemeex>> {
        Ok(Rc::new_cyclic(|me| kaqemeex { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<kaqemeex> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
