// Translated from fastrsc/content/plugins/custom/quests/free/PeelingTheOnion.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::npcs::draynor::aggie::Aggie;
use crate::plugins::authentic::npcs::falador::make_over_mage::MakeOverMage;
use crate::plugins::shared::constants::quest::Quest;
use crate::plugins::shared::constants::quest::QuestStatics;
use crate::plugins::shared::model::quest_reward::QuestReward;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::player_appearance::PlayerAppearance;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifheld_player_i32;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::qsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct PeelingTheOnion {
    me: Weak<PeelingTheOnion>,
}
impl PeelingTheOnion {
    pub const STATE_COMPLETE: i32 = -1;
    pub const STATE_NOT_BEGUN: i32 = 0;
    pub const STATE_STARTED_QUEST_WITH_KRESH: i32 = 1;
    pub const STATE_STARTED_QUEST_WITH_SEDRIDOR: i32 = 2;
    pub const STATE_STARTED_QUEST_WITH_SEDRIDOR_CONFRONTED_KRESH: i32 = 3;
    pub const STATE_PLAYER_CONSIDERS_OGRE: i32 = 4;
    pub const STATE_SEDRIDOR_SUGGESTED_YOU_VISIT_MAKE_OVER_MAGE: i32 = 5;
    pub const STATE_MAKE_OVER_MAGE_GAVE_WAIVER: i32 = 6;
    pub const STATE_SIGNED_WAIVER: i32 = 7;
    pub const STATE_A_NEW_OGRE: i32 = 8;
    pub const STATE_AGGIE_TOLD_PLAYER_TO_COLLECT_ITEMS: i32 = 9;
    pub const STATE_AGGIE_HAS_GIVEN_CLAY: i32 = 10;
    pub const STATE_KRESH_NEEDS_RECIPES: i32 = 11;
    pub fn new(cx: &Cx) -> Result<Rc<PeelingTheOnion>> {
        Ok(Rc::new_cyclic(|me| PeelingTheOnion { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<PeelingTheOnion> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn kresh_dialogue(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        let quest_state: i32 =
            player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PEELING_THE_ONION)?;
        'sw1: {
            match quest_state {
                PeelingTheOnion::STATE_COMPLETE => {
                    if (player.get_settings(cx)?.get_appearance(cx)?.get_skin_colour(cx)? as i32) != 40 {
                        npcsay(cx, Some(player), Some(npc), &["What are you doing in my house?"]).await?;
                        npcsay(cx, Some(player), Some(npc), &["Didn't you see the signs?"]).await?;
                        npcsay(cx, Some(player), Some(npc), &["Or the skull?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Ah, whatever.", "Just don't get too cozy here or I'll have to build another chair"],
                        )
                        .await?;
                        return Ok(());
                    }
                    if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::OGRE_EARS.id())? {
                        npcsay(cx, Some(player), Some(npc), &["Aggh!!!", "get out of here ya earless freak!!"]).await?;
                        return Ok(());
                    }
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Hullo again",
                            "I'm really enjoying the new recipes!",
                            "Fish eye tartare is delicious.",
                            "I'd make some for you some time if you'd like",
                        ],
                    )
                    .await?;
                }
                PeelingTheOnion::STATE_NOT_BEGUN => {
                    npcsay(cx, Some(player), Some(npc), &["What are you doing in my house?"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["Didn't you see the signs?"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["Or the skull?"]).await?;
                    say(cx, Some(player), Some(npc), &["I never saw you out here before"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Yeah well you'll never see anything again if you don't get out"],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["and tell your wizard friends to stop sending people over here"],
                    )
                    .await?;
                    npcsay(cx, Some(player), Some(npc), &["or I'll eat their eyes too"]).await?;
                    say(cx, Some(player), Some(npc), &["Wizard friends?"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["Enough! Get out!"]).await?;
                    player.update_quest_stage(
                        cx,
                        fastrsc_content_api::api::constants::quests::PEELING_THE_ONION,
                        PeelingTheOnion::STATE_STARTED_QUEST_WITH_KRESH,
                    )?;
                }
                PeelingTheOnion::STATE_STARTED_QUEST_WITH_SEDRIDOR => {
                    npcsay(cx, Some(player), Some(npc), &["What are you doing in my house?"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["Didn't you see the signs?"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["Or the skull?"]).await?;
                    say(
                        cx,
                        Some(player),
                        Some(npc),
                        &["I've been sent by the headwizard", "to talk about your eyeball ingestion habits"],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["You'll leave right now or I'll \"ingest\" your eyeballs too"],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["and tell your wizard friends to stop sending people over here"],
                    )
                    .await?;
                    say(cx, Some(player), Some(npc), &["but..."]).await?;
                    npcsay(cx, Some(player), Some(npc), &["Get out of my SWAMP!"]).await?;
                    player.update_quest_stage(
                        cx,
                        fastrsc_content_api::api::constants::quests::PEELING_THE_ONION,
                        PeelingTheOnion::STATE_STARTED_QUEST_WITH_SEDRIDOR_CONFRONTED_KRESH,
                    )?;
                }
                PeelingTheOnion::STATE_A_NEW_OGRE
                | PeelingTheOnion::STATE_AGGIE_TOLD_PLAYER_TO_COLLECT_ITEMS
                | PeelingTheOnion::STATE_AGGIE_HAS_GIVEN_CLAY => {
                    if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::OGRE_EARS.id())? {
                        npcsay(cx, Some(player), Some(npc), &["Aggh!!!", "get out of here ya earless freak!!"]).await?;
                        return Ok(());
                    }
                    npcsay(cx, Some(player), Some(npc), &["Hullo"]).await?;
                    if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::LEATHER_VEST.id())? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Let me stop you right there.",
                                "I don't think I could respect anything said by someone",
                                "who dresses like you.",
                            ],
                        )
                        .await?;
                        return Ok(());
                    }
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "I didn't expect to meet another ogre out here",
                            "Kind of part of why I moved out here, to be honest",
                            "Why are you in my home?",
                        ],
                    )
                    .await?;
                    let why_ogre_visit_kresh: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "I'm selling magazines",
                            "I'm looking for a friend",
                            "Could you stop eating all the newts please?",
                            "Do you have any spare firewood?",
                            "I'm looking for a quest",
                        ],
                    )
                    .await?;
                    match why_ogre_visit_kresh {
                        0 => {
                            npcsay(cx, Some(player), Some(npc), &["Oh, really?", "What kind of magazines?"]).await?;
                            let multi_magazine: i32 = multi(
                                cx,
                                player,
                                Some(npc),
                                &[
                                    "Sports",
                                    "Cooking",
                                    "Lifestyle",
                                    "Swords",
                                    "It's more of a furniture store brochure honestly",
                                ],
                            )
                            .await?;
                            match multi_magazine {
                                0 => {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(npc),
                                        &[
                                            "Oh,",
                                            "I don't really follow the Lumbridge Eagles to be honest",
                                            "Or the Ardougne Chimeras, or any of the gnomeball games...",
                                            "Not interested, thanks.",
                                        ],
                                    )
                                    .await?;
                                    return Ok(());
                                }
                                1 => {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(npc),
                                        &["Yeah?", "I might be interested in some new recipes", "How much is it?"],
                                    )
                                    .await?;
                                    say(cx, Some(player), Some(npc), &["For you, it'd be free"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(npc),
                                        &[
                                            "Alright well I can't refuse that",
                                            "It'll at least make good kindling if nothing else!",
                                        ],
                                    )
                                    .await?;
                                    say(cx, Some(player), Some(npc), &["I'll be right back with it...!"]).await?;
                                    player.set_quest_stage(
                                        cx,
                                        fastrsc_content_api::api::constants::quests::PEELING_THE_ONION,
                                        PeelingTheOnion::STATE_KRESH_NEEDS_RECIPES,
                                    )?;
                                    return Ok(());
                                }
                                2 => {
                                    npcsay(cx, Some(player), Some(npc), &["Uhm, what kind of lifestyle?"]).await?;
                                    say(cx, Some(player), Some(npc), &["Uh,... Ogre, Lifestyle..."]).await?;
                                    npcsay(cx, Some(player), Some(npc), &["I think I've got that covered."]).await?;
                                    return Ok(());
                                }
                                3 => {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(npc),
                                        &[
                                            "Oh, I've got no use for those",
                                            "It doesn't take much to squish a newt, hahaha",
                                        ],
                                    )
                                    .await?;
                                    return Ok(());
                                }
                                4 => {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(npc),
                                        &[
                                            "Well, I don't think I need any furniture",
                                            "My home is pretty well maxed out I think",
                                            "Unless I build an addition",
                                            "Thanks anyway.",
                                        ],
                                    )
                                    .await?;
                                    return Ok(());
                                }
                                _ => {
                                    return Ok(());
                                }
                            }
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Interesting.",
                                    "Well, we can be penpals!",
                                    "You go back to your home, and I'll stay here.",
                                    "You write me a letter any time you like.",
                                    "Sound good?",
                                    "I'm going to get back to what I was doing now,",
                                    "standing alone in my house.",
                                ],
                            )
                            .await?;
                            return Ok(());
                        }
                        1 => {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Interesting.",
                                    "Well, we can be penpals!",
                                    "You go back to your home, and I'll stay here.",
                                    "You write me a letter any time you like.",
                                    "Sound good?",
                                    "I'm going to get back to what I was doing now,",
                                    "standing alone in my house.",
                                ],
                            )
                            .await?;
                            return Ok(());
                        }
                        2 => {
                            npcsay(cx, Some(player), Some(npc), &["Why should I?"]).await?;
                            say(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "It's getting really hard to find newts or frogs anymore",
                                    "If you keep eating their eyes, soon there won't be any left",
                                ],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &["I suppose it *has* been getting harder to find them."],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(npc), &["What about you, what are you eating?"]).await?;
                            say(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Oh, you know,",
                                    "Spiders... Rats...",
                                    "Even fish are good eating. The heads are delicious",
                                ],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Tell you what, if you can get me some good recipes,",
                                    "I'd be happy to give the little buggers a break",
                                ],
                            )
                            .await?;
                            player.set_quest_stage(
                                cx,
                                fastrsc_content_api::api::constants::quests::PEELING_THE_ONION,
                                PeelingTheOnion::STATE_KRESH_NEEDS_RECIPES,
                            )?;
                        }
                        3 => {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Sure. There's some by the door.",
                                    "You can grab some on your way out",
                                    "Which had ought to be soon",
                                ],
                            )
                            .await?;
                            return Ok(());
                        }
                        4 => {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "A quest, eh?",
                                    "I happen to know an unfortunate princess",
                                    "locked away in a dragon-guarded castle",
                                    "a castle which is surrounded by hot boiling lava!",
                                    "It's very very far away from here, to the west.",
                                    "Oh so far, far, away. Just keep walking west.",
                                    "Good luck, brave knight.",
                                ],
                            )
                            .await?;
                        }
                        -1 => {
                            return Ok(());
                        }
                        _ => {}
                    }
                    break 'sw1;
                }
                PeelingTheOnion::STATE_KRESH_NEEDS_RECIPES => {
                    if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::OGRE_EARS.id())? {
                        npcsay(cx, Some(player), Some(npc), &["Aggh!!!", "get out of here ya earless freak!!"]).await?;
                        return Ok(());
                    }
                    npcsay(cx, Some(player), Some(npc), &["Hullo again", "Have you got the recipes?"]).await?;
                    if ifheld_player_i32(cx, player, ItemId::OGRE_RECIPES.id())? {
                        say(cx, Some(player), Some(npc), &["Yes, here you go"]).await?;
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::OGRE_RECIPES.id(), 1)?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        npcsay(cx, Some(player), Some(npc), &["hmmm...", "Oooh...", "Oh that's clever"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Yeah, these are great. I'll be trying all of these", "Thanks a lot, friend!"],
                        )
                        .await?;
                        player
                            .send_quest_complete(cx, fastrsc_content_api::api::constants::quests::PEELING_THE_ONION)
                            .await?;
                    } else {
                        say(cx, Some(player), Some(npc), &["Not yet"]).await?;
                        npcsay(cx, Some(player), Some(npc), &["I'm waaaiting..."]).await?;
                    }
                }
                _ => {
                    say(cx, Some(player), Some(npc), &["What was I supposed to do again?"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["I'm a terrifying ogre! Get out!"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Or I'll make a nice eyeball stew out of you", "and everyone else at the wizards tower"],
                    )
                    .await?;
                    say(cx, Some(player), Some(npc), &["Eep!"]).await?;
                }
            }
        }
        Ok(())
    }
    pub async fn sedridor_dialogue(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        let quest_state: i32 =
            player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PEELING_THE_ONION)?;
        if (quest_state >= PeelingTheOnion::STATE_A_NEW_OGRE)
            && (!player.get_cache(cx)?.has_key(cx, Some("talkedToSedridorAsOgre"))?)
        {
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &[
                    Some("Argh!!".to_string()),
                    Some(format!("Oh, you scared me... I really hope you're {}", player.get_username(cx)?)),
                ],
            )
            .await?;
            say(cx, Some(player), Some(npc), &["Yes, it's me"]).await?;
            player.get_cache(cx)?.store(cx, Some("talkedToSedridorAsOgre"), true)?;
        }
        match quest_state {
            PeelingTheOnion::STATE_COMPLETE => {
                player.get_cache(cx)?.remove(cx, Some("sedridor_post_kresh_quest_dialogue"))?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        Some(format!("Welcome back {}", player.get_username(cx)?)),
                        Some("Did the ogre like the new recipes?".to_string()),
                        Some("Is he going to stop eating all the newt eyes?".to_string()),
                    ],
                )
                .await?;
                say(
                    cx,
                    Some(player),
                    Some(npc),
                    &["Yes, all is well now", "He should be eating a lot more fish heads and swamplarva now"],
                )
                .await?;
                npcsay(cx, Some(player), Some(npc), &["That's really great to hear"]).await?;
                say(cx, Some(player), Some(npc), &["So... do I get some kind of reward?"]).await?;
                if player.get_cache(cx)?.has_key(cx, Some("ogre_makeover_voucher"))? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "I've heard that the Make over mage",
                            "made some great discoveries as a result of all this.",
                            "You should give him a visit",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(npc), &["Okay, but what about from you?"]).await?;
                }
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["Well, I'm willing to overlook the damage to my recipe book", "if that counts"],
                )
                .await?;
                say(cx, Some(player), Some(npc), &["That does not count"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "I suppose I could part with some coins from our treasury",
                        "You did help us all quite a lot with this one.",
                    ],
                )
                .await?;
                mes(cx, &["Sedridor gives you 750 gp"])?;
                delay(cx, 3).await?;
                give(cx, Some(player), ItemId::COINS.id(), 750)?;
                say(cx, Some(player), Some(npc), &["Thanks, I was glad to help"]).await?;
            }
            PeelingTheOnion::STATE_NOT_BEGUN | PeelingTheOnion::STATE_STARTED_QUEST_WITH_KRESH => {
                if quest_state == PeelingTheOnion::STATE_NOT_BEGUN {
                    // menu.add("Do you have any other quests for me?");
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Yes actually.",
                            "There is the matter of an ogre in the nearby swamp",
                            "who keeps eating all the eyes of the newts and frogs.",
                        ],
                    )
                    .await?;
                } else {
                    // menu.add("Have you been sending people to bother an ogre?");
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Yes actually.",
                            "That ogre has been a real menace",
                            "he's been eating the eyes of any newt or frog",
                            "that gets close to him",
                        ],
                    )
                    .await?;
                }
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Not only is this...",
                        "rather disturbing",
                        "but it's starting to cause supply chain issues.",
                        "Soon enough there won't be any frogs or newts with eyes left I fear",
                        "both are a critical magical component",
                        "for certain types of elixirs",
                    ],
                )
                .await?;
                if quest_state == PeelingTheOnion::STATE_NOT_BEGUN {
                    say(cx, Some(player), Some(npc), &["Okay, I'll go try talking to him"]).await?;
                    player.update_quest_stage(
                        cx,
                        fastrsc_content_api::api::constants::quests::PEELING_THE_ONION,
                        PeelingTheOnion::STATE_STARTED_QUEST_WITH_SEDRIDOR,
                    )?;
                    npcsay(cx, Some(player), Some(npc), &["Good luck"]).await?;
                } else {
                    // player has already been to kresh
                    say(cx, Some(player), Some(npc), &["I've been to see that ogre actually"]).await?;
                    PeelingTheOnion::player_talks_to_sedridor_after_meeting_kresh(cx, player, npc).await?;
                }
            }
            PeelingTheOnion::STATE_STARTED_QUEST_WITH_SEDRIDOR => {
                // menu.add("What was I supposed to do again?");
                npcsay(cx, Some(player), Some(npc), &["See if you can convince that ogre not to eat so many eyeballs"])
                    .await?;
                npcsay(cx, Some(player), Some(npc), &["He's in Lumbridge Swamp"]).await?;
                say(cx, Some(player), Some(npc), &["Okay"]).await?;
                let kill_choice: i32 =
                    multi(cx, player, Some(npc), &["Should I just kill him?", "I'll get to it"]).await?;
                if kill_choice == 0 {
                    npcsay(cx, Some(player), Some(npc), &["Heavens no! We're not barbarians."]).await?;
                }
            }
            PeelingTheOnion::STATE_STARTED_QUEST_WITH_SEDRIDOR_CONFRONTED_KRESH => {
                // menu.add("I've been to see the ogre");
                PeelingTheOnion::player_talks_to_sedridor_after_meeting_kresh(cx, player, npc).await?;
            }
            PeelingTheOnion::STATE_PLAYER_CONSIDERS_OGRE => {
                PeelingTheOnion::player_reconsiders_ogre(cx, player, npc).await?;
            }
            PeelingTheOnion::STATE_SEDRIDOR_SUGGESTED_YOU_VISIT_MAKE_OVER_MAGE
            | PeelingTheOnion::STATE_MAKE_OVER_MAGE_GAVE_WAIVER
            | PeelingTheOnion::STATE_SIGNED_WAIVER => {
                // menu.add("What was I supposed to do again?");
                npcsay(cx, Some(player), Some(npc), &["You should go see the Make over mage about becoming an ogre."])
                    .await?;
                say(cx, Some(player), Some(npc), &["Right, that makes sense."]).await?;
            }
            PeelingTheOnion::STATE_A_NEW_OGRE | PeelingTheOnion::STATE_AGGIE_TOLD_PLAYER_TO_COLLECT_ITEMS => {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["The disguise looks great", "except", "Aren't you missing the ears?"],
                )
                .await?;
                if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::LEATHER_VEST.id())? {
                    npcsay(cx, Some(player), Some(npc), &["And you might benefit from a vest, as well."]).await?;
                }
                say(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Yeah, it didn't go 100% to plan at the Make over mage.",
                        "He said I should make the ears out of clay",
                        "And ask Aggie for help if I can't get the colour right",
                    ],
                )
                .await?;
                npcsay(cx, Some(player), Some(npc), &["That sounds like a good plan"]).await?;
                if (!player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::LEATHER_VEST.id())?)
                    && (!ifheld_player_i32(cx, player, ItemId::LEATHER_VEST.id())?)
                {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "I would also suggest taking a knife to some leather armour",
                            "to make a kind of vest like the ogre has.",
                            "He's more likely to take you seriously if you're well dressed",
                        ],
                    )
                    .await?;
                }
            }
            PeelingTheOnion::STATE_AGGIE_HAS_GIVEN_CLAY => {
                if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::OGRE_EARS.id())? {
                    npcsay(cx, Some(player), Some(npc), &["The disguise looks great"]).await?;
                    if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::LEATHER_VEST.id())? {
                        npcsay(cx, Some(player), Some(npc), &["except", "you might benefit from a vest."]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "I would suggest taking a knife to some leather armour",
                                "to make a kind of vest like the ogre has.",
                                "He's more likely to take you seriously if you're well dressed",
                            ],
                        )
                        .await?;
                    } else {
                        npcsay(cx, Some(player), Some(npc), &["I think you're all ready to go confront the ogre"])
                            .await?;
                    }
                } else {
                    npcsay(cx, Some(player), Some(npc), &["The disguise looks great"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["except", "You don't have any ogre ears?"]).await?;
                    if ifheld_player_i32(cx, player, ItemId::OGRE_EARS.id())? {
                        say(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Well, things didn't exactly go to plan at the makeover mage",
                                "But I've got some prosthetic ones in my bag",
                            ],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Well, put them on,", "I'd like to see the whole outfit"],
                        )
                        .await?;
                    } else if ifheld_player_i32(cx, player, ItemId::YELLOWGREEN_CLAY.id())? {
                        say(
                            cx,
                            Some(player),
                            Some(npc),
                            &["I got some coloured clay", "which could be made into some prosthetic ears"],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(npc), &["Oh, well,", "Let me know when you get it sorted."])
                            .await?;
                    } else {
                        say(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Yes, things didn't exactly go to plan at the makeover mage",
                                "Aggie helped me out,",
                                "But then I lost the moulding clay she gave me to create some prosthetic ears...",
                            ],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Oh. Well. You'll need them.", "Maybe Aggie can sort you out again..."],
                        )
                        .await?;
                    }
                }
            }
            PeelingTheOnion::STATE_KRESH_NEEDS_RECIPES => {
                say(cx, Some(player), Some(npc), &["Sedridor, the disguise worked!"]).await?;
                npcsay(cx, Some(player), Some(npc), &["Great! Did he agree to stop eating the newts?"]).await?;
                say(
                    cx,
                    Some(player),
                    Some(npc),
                    &["He said he'd be willing to give them a break", "if he knew what else to eat"],
                )
                .await?;
                if !ifheld_player_i32(cx, player, ItemId::OGRE_RECIPES.id())? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Hmm.",
                            "I once picked up an odd recipe book compilation,",
                            "It was a collection of recipes even from non-human cultures.",
                            "It'd likely have ogre recipes.",
                            "See if you can find it on the bookcase over there.",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                say(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "I found some ogre recipes on the bookcase over there",
                        "So now I'll be going back to drop them off",
                    ],
                )
                .await?;
                npcsay(cx, Some(player), Some(npc), &["Excellent!"]).await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn make_over_mage_dialogue(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        let quest_state: i32 =
            player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PEELING_THE_ONION)?;
        match quest_state {
            PeelingTheOnion::STATE_SEDRIDOR_SUGGESTED_YOU_VISIT_MAKE_OVER_MAGE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Are you happy with your looks?",
                        "If not I can change them for the cheap cheap price",
                        "Of 3000 coins",
                    ],
                )
                .await?;
                let opt: i32 = multi(
                    cx,
                    player,
                    Some(npc),
                    &["I'm happy with how I look thank you", "I'm wondering if you could make me look like an ogre?"],
                )
                .await?;
                if opt == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["An ogre?", "What on earth would you want to look like that for?"],
                    )
                    .await?;
                    say(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Sedridor says it might be a good disguise",
                            "to talk to the ogre in Lumbridge swamp eating all the newt and frog eyes",
                        ],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Is that what's happening?",
                            "I noticed prices on those were way up at Aggie's",
                            "Not that I needed any at the time",
                        ],
                    )
                    .await?;
                    say(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Yeah. Sedridor is afraid that the ogre might eat",
                            "all the newts and frogs in the swamp soon",
                            "unless someone intervenes.",
                        ],
                    )
                    .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "I'll do my best but species transmogrification isn't",
                            "a very advanced field.",
                            "I won't charge you for this,",
                            "as it's for a good cause,",
                            "and you're essentially going to be a guinea pig",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(npc), &["No, not a Guinea Pig, an Ogre!"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Right.", "If you could please sign this waiver,", "we'll give it a go"],
                    )
                    .await?;
                    give(cx, Some(player), ItemId::MAKEOVER_WAIVER.id(), 1)?;
                    player.set_quest_stage(
                        cx,
                        fastrsc_content_api::api::constants::quests::PEELING_THE_ONION,
                        PeelingTheOnion::STATE_MAKE_OVER_MAGE_GAVE_WAIVER,
                    )?;
                }
            }
            PeelingTheOnion::STATE_MAKE_OVER_MAGE_GAVE_WAIVER => {
                npcsay(cx, Some(player), Some(npc), &["Have you signed the waiver yet?"]).await?;
                if !ifheld(cx, player, ItemId::MAKEOVER_WAIVER.id(), 1)? {
                    say(cx, Some(player), Some(npc), &["I've actually lost the agreement"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["That's okay, I have a lot of these."]).await?;
                    // lmao
                    give(cx, Some(player), ItemId::MAKEOVER_WAIVER.id(), 1)?;
                    mes(cx, &["The Mage hands you another copy of the liability waiver"])?;
                } else {
                    let lie: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &["Yes, and I'm ready. Here's the waiver.", "No, still reading..."],
                    )
                    .await?;
                    if lie == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Hmmm... no, it's not signed.",
                                "This is important and must be signed before I can help you.",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(npc), &["Oh, my bad"]).await?;
                    }
                }
            }
            PeelingTheOnion::STATE_SIGNED_WAIVER => {
                npcsay(cx, Some(player), Some(npc), &["Have you signed the waiver yet?"]).await?;
                if !ifheld(cx, player, ItemId::MAKEOVER_WAIVER.id(), 1)? {
                    say(cx, Some(player), Some(npc), &["I've actually lost the agreement"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["That's okay, I have a lot of these."]).await?;
                    // lmao
                    give(cx, Some(player), ItemId::MAKEOVER_WAIVER.id(), 1)?;
                    mes(cx, &["The Mage hands you another copy of the liability waiver"])?;
                    player.set_quest_stage(
                        cx,
                        fastrsc_content_api::api::constants::quests::PEELING_THE_ONION,
                        PeelingTheOnion::STATE_MAKE_OVER_MAGE_GAVE_WAIVER,
                    )?;
                } else {
                    let truth: i32 = multi(
                        cx,
                        player,
                        Some(npc),
                        &["Yes, and I'm ready. Here's the waiver.", "No, still reading..."],
                    )
                    .await?;
                    if truth == 0 {
                        if player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new_i32_i32(cx, ItemId::MAKEOVER_WAIVER.id(), 1)?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Great! I'll get that squared away.", "And we're good to go"],
                        )
                        .await?;
                        mes(cx, &["The Mage makes a gesture with his arms like he's preparing for flight"])?;
                        delay(cx, 8).await?;
                        mes(cx, &["Then he moves one of his hands into the shape of an L against his forehead"])?;
                        delay(cx, 8).await?;
                        mes(cx, &["As he swings both arms down, you begin to feel a very strange bodily sensation"])?;
                        delay(cx, 8).await?;
                        qsay(cx, player, Some(npc), &["Aaaaaaaa"])?;
                        PeelingTheOnion::become_ogre(cx, player).await?;
                        mes(cx, &["You feel like you've been smashed right in the mouth"])?;
                        delay(cx, 5).await?;
                        say(cx, Some(player), Some(npc), &["eughh...."]).await?;
                        mes(cx, &["Your left eye feels a bit dry too"])?;
                        delay(cx, 5).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Hmmm, well,... it's at least most of the way there", "How do you feel?"],
                        )
                        .await?;
                        say(cx, Some(player), Some(npc), &["Per the agreement, I must report I feel fine"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Great!", "It does seem like you're not quite all the way an ogre though"],
                        )
                        .await?;
                        say(cx, Some(player), Some(npc), &["Oh?"]).await?;
                        npcsay(cx, Some(player), Some(npc), &["I was really hoping to get the ears right too"]).await?;
                        mes(cx, &["You feel around your head and only find your regular human ears"])?;
                        delay(cx, 5).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "I think you can sculpt some out of coloured clay.",
                                "That should work. Talk to Aggie if you have trouble getting the colour right.",
                                "I don't think it'd be wise to try pushing my magic further.",
                            ],
                        )
                        .await?;
                        player.set_quest_stage(
                            cx,
                            fastrsc_content_api::api::constants::quests::PEELING_THE_ONION,
                            PeelingTheOnion::STATE_A_NEW_OGRE,
                        )?;
                    }
                }
            }
            PeelingTheOnion::STATE_A_NEW_OGRE
            | PeelingTheOnion::STATE_AGGIE_TOLD_PLAYER_TO_COLLECT_ITEMS
            | PeelingTheOnion::STATE_AGGIE_HAS_GIVEN_CLAY
            | PeelingTheOnion::STATE_KRESH_NEEDS_RECIPES => {
                say(cx, Some(player), Some(npc), &["What was I meant to do again?"]).await?;
                if ifheld_player_i32(cx, player, ItemId::OGRE_EARS.id())? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "I see you got the ears worked out",
                            "You'll likely want to check back in with Sedridor",
                            "Tell him I said Hi",
                        ],
                    )
                    .await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "I think you should sculpt some ears out of coloured clay.",
                            "Talk to Aggie if you have trouble getting the colour right.",
                        ],
                    )
                    .await?;
                }
            }
            _ => {
                MakeOverMage::make_over_mage_authentic_dialogue(cx, player, npc).await?;
            }
        }
        Ok(())
    }
    pub async fn aggie_dialogue(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        let quest_state: i32 =
            player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PEELING_THE_ONION)?;
        match quest_state {
            PeelingTheOnion::STATE_A_NEW_OGRE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Ooh, hello dearie",
                        "I don't get many ogres in my shop",
                        "Feel free to help yourself to some cheese",
                    ],
                )
                .await?;
                say(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "I'm actually a human",
                        "I'm just disguised as an ogre to try and solve",
                        "the newt & frog eye supply chain issues",
                    ],
                )
                .await?;
                npcsay(cx, Some(player), Some(npc), &["Disguised?"]).await?;
                mes(cx, &["Aggie pokes at your skin"])?;
                delay(cx, 4).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Ugh",
                        "Why didn't you come to me first?",
                        "I could have set you up with a nice skin paste",
                        "Those wizards are always so... literal...",
                        "You can go really far with just practical effects.",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(npc), &["I wish I had known that earlier."]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "yes, well, I do wish you luck.",
                        "My sister Betty has been in a real tuft about those newt eyes",
                    ],
                )
                .await?;
                say(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Actually I was hoping you could still help me.",
                        "The Make over mage didn't exactly get the spell right",
                        "and I'm missing the ears.",
                        "He said that you might be able to mix a dye",
                        "for some coloured sculpting clay to stick on my head.",
                    ],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "That man charges a fortune.",
                        "I really wish he'd refer people to me sooner",
                        "We'd avoid a lot more messes like this.",
                    ],
                )
                .await?;
                let messes: i32 =
                    multi(cx, player, Some(npc), &["A lot more messes?", "What do you need for the sculpting clay?"])
                        .await?;
                if messes == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Yes. Nearly everything that man does",
                            "could be accomplished with much cheaper skin or clothing dyes.",
                            "The instant body morphing stuff,",
                            "of course you'll need to involve magic for *that*",
                            "but a lot of people go to him just to change the colour of their pants!",
                            "For 3000 coins!",
                            "You could buy a boat and a half for that much...",
                            "What's more is I've heard he's started having people",
                            "sign really invasive and probably non-legally-binding waivers",
                            "As a result of some very unfortunate accidents...",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(npc), &["Wow..."]).await?;
                    npcsay(cx, Some(player), Some(npc), &["Thanks for letting Aggie rant, deary"]).await?;
                    say(cx, Some(player), Some(npc), &["What do you need for the sculpting clay?"]).await?;
                } else if messes == (-1) {
                    return Ok(());
                }
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Right, well of course we'll need some soft clay.",
                        "To match ogre skin, your variety of ogre anyway,",
                        "it's really closer to yellow than it is to green.",
                        "I'll need 4 onions, to make some yellow dyes",
                        "and 1 woad leaf, for a little blue",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(npc), &["Thanks Aggie"]).await?;
                player.set_quest_stage(
                    cx,
                    fastrsc_content_api::api::constants::quests::PEELING_THE_ONION,
                    PeelingTheOnion::STATE_AGGIE_TOLD_PLAYER_TO_COLLECT_ITEMS,
                )?;
            }
            PeelingTheOnion::STATE_AGGIE_TOLD_PLAYER_TO_COLLECT_ITEMS => {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["Hello dearie", "Have you got all the things for the ogre-skin clay?"],
                )
                .await?;
                if (ifheld(cx, player, ItemId::SOFT_CLAY.id(), 1)? && ifheld(cx, player, ItemId::ONION.id(), 4)?)
                    && ifheld(cx, player, ItemId::WOAD_LEAF.id(), 1)?
                {
                    say(cx, Some(player), Some(npc), &["Yes, I have it all"]).await?;
                    // The things may be gone by the end of the line, a deliberate deviation (design §2, U179).
                    if ((!ifheld(cx, player, ItemId::SOFT_CLAY.id(), 1)?)
                        || (!ifheld(cx, player, ItemId::ONION.id(), 4)?))
                        || (!ifheld(cx, player, ItemId::WOAD_LEAF.id(), 1)?)
                    {
                        return Ok(());
                    }
                    for i in 0..3 {
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ONION.id())?))?;
                    }
                    if player.get_carried_items(cx)?.remove_items(
                        cx,
                        &[
                            Item::new_i32_i32(cx, ItemId::SOFT_CLAY.id(), 1)?,
                            Item::new_i32_i32(cx, ItemId::ONION.id(), 1)?,
                            Item::new_i32_i32(cx, ItemId::WOAD_LEAF.id(), 1)?,
                        ],
                    )? {
                        mes(cx, &["Aggie takes all the items"])?;
                        delay(cx, 3).await?;
                        npcsay(cx, Some(player), Some(npc), &["Fernstehen, Isobutane, Papaya, DonkeyDash, Nearpennt"])
                            .await?;
                        give(cx, Some(player), ItemId::YELLOWGREEN_CLAY.id(), 1)?;
                        mes(cx, &["Aggie hands you some gloopy yellowgreen clay"])?;
                        delay(cx, 3).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["There you go dearie, your ears-to-be", "That will make you look like a proper ogre"],
                        )
                        .await?;
                        player.set_quest_stage(
                            cx,
                            fastrsc_content_api::api::constants::quests::PEELING_THE_ONION,
                            PeelingTheOnion::STATE_AGGIE_HAS_GIVEN_CLAY,
                        )?;
                    }
                } else {
                    say(cx, Some(player), Some(npc), &["No, not yet"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["You'll need some soft clay, four onions, and a woad leaf."])
                        .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["No charge,", "since I feel sorry that you had to deal with the Make over mage"],
                    )
                    .await?;
                    say(cx, Some(player), Some(npc), &["Thanks Aggie"]).await?;
                }
            }
            PeelingTheOnion::STATE_AGGIE_HAS_GIVEN_CLAY | PeelingTheOnion::STATE_KRESH_NEEDS_RECIPES => {
                if player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::OGRE_EARS.id())? {
                    say(cx, Some(player), Some(npc), &["Check out my ogre ears!"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["They look lovely, deary"]).await?;
                    return Ok(());
                }
                if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::OGRE_EARS.id(), None)?)
                    && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::YELLOWGREEN_CLAY.id(), None)?)
                {
                    PeelingTheOnion::make_another_clay(cx, player, npc, false).await?;
                    return Ok(());
                } else {
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::YELLOWGREEN_CLAY.id(), None)? {
                        say(cx, Some(player), Some(npc), &["What should I do with this stuff again?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Kind of press into it until it looks like how you want"],
                        )
                        .await?;
                        return Ok(());
                    }
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::OGRE_EARS.id(), None)? {
                        say(cx, Some(player), Some(npc), &["I made the ogre ears!"]).await?;
                        npcsay(cx, Some(player), Some(npc), &["Wonderful."]).await?;
                        return Ok(());
                    }
                }
                // shouldn't be reachable, but just bail out to regular dialogue
                Aggie::aggie_dialogue(cx, player, npc, -1).await?;
            }
            _ => {
                Aggie::aggie_dialogue(cx, player, npc, -1).await?;
            }
        }
        Ok(())
    }
    pub async fn make_another_clay(cx: &Cx, player: Player, npc: Npc, postquest: bool) -> Result<()> {
        if !postquest {
            say(cx, Some(player), Some(npc), &["I think I've lost the clay"]).await?;
        } else {
            say(cx, Some(player), Some(npc), &["I lost my other pair of ears..."]).await?;
        }
        if (ifheld(cx, player, ItemId::SOFT_CLAY.id(), 1)? && ifheld(cx, player, ItemId::ONION.id(), 4)?)
            && ifheld(cx, player, ItemId::WOAD_LEAF.id(), 1)?
        {
            say(cx, Some(player), Some(npc), &["But I've got everything needed to make another"]).await?;
            if !ifheld(cx, player, ItemId::COINS.id(), 20)? {
                mes(cx, &["You offer up the clay, onions, and woad leaf."])?;
                delay(cx, 4).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["The money too, dearie.", "I can't do this for free every time!", "I'll need 20 coins"],
                )
                .await?;
                say(cx, Some(player), Some(npc), &["Oh, okay. Be right back."]).await?;
                return Ok(());
            }
            for i in 0..3 {
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ONION.id())?))?;
            }
            if player.get_carried_items(cx)?.remove_items(
                cx,
                &[
                    Item::new_i32_i32(cx, ItemId::SOFT_CLAY.id(), 1)?,
                    Item::new_i32_i32(cx, ItemId::ONION.id(), 1)?,
                    Item::new_i32_i32(cx, ItemId::WOAD_LEAF.id(), 1)?,
                    Item::new_i32_i32(cx, ItemId::COINS.id(), 20)?,
                ],
            )? {
                mes(cx, &["Aggie takes all the items"])?;
                delay(cx, 3).await?;
                npcsay(cx, Some(player), Some(npc), &["Fernstehen, Isobutane, Papaya, DonkeyDash, Nearpennt"]).await?;
                give(cx, Some(player), ItemId::YELLOWGREEN_CLAY.id(), 1)?;
                mes(cx, &["Aggie hands you some gloopy yellowgreen clay"])?;
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &["There you go dearie, your ears-to-be", "That will make you look like a proper ogre"],
                )
                .await?;
            }
        } else {
            npcsay(cx, Some(player), Some(npc), &["Hmmm, okay. I can make you some more."]).await?;
            npcsay(cx, Some(player), Some(npc), &["You'll need some soft clay, four onions, and a woad leaf."]).await?;
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &["I'll also want 20 coins this time.", "Then we'll get you set back up again."],
            )
            .await?;
            say(cx, Some(player), Some(npc), &["Thanks Aggie"]).await?;
        }
        Ok(())
    }
    pub async fn player_talks_to_sedridor_after_meeting_kresh(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(npc), &["How did it go?"]).await?;
        say(cx, Some(player), Some(npc), &["Very poorly. He threatened to eat my eyes!"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "Oh dear.",
                "I was afraid of that, if I'm honest.",
                "We've tried talking to him before.",
                "I thought maybe a non-wizard would have better luck",
                "But I'm starting to think he won't listen to anyone.",
            ],
        )
        .await?;
        say(cx, Some(player), Some(npc), &["What can we do?"]).await?;
        npcsay(cx, Some(player), Some(npc), &["I've got one more idea.", "He might listen to an ogre."]).await?;
        say(cx, Some(player), Some(npc), &["Do you know anyone like that...?"]).await?;
        npcsay(cx, Some(player), Some(npc), &["No... but, it could be possible to turn you into one."]).await?;
        say(cx, Some(player), Some(npc), &["One what"]).await?;
        npcsay(cx, Some(player), Some(npc), &["An ogre."]).await?;
        let sounds_great_lol: i32 =
            multi(cx, player, Some(npc), &["No, no I don't think so.", "Yeah okay, that sounds great!"]).await?;
        if sounds_great_lol == 0 {
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &[
                    "It'd only be temporary, but of course I understand your hesitation.",
                    "Think it over, and of course let me know if you have any better ideas...",
                ],
            )
            .await?;
            player.update_quest_stage(
                cx,
                fastrsc_content_api::api::constants::quests::PEELING_THE_ONION,
                PeelingTheOnion::STATE_PLAYER_CONSIDERS_OGRE,
            )?;
            return Ok(());
        } else if sounds_great_lol == 1 {
            npcsay(cx, Some(player), Some(npc), &["Thankyou for your help"]).await?;
            PeelingTheOnion::handle_one_time_tele(cx, player, npc).await?;
        }
        Ok(())
    }
    pub async fn player_reconsiders_ogre(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        // menu.add("I've reconsidered and I'm ready to become an ogre...");
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &["Excellent! I'm really glad to hear that.", "We all appreciate your efforts."],
        )
        .await?;
        PeelingTheOnion::handle_one_time_tele(cx, player, npc).await?;
        Ok(())
    }
    pub async fn handle_one_time_tele(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "First of all, go talk to the Make over Mage.",
                "He's a bit weird, but specialised and quite good at what he does.",
                "He might be able to turn you into an ogre.",
            ],
        )
        .await?;
        player.update_quest_stage(
            cx,
            fastrsc_content_api::api::constants::quests::PEELING_THE_ONION,
            PeelingTheOnion::STATE_SEDRIDOR_SUGGESTED_YOU_VISIT_MAKE_OVER_MAGE,
        )?;
        let where_: i32 = multi(cx, player, Some(npc), &["Where is he?", "Alright, will do"]).await?;
        if where_ == 0 {
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &[
                    "He's far to the north-west.",
                    "Take the road out of here north to the crossroads",
                    "At that crossroads, take the road west towards Falador",
                    "Go past Falador until you get to the crafter's guild",
                    "And you'll find the make over mage just a bit north-west of there",
                ],
            )
            .await?;
            let tele_me: i32 =
                multi(cx, player, Some(npc), &["Okay thanks", "Couldn't you just teleport me there please?"]).await?;
            if tele_me == 1 {
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Well, there's a teleportation node at the nearby darkwizards tower.",
                        "The wizards at the guild have been researching it.",
                        "He's just a bit south, past the south gate, from there.",
                        "It's a bit dangerous, but I could put you up there if it would help.",
                    ],
                )
                .await?;
                let agree: i32 = multi(cx, player, Some(npc), &["Ok, I agree", "I'd better just walk"]).await?;
                if agree == 0 {
                    npcsay(cx, Some(player), Some(npc), &["Brace yourself"]).await?;
                    player.teleport(cx, 362, 1515)?;
                } else if agree == 1 {
                    npcsay(cx, Some(player), Some(npc), &["Okay, sounds good."]).await?;
                }
            }
        }
        Ok(())
    }
    pub async fn become_ogre(cx: &Cx, player: Player) -> Result<()> {
        let original_appearance: PlayerAppearance = player.get_settings(cx)?.get_appearance(cx)?;
        let ogre_appearance: PlayerAppearance =
            PlayerAppearance::new(cx, 0, 14, 12, 40, 8, original_appearance.get_sprites(cx)?.get(1)?)?;
        let mut old_worn: Arr<i32> = player.get_worn_items(cx)?;
        let mut old_appearance: Arr<i32> = player.get_settings(cx)?.get_appearance(cx)?.get_sprites(cx)?;
        player.get_settings(cx)?.set_appearance(cx, ogre_appearance)?;
        let mut new_appearance: Arr<i32> = player.get_settings(cx)?.get_appearance(cx)?.get_sprites(cx)?;
        for i in 0..12 {
            if old_worn.get(i)? == old_appearance.get(i)? {
                player.update_worn_items_i32_i32(cx, i, new_appearance.get(i)?)?;
            }
        }
        for ogre_flash in 0..3 {
            delay_none(cx).await?;
            old_worn = player.get_worn_items(cx)?;
            old_appearance = player.get_settings(cx)?.get_appearance(cx)?.get_sprites(cx)?;
            player.get_settings(cx)?.set_appearance(cx, original_appearance)?;
            new_appearance = player.get_settings(cx)?.get_appearance(cx)?.get_sprites(cx)?;
            for i in 0..12 {
                if old_worn.get(i)? == old_appearance.get(i)? {
                    player.update_worn_items_i32_i32(cx, i, new_appearance.get(i)?)?;
                }
            }
            delay_none(cx).await?;
            old_worn = player.get_worn_items(cx)?;
            old_appearance = player.get_settings(cx)?.get_appearance(cx)?.get_sprites(cx)?;
            player.get_settings(cx)?.set_appearance(cx, ogre_appearance)?;
            new_appearance = player.get_settings(cx)?.get_appearance(cx)?.get_sprites(cx)?;
            for i in 0..12 {
                if old_worn.get(i)? == old_appearance.get(i)? {
                    player.update_worn_items_i32_i32(cx, i, new_appearance.get(i)?)?;
                }
            }
        }
        Ok(())
    }
    pub fn aggie_has_dialogue(cx: &Cx, player: Player) -> Result<bool> {
        let quest_state: i32 =
            player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PEELING_THE_ONION)?;
        return Ok(nn(&config(cx)?)?.want_custom_quests(cx)? && (quest_state >= PeelingTheOnion::STATE_A_NEW_OGRE));
    }
    pub async fn bookcase_search(cx: &Cx, player: Player) -> Result<()> {
        if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PEELING_THE_ONION)?
            >= PeelingTheOnion::STATE_KRESH_NEEDS_RECIPES)
            && (!ifheld_player_i32(cx, player, ItemId::OGRE_RECIPES.id())?)
        {
            say(
                cx,
                Some(player),
                None,
                &["Aha, here we go, \"Classic Ogre Recipes\"", "I'll just tear this page out then..."],
            )
            .await?;
            mes(cx, &["You tear a page out of the book"])?;
            give(cx, Some(player), ItemId::OGRE_RECIPES.id(), 1)?;
        } else {
            player.message(cx, Some("There's lots of books about wizardry here"))?;
        }
        Ok(())
    }
    pub async fn free_makeover(cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &["Oh, it's you again", "I heard that you solved that mess with the ogre and the newt eyes."],
        )
        .await?;
        say(cx, Some(player), Some(npc), &["Yeah, he's enjoying a lot of fish eye tartare these days"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "That's nice.",
                "I've been studying the results of our last encounter though",
                "and I've figured out a few new skin pigments",
                "If you'd like to try something a bit more exotic next time",
            ],
        )
        .await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "So, are you happy with your looks?",
                "If not I can change them for free, one time",
                "as thanks for your help",
            ],
        )
        .await?;
        let opt: i32 =
            multi(cx, player, Some(npc), &["I'm happy with how I look thank you", "Yes change my looks please"])
                .await?;
        if opt == 1 {
            player.get_cache(cx)?.remove(cx, Some("ogre_makeover_voucher"))?;
            action_sender::send_appearance_screen(cx, Some(player))?;
        }
        Ok(())
    }
}
impl QuestInterface for PeelingTheOnion {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::PEELING_THE_ONION);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Peeling the Onion".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.peeling_the_onion.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("Well done you have completed the kresh quest"),
            )?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.peeling_the_onion.get().reward(cx)?;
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
            player.player_server_message(cx, MessageType::QUEST, Some("You now have access to new skin colours!"))?;
            player.get_cache(cx)?.store(cx, Some("ogre_makeover_voucher"), true)?;
            player.player_server_message(
                cx,
                MessageType::QUEST,
                Some("You can go back to the Make over mage for a free make over"),
            )?;
            player.get_cache(cx)?.store(cx, Some("sedridor_post_kresh_quest_dialogue"), true)?;
            if player.get_cache(cx)?.has_key(cx, Some("talkedToSedridorAsOgre"))? {
                player.get_cache(cx)?.remove(cx, Some("talkedToSedridorAsOgre"))?;
            }
            Ok(())
        })
    }
}
