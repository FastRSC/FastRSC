// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/npcs/LegendsQuestGujuo.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::event::single_event::SingleEvent;
use fastrsc_content_api::api::event::single_event::SingleEventHooks;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::mes_npc_strs;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::npc_walk_from_player;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LegendsQuestGujuo {
    me: Weak<LegendsQuestGujuo>,
}
impl LegendsQuestGujuo {
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestGujuo>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestGujuo { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestGujuo> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn gujuo_dialogue(&self, cx: &Cx, player: Player, n: Option<Npc>, c_id: i32) -> Result<()> {
        if nn(&n)?.get_id(cx)? == NpcId::GUJUO.id() {
            if c_id == (-1) {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? {
                    1 => {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "Grettings Bwana...",
                                "Why do you make such strange sounds and disturb the peace of the jungle?",
                            ],
                        )
                        .await?;
                        let menu: i32 = multi(
                            cx,
                            player,
                            n,
                            &["I was hoping to attract the attention of a native.", "Sorry, it was a mistake?"],
                        )
                        .await?;
                        if menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Well, it had the desired effect...",
                                    "I am Gujuo, proud member of the Kharazi tribe.",
                                    "What did you want to talk about Bwana ?",
                                ],
                            )
                            .await?;
                            let opt4: i32 = multi(
                                cx,
                                player,
                                n,
                                &["I want to develop friendly relations with your people.", "Sorry, it was a mistake?"],
                            )
                            .await?;
                            if opt4 == 0 {
                                Box::pin(self.gujuo_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Gujuo::I_WANT_TO_DEVELOP_FRIENDLY_RELATIONS,
                                ))
                                .await?;
                            } else if opt4 == 1 {
                                Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::SORRY_IT_WAS_A_MISTAKE)).await?;
                            }
                        } else if menu == 1 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::SORRY_IT_WAS_A_MISTAKE)).await?;
                        }
                    }
                    2 => {
                        // DISCOVER CAVES
                        npcsay(cx, Some(player), n, &["How goes your quest to release Ungadulu Bwana?"]).await?;
                        let menu_cave: i32 = multi(
                            cx,
                            player,
                            n,
                            &["I've found the caves, but I don't know what to do.", "Ok thanks for your help."],
                        )
                        .await?;
                        if menu_cave == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Search the caves and try to talk to Ungadulu, there may be some",
                                    "clues to be had by searching all the items in the cave...",
                                ],
                            )
                            .await?;
                            self.gujuo_bye(cx, Some(player), n).await?;
                        } else if menu_cave == 1 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                        }
                    }
                    3 => {
                        if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GOLDEN_BOWL.id(), Some(false))?
                            || player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::GOLDEN_BOWL_WITH_PURE_WATER.id(),
                                Some(false),
                            )?)
                            || player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::GOLDEN_BOWL_WITH_PLAIN_WATER.id(),
                                Some(false),
                            )?
                        {
                            // GOLDEN BOWL
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Greetings Bwana.",
                                    "Ah I see you have the golden bowl !",
                                    "Would like me to show you how to bless it?",
                                ],
                            )
                            .await?;
                            let bowl: i32 = multi_player_strs(
                                cx,
                                player,
                                &[
                                    "Yes, I'd like you to bless my gold bowl.",
                                    "No thanks, I need help with something else.",
                                ],
                            )
                            .await?;
                            if bowl == 0 {
                                Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::BLESS_THE_BOWL)).await?;
                            } else if bowl == 1 {
                                Box::pin(self.gujuo_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Gujuo::HOW_GOES_YOUR_QUEST_TO_RELEASE_UNGADULU,
                                ))
                                .await?;
                            }
                        } else if (player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::BLESSED_GOLDEN_BOWL.id(),
                            Some(false),
                        )? || player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id(),
                            Some(false),
                        )?) || player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::BLESSED_GOLDEN_BOWL_WITH_PLAIN_WATER.id(),
                            Some(false),
                        )? {
                            npcsay(cx, Some(player), n, &["How goes your quest to release Ungadulu Bwana?"]).await?;
                            let releaseopt: i32 = multi(
                                cx,
                                player,
                                n,
                                &[
                                    "Ungadulu looks strange.",
                                    "I need to douse some flames with pure water.",
                                    "I'm not sure what to do?",
                                    "Can you help me?",
                                ],
                            )
                            .await?;
                            if releaseopt == 0 {
                                Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::UNGADULU_LOOKS_STRANGE)).await?;
                            } else if releaseopt == 1 {
                                Box::pin(self.gujuo_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Gujuo::I_NEED_TO_DOUSE_SOME_FLAMES_WITH_PURE_WATER,
                                ))
                                .await?;
                            } else if releaseopt == 2 {
                                Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::IM_NOT_SURE_WHAT_TO_DO)).await?;
                            } else if releaseopt == 3 {
                                Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::CAN_YOU_HELP_ME)).await?;
                            }
                        } else {
                            Box::pin(self.gujuo_dialogue(
                                cx,
                                player,
                                n,
                                Gujuo::HOW_GOES_YOUR_QUEST_TO_RELEASE_UNGADULU,
                            ))
                            .await?;
                        }
                    }
                    4 => {
                        npcsay(cx, Some(player), n, &["How goes your Quest to release Ungadulu?"]).await?;
                        let opt16: i32 = multi(
                            cx,
                            player,
                            n,
                            &[
                                "Ungadulu is free, he was possesed by a demon and I killed it.",
                                "I have the Yommi tree seeds.",
                                "What do I do now?",
                            ],
                        )
                        .await?;
                        if opt16 == 0 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::UNGADULU_IS_FREE)).await?;
                        } else if opt16 == 1 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::I_HAVE_THE_YOMMI_TREE_SEEDS)).await?;
                        } else if opt16 == 2 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHAT_DO_I_DO_NOW)).await?;
                        }
                    }
                    5 => {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "Congratulations on releasing Ungadulu! My people are very pleased...",
                                "How goes the growing of the Yommi tree?",
                            ],
                        )
                        .await?;
                        let new_menu1: i32 = multi(
                            cx,
                            player,
                            n,
                            &[
                                "I have germinated the Yommi tree seeds.",
                                "Where is the fertile soil.",
                                "Ok thanks for your help.",
                            ],
                        )
                        .await?;
                        if new_menu1 == 0 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::I_HAVE_GERMINATED_THE_YOMMI_TREE_SEEDS))
                                .await?;
                        } else if new_menu1 == 1 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHERE_IS_THE_FETILE_SOIL)).await?;
                        } else if new_menu1 == 2 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                        }
                    }
                    6 => {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "I have visited Ungadulu in the caves, he is hard at work studying.",
                                "He looks well!",
                                "Have you grown the Yommi tree yet?",
                            ],
                        )
                        .await?;
                        let opt20: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            n,
                            false,
                            &["The water pool has dried up and I need more water.", "The Yommi tree died"],
                        )
                        .await?;
                        //do not send over
                        if opt20 == 0 {
                            say(cx, Some(player), n, &["The water pool has dried up and I need more pure water."])
                                .await?;
                            Box::pin(self.gujuo_dialogue(
                                cx,
                                player,
                                n,
                                Gujuo::THE_WATER_POOL_HAS_DRIED_UP_AND_I_NEED_MORE_WATER,
                            ))
                            .await?;
                        } else if opt20 == 1 {
                            say(cx, Some(player), n, &["The Yommi tree died"]).await?;
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::THE_YOMMI_TREE_DIED)).await?;
                        }
                    }
                    7 => {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "I have visited Ungadulu in the caves, he is hard at work studying..",
                                "He looks well!",
                                "How is your quest Bwana ?",
                            ],
                        )
                        .await?;
                        // TODO: verify if is the deepest part of or just by going down the rope
                        if player.get_cache(cx)?.has_key(cx, Some("cavernous_opening"))? {
                            let opt25a: i32 = multi(
                                cx,
                                player,
                                n,
                                &[
                                    "I have found a way into the caves !",
                                    "Where is the source of the spring of pure water ?",
                                    "I searched the catacombs thoroughly but found nothing else.",
                                    "If I went in search of the source, could you help me?",
                                    "Ok thanks for your help.",
                                ],
                            )
                            .await?;
                            if opt25a == 0 {
                                Box::pin(self.gujuo_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Gujuo::WHERE_CAN_I_GET_MORE_WATER_FOR_THE_YOMMI_TREE,
                                ))
                                .await?;
                            } else if opt25a == 1 {
                                Box::pin(self.gujuo_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER2,
                                ))
                                .await?;
                            } else if opt25a == 2 {
                                Box::pin(self.gujuo_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Gujuo::I_SEARCHED_THE_CATACOMBS_THOROUGHLY_BUT_FOUND_NADA_NIET,
                                ))
                                .await?;
                            } else if opt25a == 3 {
                                Box::pin(self.gujuo_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Gujuo::IF_I_WENT_IN_SEARCH_OF_THE_SOURCE_COULD_U_HELP_ME,
                                ))
                                .await?;
                            } else if opt25a == 4 {
                                Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                            }
                        } else {
                            let opt25: i32 = multi(
                                cx,
                                player,
                                n,
                                &[
                                    "Where can I get more water for the Yommi tree?",
                                    "Where is the source of the spring of pure water ?",
                                    "I searched the catacombs thoroughly but found nothing else.",
                                    "If I went in search of the source, could you help me?",
                                    "Ok thanks for your help.",
                                ],
                            )
                            .await?;
                            if opt25 == 0 {
                                Box::pin(self.gujuo_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Gujuo::WHERE_CAN_I_GET_MORE_WATER_FOR_THE_YOMMI_TREE,
                                ))
                                .await?;
                            } else if opt25 == 1 {
                                Box::pin(self.gujuo_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER2,
                                ))
                                .await?;
                            } else if opt25 == 2 {
                                Box::pin(self.gujuo_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Gujuo::I_SEARCHED_THE_CATACOMBS_THOROUGHLY_BUT_FOUND_NADA_NIET,
                                ))
                                .await?;
                            } else if opt25 == 3 {
                                Box::pin(self.gujuo_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Gujuo::IF_I_WENT_IN_SEARCH_OF_THE_SOURCE_COULD_U_HELP_ME,
                                ))
                                .await?;
                            } else if opt25 == 4 {
                                Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                            }
                        }
                    }
                    8 | 9 => {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "Hello Bwana, I am very pleased to see you again.",
                                "Things seem much happier now in the Kharazi Jungle.",
                                "I suspect that it is down to your good doings !",
                            ],
                        )
                        .await?;
                        let a_menu: i32 = multi(
                            cx,
                            player,
                            n,
                            &[
                                "I found the source of the spring and I got the water.",
                                "I killed the demon again.",
                                "How do I make the totem pole?",
                                "Ok thanks for your help.",
                            ],
                        )
                        .await?;
                        if a_menu == 0 {
                            Box::pin(self.gujuo_dialogue(
                                cx,
                                player,
                                n,
                                Gujuo::I_FOUND_THE_SOURCE_OF_THE_SPRING_AND_I_GOT_THE_WATER,
                            ))
                            .await?;
                        } else if a_menu == 1 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::I_KILLED_THE_DEMON_AGAIN)).await?;
                        } else if a_menu == 2 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::HOW_DO_I_MAKE_THE_TOTEM_POLE)).await?;
                        } else if a_menu == 3 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                        }
                    }
                    10 | 11 | -1 => {
                        if (!player.get_cache(cx)?.has_key(cx, Some("rewarded_totem"))?)
                            && (player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)?
                                >= 10)
                        {
                            nn(&n)?.reset_path(cx)?;
                            delay_none(cx).await?;
                            npc_walk_from_player(cx, player, n)?;
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Greetins Bwana,",
                                    "We witnessed your fight with the Demon from some distance away.",
                                    "My people are so pleased with your heroic efforts.",
                                    "Your strength and ability as a warrior are Legendary.",
                                ],
                            )
                            .await?;
                            mes_npc_strs(cx, n, &["Gujuo offers you an awe inspiring jungle crafted Totem Pole."])?;
                            delay(cx, 2).await?;
                            give(cx, Some(player), ItemId::GILDED_TOTEM_POLE.id(), 1)?;
                            player.get_cache(cx)?.store(cx, Some("rewarded_totem"), true)?;
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Please accept this as a token of our appreciation.",
                                    "Please, now consider yourself a friend of my people.",
                                    "And visit us anytime.",
                                ],
                            )
                            .await?;
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::GERMINATED_YOMMI_TREE_SEED.id(),
                                Some(false),
                            )? {
                                let _ = player.get_carried_items(cx)?.remove(
                                    cx,
                                    Some(Item::new_i32_i32(
                                        cx,
                                        ItemId::GERMINATED_YOMMI_TREE_SEED.id(),
                                        player
                                            .get_carried_items(cx)?
                                            .get_inventory(cx)?
                                            .count_id_i32(cx, ItemId::GERMINATED_YOMMI_TREE_SEED.id())?,
                                    )?),
                                )?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    n,
                                    &[
                                        "I'll take those Germinated Yommi tree seeds to Ungadulu,",
                                        "I'm sure he'll apreciate them.",
                                    ],
                                )
                                .await?;
                            }
                            self.gujuo_bye(cx, Some(player), n).await?;
                            return Ok(());
                        }
                        npcsay(cx, Some(player), n, &["Good day Bwana."]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[if nn(&data_conversions::get_random(cx)?)?.next_boolean(cx)? {
                                Some("The Kharazi jungle is especially beautifull today isn't it?".to_string())
                            } else {
                                Some("The jungle is especially beatifull today isn't it?".to_string())
                            }],
                        )
                        .await?;
                        npcsay(cx, Some(player), n, &["My village people pass on their thanks to you."]).await?;
                        let mut menu_opts: Arr<Option<String>>;
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::GILDED_TOTEM_POLE.id(),
                            Some(false),
                        )? || (player
                            .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)?
                            == (-1))
                        {
                            menu_opts = arr![
                                Some("Do you have any news?".to_string()),
                                Some("Where are all your people.".to_string()),
                                Some("Ok thanks for your help.".to_string()),
                            ];
                        } else {
                            menu_opts = arr![
                                Some("Do you have any news?".to_string()),
                                Some("Where are all your people.".to_string()),
                                Some("I've lost the tribal gift you gave me.".to_string()),
                                Some("Ok thanks for your help.".to_string()),
                            ];
                        }
                        let last: i32 = multi(cx, player, n, &menu_opts.to_vec()).await?;
                        if last == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Just that everything is fine in the jungle with us.",
                                    "And that we are gratefull to you for your help.",
                                ],
                            )
                            .await?;
                        } else if last == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "My people are all happy living in the jungle.",
                                    "They are still afraid of strangers and will not approach",
                                    "But they are around, none the less.",
                                    "Your story has been woven into the fabric of our society.",
                                    "And we all sing your many praises Bwana.",
                                ],
                            )
                            .await?;
                        } else if (last == 2) || (last == 3) {
                            if ((last == 2)
                                && (!player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::GILDED_TOTEM_POLE.id(),
                                    Some(false),
                                )?))
                                && (menu_opts.len() == 4)
                            {
                                npcsay(
                                    cx,
                                    Some(player),
                                    n,
                                    &[
                                        "Well, that wasn't very nice of you.",
                                        "It took us a long time to make that Totem pole.",
                                        "Luckily, I made another one at the same time.",
                                    ],
                                )
                                .await?;
                                player.message(cx, Some("Gujuo hands over another totem pole."))?;
                                give(cx, Some(player), ItemId::GILDED_TOTEM_POLE.id(), 1)?;
                            } else {
                                Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                            }
                        }
                    }
                    _ => {}
                }
            }
            match c_id {
                Gujuo::WHO_IS_VIYELDI => {
                    // TODO: check message times
                    mes_npc_strs(cx, n, &["Gujuo scratches his head for a moment."])?;
                    delay(cx, 2).await?;
                    npcsay(cx, Some(player), n, &["Well, I have heard that name before, perhaps from the eldars."])
                        .await?;
                    mes_npc_strs(cx, n, &["Gujuo suddenly has an inspiration."])?;
                    delay(cx, 2).await?;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Ah, yes, I think that is the name of the wizard who first",
                            "went in search of the source.",
                            "Be wary of him Bwana, he may try to trick you.",
                        ],
                    )
                    .await?;
                    let viymenu: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "I have found a way into the caves !",
                            "Do you know anything more about the caves?",
                            "Where is the source of the spring of pure water ?",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if viymenu == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::I_FOUND_WAY_INTO_CAVES)).await?;
                    } else if viymenu == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::DO_YOU_KNOW_MORE_ABOUT_CAVES)).await?;
                    } else if viymenu == 2 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER2,
                        ))
                        .await?;
                    } else if viymenu == 3 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::DO_YOU_KNOW_MORE_ABOUT_CAVES => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "I am sorry to say that I don't Bwana.",
                            "You will need to explore that area,",
                            "but use your wits, and you may be lucky.",
                        ],
                    )
                    .await?;
                    let submenu: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "I have found a way into the caves !",
                            "Who is Viyeldi?",
                            "Where is the source of the spring of pure water ?",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if submenu == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::I_FOUND_WAY_INTO_CAVES)).await?;
                    } else if submenu == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHO_IS_VIYELDI)).await?;
                    } else if submenu == 2 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER2,
                        ))
                        .await?;
                    } else if submenu == 3 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::I_FOUND_WAY_INTO_CAVES => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &["That's great Bwana, good luck with your quest...", "and take care!"],
                    )
                    .await?;
                    let aa_menu: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "Do you know anything more about the caves?",
                            "Who is Viyeldi?",
                            "Where is the source of the spring of pure water ?",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if aa_menu == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::DO_YOU_KNOW_MORE_ABOUT_CAVES)).await?;
                    } else if aa_menu == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHO_IS_VIYELDI)).await?;
                    } else if aa_menu == 2 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER2,
                        ))
                        .await?;
                    } else if aa_menu == 3 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::I_FOUND_THE_SOURCE_OF_THE_SPRING_AND_I_GOT_THE_WATER => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Great Bwana, you are truly a brave warrior.",
                            "Now you can try to grow the Yommi tree in earnest and make the totem pole.",
                        ],
                    )
                    .await?;
                    let b_menu: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "I found the source of the spring and I got the water.",
                            "I killed the demon again.",
                            "How do I make the totem pole?",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if b_menu == 0 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::I_FOUND_THE_SOURCE_OF_THE_SPRING_AND_I_GOT_THE_WATER,
                        ))
                        .await?;
                    } else if b_menu == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::I_KILLED_THE_DEMON_AGAIN)).await?;
                    } else if b_menu == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::HOW_DO_I_MAKE_THE_TOTEM_POLE)).await?;
                    } else if b_menu == 3 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::I_KILLED_THE_DEMON_AGAIN => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "You are indeed very brave Bwana,",
                            "We have  noticed a difference in the Kharazi jungle,",
                            "The tree's seem to sing again.",
                            "And we have you to thank for it.",
                        ],
                    )
                    .await?;
                    let c_menu: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "I found the source of the spring and I got the water.",
                            "I killed the demon again.",
                            "How do I make the totem pole?",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if c_menu == 0 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::I_FOUND_THE_SOURCE_OF_THE_SPRING_AND_I_GOT_THE_WATER,
                        ))
                        .await?;
                    } else if c_menu == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::I_KILLED_THE_DEMON_AGAIN)).await?;
                    } else if c_menu == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::HOW_DO_I_MAKE_THE_TOTEM_POLE)).await?;
                    } else if c_menu == 3 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::HOW_DO_I_MAKE_THE_TOTEM_POLE => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "You will need to grow the Yommi tree to full height.",
                            "And then, before it rots. you must chop it down.",
                            "Once you have felled the tree, you need to trim the branches.",
                            "And finally, you need to craft the totem pole out of the trunk.",
                            "You'll need a very sharp, very tough axe to do all this.",
                            "But once you have completed the totem pole.",
                            "You will need to use it to replace a totem pole that already exists.",
                            "As they're all placed on sacred areas to my people.",
                        ],
                    )
                    .await?;
                    let a_menu: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "I found the source of the spring and I got the water.",
                            "I killed the demon again.",
                            "How do I make the totem pole?",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if a_menu == 0 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::I_FOUND_THE_SOURCE_OF_THE_SPRING_AND_I_GOT_THE_WATER,
                        ))
                        .await?;
                    } else if a_menu == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::I_KILLED_THE_DEMON_AGAIN)).await?;
                    } else if a_menu == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::HOW_DO_I_MAKE_THE_TOTEM_POLE)).await?;
                    } else if a_menu == 3 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::WILL_I_NEED_THIS_POTION_I_FEEL_BRAVE_AS_I_AM => {
                    npcsay(cx, Some(player), n, &["I would urge you to take it, Bwana, "]).await?;
                    if player.get_cache(cx)?.has_key(cx, Some("gujuo_potion"))? {
                        npcsay(cx, Some(player), n, &["I have heard that the caves are protected by supernatural "])
                            .await?;
                    } else {
                        npcsay(cx, Some(player), n, &["I have heard that the caves are protected by a supernatural "])
                            .await?;
                    }
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "fear that renders even the bravest man to a trembling wreck.",
                            "You will need all your wits about you when dealing with",
                            "the terrors that exist down there. ",
                        ],
                    )
                    .await?;
                    if !player.get_cache(cx)?.has_key(cx, Some("gujuo_potion"))? {
                        player.get_cache(cx)?.store(cx, Some("gujuo_potion"), true)?;
                    }
                    let opt33: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "Where can I find Snake weed?",
                            "Where is the source of the spring of pure water ?",
                            "Where can I find ardrigal.",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if opt33 == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHERE_CAN_I_FIND_SNAKE_WEED)).await?;
                    } else if opt33 == 1 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER2,
                        ))
                        .await?;
                    } else if opt33 == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHERE_CAN_I_FIND_ARDRIGAL)).await?;
                    } else if opt33 == 3 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::WHERE_CAN_I_FIND_ARDRIGAL => {
                    let mut opt32: i32 = 0;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Ardrigal is often found growing near to large groups of palms.",
                            "Such a collection exists in the North. If you head east out of",
                            "Tai Bwo Wannai village you should come across them.",
                            "The herb grows in the shade of the palm so check carefully.",
                        ],
                    )
                    .await?;
                    if player.get_cache(cx)?.has_key(cx, Some("gujuo_potion"))? {
                        opt32 = multi(
                            cx,
                            player,
                            n,
                            &[
                                "Where can I find Snake weed ?",
                                "Where is the source of the spring of pure water ?",
                                "If I went, could you help me ?",
                                "Will I need this potion? I feel brave enough as I am.",
                                "Ok thanks for your help.",
                            ],
                        )
                        .await?;
                        if opt32 == 0 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHERE_CAN_I_FIND_SNAKE_WEED)).await?;
                        } else if opt32 == 1 {
                            Box::pin(self.gujuo_dialogue(
                                cx,
                                player,
                                n,
                                Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER2,
                            ))
                            .await?;
                        } else if opt32 == 2 {
                            Box::pin(self.gujuo_dialogue(
                                cx,
                                player,
                                n,
                                Gujuo::IF_I_WENT_IN_SEARCH_OF_THE_SOURCE_COULD_U_HELP_ME,
                            ))
                            .await?;
                        } else if opt32 == 3 {
                            Box::pin(self.gujuo_dialogue(
                                cx,
                                player,
                                n,
                                Gujuo::WILL_I_NEED_THIS_POTION_I_FEEL_BRAVE_AS_I_AM,
                            ))
                            .await?;
                        } else if opt32 == 4 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                        }
                    } else {
                        opt32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            n,
                            false,
                            &[
                                "Where is the source of the spring of pure water ?",
                                "Where can I find Snake weed?",
                                "If I went in search of the source, could you help me?",
                                "Ok thanks for your help.",
                            ],
                        )
                        .await?;
                        //do not send over
                        if opt32 == 0 {
                            say(cx, Some(player), n, &["Where is the source of the spring of pure water ?"]).await?;
                            Box::pin(self.gujuo_dialogue(
                                cx,
                                player,
                                n,
                                Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER2,
                            ))
                            .await?;
                        } else if opt32 == 1 {
                            say(cx, Some(player), n, &["Where can I find Snake weed ?"]).await?;
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHERE_CAN_I_FIND_SNAKE_WEED)).await?;
                        } else if opt32 == 2 {
                            say(cx, Some(player), n, &["If I went in search of the source, could you help me?"])
                                .await?;
                            Box::pin(self.gujuo_dialogue(
                                cx,
                                player,
                                n,
                                Gujuo::IF_I_WENT_IN_SEARCH_OF_THE_SOURCE_COULD_U_HELP_ME,
                            ))
                            .await?;
                        } else if opt32 == 3 {
                            say(cx, Some(player), n, &["Ok thanks for your help."]).await?;
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                        }
                    }
                }
                Gujuo::WHERE_CAN_I_FIND_SNAKE_WEED => {
                    let mut opt31: i32 = 0;
                    if player.get_cache(cx)?.has_key(cx, Some("gujuo_potion"))? {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "Snake weed is usually found by swampy marshy areas.",
                                "It is not very common and it may be quite difficult to find.",
                                "There is some marsh to the south of Tai Bwo Wannai village,",
                                "The herb grows near Jungle Vines, so check all around very carefully.",
                            ],
                        )
                        .await?;
                        opt31 = multi(
                            cx,
                            player,
                            n,
                            &[
                                "Where can I find ardrigal.",
                                "Where is the source of the spring of pure water ?",
                                "If I went, could you help me ?",
                                "Will I need this potion? I feel brave enough as I am.",
                                "Ok thanks for your help.",
                            ],
                        )
                        .await?;
                        if opt31 == 0 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHERE_CAN_I_FIND_ARDRIGAL)).await?;
                        } else if opt31 == 1 {
                            Box::pin(self.gujuo_dialogue(
                                cx,
                                player,
                                n,
                                Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER2,
                            ))
                            .await?;
                        } else if opt31 == 2 {
                            Box::pin(self.gujuo_dialogue(
                                cx,
                                player,
                                n,
                                Gujuo::IF_I_WENT_IN_SEARCH_OF_THE_SOURCE_COULD_U_HELP_ME,
                            ))
                            .await?;
                        } else if opt31 == 3 {
                            Box::pin(self.gujuo_dialogue(
                                cx,
                                player,
                                n,
                                Gujuo::WILL_I_NEED_THIS_POTION_I_FEEL_BRAVE_AS_I_AM,
                            ))
                            .await?;
                        } else if opt31 == 4 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                        }
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "Snake weed is usually found in swampy marshy areas.",
                                "It is not very common and it may be quite difficult to find.",
                                "There is some marsh to the South of Tai Bwo Wannai village.",
                                "Near to where the river becomes the sea.",
                                "The herb grows near Jungle Vines, so check all around very carefully.",
                            ],
                        )
                        .await?;
                        opt31 = multi(
                            cx,
                            player,
                            n,
                            &[
                                "Where is the source of the spring of pure water ?",
                                "Where can I find ardrigal.",
                                "If I went in search of the source, could you help me?",
                                "Ok thanks for your help.",
                            ],
                        )
                        .await?;
                        if opt31 == 0 {
                            Box::pin(self.gujuo_dialogue(
                                cx,
                                player,
                                n,
                                Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER2,
                            ))
                            .await?;
                        } else if opt31 == 1 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHERE_CAN_I_FIND_ARDRIGAL)).await?;
                        } else if opt31 == 2 {
                            Box::pin(self.gujuo_dialogue(
                                cx,
                                player,
                                n,
                                Gujuo::IF_I_WENT_IN_SEARCH_OF_THE_SOURCE_COULD_U_HELP_ME,
                            ))
                            .await?;
                        } else if opt31 == 3 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                        }
                    }
                }
                Gujuo::I_SEARCHED_THE_CATACOMBS_THOROUGHLY_BUT_FOUND_NADA_NIET => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Perhaps the location has been hidden or buried under a rubble?",
                            "These stories were told to me as a child by the village elders.",
                            "They were probably meant to frighten us away from the caves.",
                            "It could all just be a myth !",
                            "You should perhaps talk to Ungadulu, he may know something ?",
                            "Perhaps there is another way to get to the source of the stream?",
                            "But I am not sure where it is...",
                        ],
                    )
                    .await?;
                    let options: List<String> = List::new();
                    options.add("Where is the source of the spring of pure water ?".to_string());
                    if player.get_cache(cx)?.has_key(cx, Some("gujuo_potion"))? {
                        options.add("If I went in search of the source, could you help me?".to_string());
                    } else {
                        options.add("If I went, could you help me?".to_string());
                    }
                    options.add("Ok thanks for your help.".to_string());
                    let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
                    let opt30: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        n,
                        false,
                        &options.to_array_into(&final_options).to_vec(),
                    )
                    .await?; //do not send over
                    if opt30 == 0 {
                        say(cx, Some(player), n, &["Where is the source of the spring of pure water ?"]).await?;
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER2,
                        ))
                        .await?;
                    } else if opt30 == 1 {
                        say(cx, Some(player), n, &["If I went, could you help me?"]).await?;
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::IF_I_WENT_IN_SEARCH_OF_THE_SOURCE_COULD_U_HELP_ME,
                        ))
                        .await?;
                    } else if opt30 == 2 {
                        say(cx, Some(player), n, &["Ok thanks for your help."]).await?;
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::IF_I_WENT_IN_SEARCH_OF_THE_SOURCE_COULD_U_HELP_ME => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Well, if you are sure you want to go.",
                            "I will assist as much as I can.",
                            "You will need the bravery of the Jungle lion,",
                            "if you are to go into that forbidden place.",
                            "I can give you the recipe for a potion to help with that.",
                        ],
                    )
                    .await?;
                    if player.get_cache(cx)?.has_key(cx, Some("gujuo_potion"))? {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "You will need to find two herbs, Snake weed and ardrigal.",
                                "Add them both to a vial of water,",
                                "and you will walk with the bravery of the lion.",
                            ],
                        )
                        .await?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "You will need to find two herbs, Snake weed and Ardrigal.",
                                "Add them both to a vial of water,",
                                "and you will walk with the bravery of the Kharazi lion.",
                            ],
                        )
                        .await?;
                    }
                    let opt29: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        n,
                        false,
                        &[
                            "Where can I find Snake weed?",
                            "Where is the source of the spring of pure water ?",
                            "Where can I find ardrigal.",
                            "Will I need this potion? I feel brave enough as I am.",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    //do not send over
                    if opt29 == 0 {
                        say(cx, Some(player), n, &["Where can I find Snake weed ?"]).await?;
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHERE_CAN_I_FIND_SNAKE_WEED)).await?;
                    } else if opt29 == 1 {
                        say(cx, Some(player), n, &["Where is the source of the spring of pure water ?"]).await?;
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER2,
                        ))
                        .await?;
                    } else if opt29 == 2 {
                        say(cx, Some(player), n, &["Where can I find ardrigal."]).await?;
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHERE_CAN_I_FIND_ARDRIGAL)).await?;
                    } else if opt29 == 3 {
                        say(cx, Some(player), n, &["Will I need this potion? I feel brave enough as I am."]).await?;
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::WILL_I_NEED_THIS_POTION_I_FEEL_BRAVE_AS_I_AM,
                        ))
                        .await?;
                    } else if opt29 == 4 {
                        say(cx, Some(player), n, &["Ok thanks for your help."]).await?;
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::OK_I_WONT_GO => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "I understand Bwana,",
                            "It would be a waste of a perfectly good life.",
                            "We will try to defeat the evil spirits in other ways ?",
                            "But I am not sure how we will do that.",
                        ],
                    )
                    .await?;
                    let opt_not_go: i32 =
                        multi(cx, player, n, &["If I went, could you help me?", "Ok thanks for your help."]).await?;
                    if opt_not_go == 0 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::IF_I_WENT_IN_SEARCH_OF_THE_SOURCE_COULD_U_HELP_ME,
                        ))
                        .await?;
                    } else if opt_not_go == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::WHERE_CAN_I_GET_MORE_WATER_FOR_THE_YOMMI_TREE => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "If the pool of sacred water has dried up,",
                            "there may be a way to get to the source of the spring.",
                            "But it is said to be very, very dangerous.",
                        ],
                    )
                    .await?;
                    let opt27: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "Where is the source of the spring of pure water ?",
                            "If I went in search of the source, could you help me?",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if opt27 == 0 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER2,
                        ))
                        .await?;
                    } else if opt27 == 1 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::IF_I_WENT_IN_SEARCH_OF_THE_SOURCE_COULD_U_HELP_ME,
                        ))
                        .await?;
                    } else if opt27 == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::THE_WATER_POOL_HAS_DRIED_UP_AND_I_NEED_MORE_WATER => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "This is indeed a bad omen Bwana, that pool is sacred to us...",
                            "I have seen it and it is full of filth, it is not natural...",
                            "I suspect that some evil is at work here.",
                        ],
                    )
                    .await?;
                    let opt24: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "Does the Yommi tree have to have pure water?",
                            "Where is the source of the spring of pure water ?",
                        ],
                    )
                    .await?;
                    if opt24 == 0 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::DOES_THE_YOMMI_TREE_HAVE_TO_HAVE_PURE_WATER,
                        ))
                        .await?;
                    } else if opt24 == 1 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER,
                        ))
                        .await?;
                    }
                }
                Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER => {
                    mes_npc_strs(cx, n, &["Gujuo looks very uncomfortable..."])?;
                    delay(cx, 2).await?;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "I am not sure...",
                            "But I have heard that deeper in the Catacombs where you found Ungadulu,",
                            "deep underground,",
                            "There is a terrible place guarded by the spirits of the undead.",
                            "Since they died trying to find the source of the stream,",
                            "They are cursed to guard it for all eternity.",
                            "The first to seek the source was said to be a high level sorcerer.",
                            "He created a powerfull spell in the caves,",
                            "Now, all those who venture near are overcome by a supernatural fear...",
                            "With all my heart Bwana, I would never go near such a place.",
                        ],
                    )
                    .await?;
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 6 {
                        player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST, 7)?;
                    }
                    let opt23: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "Ok, I won't go...",
                            "If I went, could you help me?",
                            "I searched the catacombs thoroughly but found nothing else..",
                        ],
                    )
                    .await?;
                    if opt23 == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_I_WONT_GO)).await?;
                    } else if opt23 == 1 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::IF_I_WENT_IN_SEARCH_OF_THE_SOURCE_COULD_U_HELP_ME,
                        ))
                        .await?;
                    } else if opt23 == 2 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::I_SEARCHED_THE_CATACOMBS_THOROUGHLY_BUT_FOUND_NADA_NIET,
                        ))
                        .await?;
                    }
                }
                Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER2 => {
                    mes_npc_strs(cx, n, &["Gujuo looks very uncomfortable..."])?;
                    delay(cx, 2).await?;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "I am not sure...",
                            "But I have heard that deeper in the Catacombs where you found Ungadulu,",
                            "deep underground,",
                            "There is a terrible place guarded by the spirits of the undead.",
                            "Since they died trying to find the source of the stream,",
                            "They are cursed to guard it for all eternity.",
                            "The first to seek the source was said to be a high level sorcerer.",
                            "He created a powerfull spell in the caves,",
                            "Now, all those who venture near are overcome by a supernatural fear...",
                            "With all my heart Bwana, I would never go near such a place.",
                        ],
                    )
                    .await?;
                    let opt26: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "If I went in search of the source, could you help me?",
                            "I searched the catacombs thoroughly but found nothing else..",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if opt26 == 0 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::IF_I_WENT_IN_SEARCH_OF_THE_SOURCE_COULD_U_HELP_ME,
                        ))
                        .await?;
                    } else if opt26 == 1 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::I_SEARCHED_THE_CATACOMBS_THOROUGHLY_BUT_FOUND_NADA_NIET,
                        ))
                        .await?;
                    } else if opt26 == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::DOES_THE_YOMMI_TREE_HAVE_TO_HAVE_PURE_WATER => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Yes, it is a magical tree and can only survive on the water ",
                            "from the sacred pool. This is indeed a tragedy...",
                        ],
                    )
                    .await?;
                    let opt22: i32 = multi(
                        cx,
                        player,
                        n,
                        &["Where is the source of the spring of pure water ?", "Ok thanks for your help."],
                    )
                    .await?;
                    if opt22 == 0 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER,
                        ))
                        .await?;
                    } else if opt22 == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::THE_YOMMI_TREE_DIED => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &["Well, it requires pure sacred water for it to grow.", "It is a very special tree..."],
                    )
                    .await?;
                    let opt21: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "The sacred water pool has dried up and I need more water.",
                            "Does the Yommi tree have to have pure water?",
                        ],
                    )
                    .await?;
                    if opt21 == 0 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::THE_WATER_POOL_HAS_DRIED_UP_AND_I_NEED_MORE_WATER,
                        ))
                        .await?;
                    } else if opt21 == 1 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::DOES_THE_YOMMI_TREE_HAVE_TO_HAVE_PURE_WATER,
                        ))
                        .await?;
                    }
                }
                Gujuo::I_HAVE_GERMINATED_THE_YOMMI_TREE_SEEDS => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Well done Bwana,",
                            "With the blessings of the gods we will soon have our Totem Pole.",
                            "Bwana, you now need to plant the seed in the fertile earth.",
                        ],
                    )
                    .await?;
                    let new_menu3: i32 =
                        multi(cx, player, n, &["Where is the fertile soil.", "Ok thanks for your help."]).await?;
                    if new_menu3 == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHERE_IS_THE_FETILE_SOIL)).await?;
                    } else if new_menu3 == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::WHERE_IS_THE_FETILE_SOIL => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "You should be able to find many places where the ",
                            "ground is fertile in the Kharazi Jungle.",
                            "Planting the Yommi tree seeds in fertile soil gives it a good ",
                            "chance to grow. My people are trying to grow the Yommi tree as well.",
                            "But so far we have not met with any success.",
                            "If you find a rotten tree or what looks like a rotten totem pole.",
                            "You'll need to remove it yourself to get to the fertile soil.",
                            "It will take a very sharp, robust axe to do it.",
                        ],
                    )
                    .await?;
                    let new_menu2: i32 =
                        multi(cx, player, n, &["I have germinated the Yommi tree seeds.", "Ok thanks for your help."])
                            .await?;
                    if new_menu2 == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::I_HAVE_GERMINATED_THE_YOMMI_TREE_SEEDS))
                            .await?;
                    } else if new_menu2 == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::UNGADULU_IS_FREE => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "You are indeed brave Bwana, a truly fearsome warrior to take on ",
                            "Such an enemy! Well Done!",
                        ],
                    )
                    .await?;
                    let opt19: i32 = multi(
                        cx,
                        player,
                        n,
                        &["I have the Yommi tree seeds.", "What do I do now?", "Ok thanks for your help."],
                    )
                    .await?;
                    if opt19 == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::I_HAVE_THE_YOMMI_TREE_SEEDS)).await?;
                    } else if opt19 == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHAT_DO_I_DO_NOW)).await?;
                    } else if opt19 == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::I_HAVE_THE_YOMMI_TREE_SEEDS => {
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::YOMMI_TREE_SEED.id(), Some(false))? {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "That's great Bwana. Now you just need to germinate ",
                                "the seeds and then plant them in some fertile soil.",
                                "I'm sure that Ungadulu has explained all this to you already.",
                            ],
                        )
                        .await?;
                        let opt18: i32 = multi(
                            cx,
                            player,
                            n,
                            &[
                                "Ungadulu is free, he was possesed by a demon and I killed it.",
                                "What do I do now?",
                                "Ok thanks for your help.",
                            ],
                        )
                        .await?;
                        if opt18 == 0 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::UNGADULU_IS_FREE)).await?;
                        } else if opt18 == 1 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHAT_DO_I_DO_NOW)).await?;
                        } else if opt18 == 2 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                        }
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "Hmmm, well I don't see them...",
                                "Why not go and see Ungadulu and see if you can get some more.",
                            ],
                        )
                        .await?;
                    }
                }
                Gujuo::WHAT_DO_I_DO_NOW => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "If you have the Yommi tree seeds, you will need to germinate them.",
                            "You need to place the seeds into pure water.",
                            "And they will begin to sprout tiny shoots...",
                            "You can then plant them in fertile soil.",
                        ],
                    )
                    .await?;
                    let opt17: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "Ungadulu is free, he was possesed by a demon and I killed it.",
                            "I have the Yommi tree seeds.",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if opt17 == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::UNGADULU_IS_FREE)).await?;
                    } else if opt17 == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::I_HAVE_THE_YOMMI_TREE_SEEDS)).await?;
                    } else if opt17 == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::SORRY_IT_WAS_A_MISTAKE => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Very good Bwana...however, it begs the question...",
                            "What are you doing in the Kharazi jungle",
                        ],
                    )
                    .await?;
                    let opt: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "I want to develop friendly relations with your people.",
                            "I'm lost, can you show me the way out?",
                        ],
                    )
                    .await?;
                    if opt == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::I_WANT_TO_DEVELOP_FRIENDLY_RELATIONS))
                            .await?;
                    } else if opt == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::IM_LOST)).await?;
                    }
                }
                Gujuo::IM_LOST => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Yes Bwana...",
                            "I can take you to the edge of the Kharazi jungle.",
                            "Would you like me to take you?",
                        ],
                    )
                    .await?;
                    let opt2: i32 = multi(cx, player, n, &["Yes Please...", "No thanks..."]).await?;
                    if opt2 == 0 {
                        npcsay(cx, Some(player), n, &["Follow me..."]).await?;
                        mes(cx, &["Gujuo takes you out of the jungle..."])?;
                        delay(cx, 2).await?;
                        player.teleport(cx, 397, 865)?;
                        if n.is_some() {
                            nn(&n)?.teleport(cx, 398, 865)?;
                            delay_none(cx).await?;
                            npcsay(cx, Some(player), n, &[""]).await?;
                        }
                        mes(cx, &["Gujuo disapears into the Kharazi jungle as swiftly as he appeared..."])?;
                        delay(cx, 3).await?;
                        if n.is_some() {
                            nn(&n)?.remove(cx)?;
                        }
                    } else if opt2 == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::NO_THANKS)).await?;
                    }
                }
                Gujuo::NO_THANKS => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &["As you wish...", "Again, Bwana, What is it that brings you to the Kharazi jungle?"],
                    )
                    .await?;
                    let opt3: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "I want to develop friendly relations with your people.",
                            "I'm lost, can you show me the way out?",
                        ],
                    )
                    .await?;
                    if opt3 == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::I_WANT_TO_DEVELOP_FRIENDLY_RELATIONS))
                            .await?;
                    } else if opt3 == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::IM_LOST)).await?;
                    }
                }
                Gujuo::I_WILL_RELEASE_UNGADULU => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "You make me very happy Bwana...",
                            "In the North western part of this Kharazi jungle area, near some great cliffs.",
                            "You will find three rocks that form a triangle shape.",
                            "They are flanked by the palm which also forms the divine geometry",
                            "You will find that they cover a small entrance...",
                            "That is where Ungadulu is being kept,",
                            "If you can free him, he will entrust to you some of the sacred Yommi tree seeds.",
                        ],
                    )
                    .await?;
                    if !player.get_cache(cx)?.has_key(cx, Some("legends_cavern"))? {
                        player.get_cache(cx)?.store(cx, Some("legends_cavern"), true)?;
                    }
                    self.gujuo_bye(cx, Some(player), n).await?;
                }
                Gujuo::I_WANT_TO_DEVELOP_FRIENDLY_RELATIONS => {
                    mes_npc_strs(cx, n, &["Gujuo smiles and shakes your hand warmly..."])?;
                    delay(cx, 2).await?;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Very good Bwana...this is indeed a very pleasant gesture.",
                            "However, my people are very distributed throughout the Kharazi jungle.",
                        ],
                    )
                    .await?;
                    let opt5: i32 = multi(
                        cx,
                        player,
                        n,
                        &["Can you get your people together ?", "I'm lost, can you show me the way out?"],
                    )
                    .await?;
                    if opt5 == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "All of my people normally congregate around a totem pole, ",
                                "But ours has been polluted by an evil spirit.",
                                "It has been transformed, ",
                                "and now our people are afraid to approach it...",
                                "We tried to drive the evil spirit out of the totem pole,",
                                "but it does not seem to work.",
                            ],
                        )
                        .await?;
                        let opt6: i32 = multi(
                            cx,
                            player,
                            n,
                            &["What can we do instead then?", "I'm lost, can you show me the way out?"],
                        )
                        .await?;
                        if opt6 == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "We could try to make a new totem pole.",
                                    "However, we need to make it from the trunk of the ",
                                    "sacred Yommi tree. ",
                                ],
                            )
                            .await?;
                            let opt7: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                n,
                                false,
                                &["How do we make the totem pole?", "I'm lost, can you show me the way out?"],
                            )
                            .await?;
                            //do not send over
                            if opt7 == 0 {
                                say(cx, Some(player), n, &["How do we make a totem pole?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    n,
                                    &[
                                        "First we need to plant a sacred Yommi tree..",
                                        "It is a magical tree of great power, however, our Shaman..",
                                        "Ungadulu is the only person with the seeds for this tree.",
                                    ],
                                )
                                .await?;
                                mes(cx, &["Gujuo's expression changes to sadness..."])?;
                                delay(cx, 2).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    n,
                                    &[
                                        "And I fear that it is impossible to get some seeds.",
                                        "He is being held against his will in some caves in ",
                                        "north western part of the Kharazi jungle.",
                                    ],
                                )
                                .await?;
                                let opt8: i32 = multi(
                                    cx,
                                    player,
                                    n,
                                    &["I will release Ungadulu...", "Oh well, sorry to hear about that ?"],
                                )
                                .await?;
                                if opt8 == 0 {
                                    Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::I_WILL_RELEASE_UNGADULU))
                                        .await?;
                                } else if opt8 == 1 {
                                    mes(cx, &["Gujuo's expression of sadness deepens..."])?;
                                    delay(cx, 2).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        n,
                                        &[
                                            "Yes Bwana, perhaps we will become friends sometime in the future...",
                                            "But not today...",
                                            "Ungadulu has problably lost his mind anyway... ",
                                            "it is most likely a lost cause...",
                                        ],
                                    )
                                    .await?;
                                    let opt9: i32 = multi(
                                        cx,
                                        player,
                                        n,
                                        &["I will release Ungadulu...", "Ok thanks for your help."],
                                    )
                                    .await?;
                                    if opt9 == 0 {
                                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::I_WILL_RELEASE_UNGADULU))
                                            .await?;
                                    } else if opt9 == 1 {
                                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP))
                                            .await?;
                                    }
                                }
                            } else if opt7 == 1 {
                                say(cx, Some(player), n, &["I'm lost, can you show me the way out?"]).await?;
                                Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::IM_LOST)).await?;
                            }
                        } else if opt6 == 1 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::IM_LOST)).await?;
                        }
                    } else if opt5 == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::IM_LOST)).await?;
                    }
                }
                Gujuo::OK_THANKS_FOR_YOUR_HELP => {
                    npcsay(cx, Some(player), n, &["You are more than welcome bwana..."]).await?;
                    self.gujuo_bye(cx, Some(player), n).await?;
                }
                Gujuo::UNGADULU_LOOKS_STRANGE => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Be wary Bwana.",
                            "There are many unknown spirits that reside in these dark areas.",
                            "You may be tricked by an unknown force...",
                        ],
                    )
                    .await?;
                    let new_menu: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "I need to douse some flames with pure water.",
                            "What kind of unknown forces...",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if new_menu == 0 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::I_NEED_TO_DOUSE_SOME_FLAMES_WITH_PURE_WATER,
                        ))
                        .await?;
                    } else if new_menu == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::UNKNOWN_FORCES)).await?;
                    } else if new_menu == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::UNGADULU_CALLED_ME_VACU => {
                    mes(cx, &["Gujuo shakes his head slightly in sadness."])?;
                    delay(cx, 2).await?;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "It seems that Ungadulu has started to lose his senses.",
                            "In our native and ancient history, ",
                            "the Vacu were the servants of the evil spirits from the underworld.",
                            "Originally they were priests who had summoned spirits of our ancestors,",
                            "but they were enslaved...along with the rest of the village.",
                            "But this is ancient history and is most likely a myth,",
                            "a story told to frighten poorly behaved children...",
                        ],
                    )
                    .await?;
                    let m: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "Ungadulu looks strange.",
                            "I need to douse some flames with pure water.",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if m == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::UNGADULU_LOOKS_STRANGE)).await?;
                    } else if m == 1 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::I_NEED_TO_DOUSE_SOME_FLAMES_WITH_PURE_WATER,
                        ))
                        .await?;
                    } else if m == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::UNKNOWN_FORCES => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Strange spirits that our forefathers summoned for visions.",
                            "They haunt the underworld and caves that exist in this area.",
                            "Take not anything as it might first appear.",
                        ],
                    )
                    .await?;
                    let check: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "I need to douse some flames with pure water.",
                            "How did they summon the spirits?",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if check == 0 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::I_NEED_TO_DOUSE_SOME_FLAMES_WITH_PURE_WATER,
                        ))
                        .await?;
                    } else if check == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "I am unlearned in such matters.",
                                "But I am told of sacred patterns that are scored on the ground",
                                "to bind the spirit and confine it...",
                                "But that is all I know.",
                            ],
                        )
                        .await?;
                        let next_menu: i32 = multi(
                            cx,
                            player,
                            n,
                            &[
                                "Ungadulu looks strange.",
                                "I need to douse some flames with pure water.",
                                "Ok thanks for your help.",
                            ],
                        )
                        .await?;
                        if next_menu == 0 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::UNGADULU_LOOKS_STRANGE)).await?;
                        } else if next_menu == 1 {
                            Box::pin(self.gujuo_dialogue(
                                cx,
                                player,
                                n,
                                Gujuo::I_NEED_TO_DOUSE_SOME_FLAMES_WITH_PURE_WATER,
                            ))
                            .await?;
                        } else if next_menu == 2 {
                            Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                        }
                    } else if check == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::I_NEED_TO_DOUSE_SOME_FLAMES_WITH_PURE_WATER => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "This sounds very strange Bwana...but maybe I can help.",
                            "There is a pool of water that is sacred to us...",
                            "It is located in the middle of the Kharazi jungle ",
                            "The water contains special properties but it can only",
                            "be contained in a blessed vessel made from metal of the sun.",
                            "The water is difficult to get to, ",
                            "but I am sure you will manage to claim some.",
                        ],
                    )
                    .await?;
                    let opt11: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "Metal of the sun, what is that?",
                            "Ungadulu looks strange.",
                            "What kind of a vessel?",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if opt11 == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::METAL_OF_SUN_WHAT_IS_THAT)).await?;
                    } else if opt11 == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::UNGADULU_LOOKS_STRANGE)).await?;
                    } else if opt11 == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHAT_KIND_OF_A_VESSEL)).await?;
                    } else if opt11 == 3 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::WHAT_KIND_OF_A_VESSEL => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &["A vessel made of sun metal, but it can be of any shape.", "However, it must be blessed."],
                    )
                    .await?;
                    if !player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::ROUGH_SKETCH_OF_A_BOWL.id(),
                        Some(false),
                    )? {
                        mes(cx, &["Gujuo takes out a small scroll and some charcoal and draws a rough sketch."])?;
                        delay(cx, 2).await?;
                        mes(cx, &["When he has finished, he gives the sketch to you."])?;
                        delay(cx, 2).await?;
                        give(cx, Some(player), ItemId::ROUGH_SKETCH_OF_A_BOWL.id(), 1)?;
                        npcsay(cx, Some(player), n, &["Here, have this as an example...I pray that it will help you."])
                            .await?;
                    } else {
                        npcsay(cx, Some(player), n, &["Similar to the picture I have already given you."]).await?;
                    }
                    let opt12: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "Ungadulu looks strange.",
                            "I need to douse some flames with pure water.",
                            "How do I bless the bowl.",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if opt12 == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::UNGADULU_LOOKS_STRANGE)).await?;
                    } else if opt12 == 1 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::I_NEED_TO_DOUSE_SOME_FLAMES_WITH_PURE_WATER,
                        ))
                        .await?;
                    } else if opt12 == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::HOW_DO_I_BLESS_THE_BOWL)).await?;
                    } else if opt12 == 3 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::METAL_OF_SUN_WHAT_IS_THAT => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "It is a bright and precious metal that is very rare.",
                            "It is the same glorious colour as the sun and it never loses",
                            "it's wonderous lustre...",
                            "A blessed vessel made of this metal protects the purity of the water.",
                        ],
                    )
                    .await?;
                    let opt13: i32 = multi(
                        cx,
                        player,
                        n,
                        &["Where can I find this metal?", "What kind of a vessel?", "Ok thanks for your help."],
                    )
                    .await?;
                    if opt13 == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHERE_CAN_I_FIND_THIS_METAL)).await?;
                    } else if opt13 == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHAT_KIND_OF_A_VESSEL)).await?;
                    } else if opt13 == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::HOW_DO_I_BLESS_THE_BOWL => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "When you have made a bowl, bring it to me and I will help.",
                            "But you need to ensure that you are devout and have faith.",
                            "Your ability in prayer will be thoroughly tested.",
                        ],
                    )
                    .await?;
                    let opt14: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "Ungadulu looks strange.",
                            "I need to douse some flames with pure water.",
                            "What kind of a vessel?",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if opt14 == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::UNGADULU_LOOKS_STRANGE)).await?;
                    } else if opt14 == 1 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::I_NEED_TO_DOUSE_SOME_FLAMES_WITH_PURE_WATER,
                        ))
                        .await?;
                    } else if opt14 == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHAT_KIND_OF_A_VESSEL)).await?;
                    } else if opt14 == 3 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::WHERE_CAN_I_FIND_THIS_METAL => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "It is found in some rocks and must be extracted.",
                            "It has a magical ability over some men and women, it can posess them.",
                            "They fall within it's power and seek to gain more and more of this",
                            "precious metal for themselves.",
                            "A blessed vessel made of this metal protects the purity of the water.",
                        ],
                    )
                    .await?;
                    let opt15: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "Metal of the sun, what is that?",
                            "Ungadulu looks strange.",
                            "What kind of a vessel?",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if opt15 == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::METAL_OF_SUN_WHAT_IS_THAT)).await?;
                    } else if opt15 == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::UNGADULU_LOOKS_STRANGE)).await?;
                    } else if opt15 == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::WHAT_KIND_OF_A_VESSEL)).await?;
                    } else if opt15 == 3 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::HOW_GOES_YOUR_QUEST_TO_RELEASE_UNGADULU => {
                    npcsay(cx, Some(player), n, &["How goes your quest to release Ungadulu Bwana?"]).await?;
                    let opt10: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "Ungadulu looks strange.",
                            "I need to douse some flames with pure water.",
                            "Ungadulu called me 'Vacu', what does that mean?",
                            "Ok thanks for your help.",
                        ],
                    )
                    .await?;
                    if opt10 == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::UNGADULU_LOOKS_STRANGE)).await?;
                    } else if opt10 == 1 {
                        Box::pin(self.gujuo_dialogue(
                            cx,
                            player,
                            n,
                            Gujuo::I_NEED_TO_DOUSE_SOME_FLAMES_WITH_PURE_WATER,
                        ))
                        .await?;
                    } else if opt10 == 2 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::UNGADULU_CALLED_ME_VACU)).await?;
                    } else if opt10 == 3 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::CAN_YOU_HELP_ME => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "I am sorry Bwana, but I have no experience of these things.",
                            "I am sure that I would get in your way...",
                        ],
                    )
                    .await?;
                    let helpopts: i32 =
                        multi(cx, player, n, &["I'm not sure what to do?", "Ok thanks for your help."]).await?;
                    if helpopts == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::IM_NOT_SURE_WHAT_TO_DO)).await?;
                    } else if helpopts == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::IM_NOT_SURE_WHAT_TO_DO => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Don't you need to take some pure water down to the caves?",
                            "If you haven't got the water yet, try getting some from the pool.",
                        ],
                    )
                    .await?;
                    let sureopts: i32 = multi(cx, player, n, &["Can you help me?", "Ok thanks for your help."]).await?;
                    if sureopts == 0 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::CAN_YOU_HELP_ME)).await?;
                    } else if sureopts == 1 {
                        Box::pin(self.gujuo_dialogue(cx, player, n, Gujuo::OK_THANKS_FOR_YOUR_HELP)).await?;
                    }
                }
                Gujuo::BLESS_THE_BOWL => {
                    Box::pin(self.gujuo_bless_bowl(cx, player, n)).await?;
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn gujuo_bless_bowl(&self, cx: &Cx, player: Player, npc: Option<Npc>) -> Result<()> {
        if get_current_level(cx, Some(player), skill::prayer(cx)?.id(cx)?)? < 42 {
            npcsay(
                cx,
                Some(player),
                npc,
                &["Bwana, I am very sorry,", "But you are too inexperienced to bless this bowl."],
            )
            .await?;
            player.message(cx, Some("You need a prayer ability of 42 to complete this task."))?;
        } else {
            npcsay(cx, Some(player), npc, &["Very well Bwana..."]).await?;
            mes(cx, &["Gujuo places the bowl on the floor in front of you,"])?;
            delay(cx, 2).await?;
            mes(cx, &["and leads you into a deep meditation..."])?;
            delay(cx, 3).await?;
            npcsay(cx, Some(player), npc, &["Ohhhhhmmmmmm"]).await?;
            say(cx, Some(player), npc, &["Oooooommmmmmmmmm"]).await?;
            npcsay(cx, Some(player), npc, &["Ohhhhhmmmmmm"]).await?;
            say(cx, Some(player), npc, &["Oooooohhhhmmmmmmmmmm"]).await?;
            npcsay(cx, Some(player), npc, &["Ohhhhhmmmmmm"]).await?;
            if formulae::fail_calculation(cx, player, skill::prayer(cx)?.id(cx)?, 42)? {
                mes(cx, &["A totally peacefull aura surrounds you and you "])?;
                delay(cx, 2).await?;
                mes(cx, &["bring down the blessings of your god on the bowl."])?;
                delay(cx, 2).await?;
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GOLDEN_BOWL.id(), Some(false))? {
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GOLDEN_BOWL.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL.id())?))?;
                } else if player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::GOLDEN_BOWL_WITH_PURE_WATER.id(),
                    Some(false),
                )? {
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::GOLDEN_BOWL_WITH_PURE_WATER.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL_WITH_PURE_WATER.id())?))?;
                } else if player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::GOLDEN_BOWL_WITH_PLAIN_WATER.id(),
                    Some(false),
                )? {
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::GOLDEN_BOWL_WITH_PLAIN_WATER.id())?))?;
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL_WITH_PLAIN_WATER.id())?))?;
                }
                Box::pin(self.gujuo_dialogue(cx, player, npc, Gujuo::HOW_GOES_YOUR_QUEST_TO_RELEASE_UNGADULU)).await?;
            } else {
                mes(cx, &["You were not able to go into a deep enough trance."])?;
                delay(cx, 2).await?;
                mes(cx, &["You lose some prayer..."])?;
                delay(cx, 2).await?;
                player.get_skills(cx)?.set_level(
                    cx,
                    skill::prayer(cx)?.id(cx)?,
                    player.get_skills(cx)?.get_level(cx, skill::prayer(cx)?.id(cx)?)? - 5,
                )?;
                npcsay(cx, Some(player), npc, &["Would you like to try again."]).await?;
                let fail_menu: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    npc,
                    false,
                    &["Yes, I'd like to bless my golden bowl.", "No thanks, I'll wait."],
                )
                .await?;
                //do not send over
                if fail_menu == 0 {
                    Box::pin(self.gujuo_dialogue(cx, player, npc, Gujuo::BLESS_THE_BOWL)).await?;
                } else if fail_menu == 1 {
                    say(cx, Some(player), npc, &["No thanks, I'll wait."]).await?;
                    npcsay(cx, Some(player), npc, &["Very well, let me know when you want to try?"]).await?;
                    Box::pin(self.gujuo_dialogue(cx, player, npc, Gujuo::HOW_GOES_YOUR_QUEST_TO_RELEASE_UNGADULU))
                        .await?;
                }
            }
        }
        Ok(())
    }
    pub async fn gujuo_bye(&self, cx: &Cx, player: Option<Player>, n: Option<Npc>) -> Result<()> {
        let yell: i32 = data_conversions::random(cx, 0, 3)?;
        if yell == 0 {
            npcsay(cx, player, n, &["I am tired Bwana, I must go and rest..."]).await?;
        }
        if yell == 1 {
            npcsay(cx, player, n, &["I must visit my people now..."]).await?;
        } else if yell == 2 {
            npcsay(cx, player, n, &["I must go and hunt now Bwana.."]).await?;
        } else if yell == 3 {
            npcsay(cx, player, n, &["I have to collect herbs now Bwana..."]).await?;
        } else {
            npcsay(cx, player, n, &["I have work to do Bwana, I may see you again..."]).await?;
        }
        npcsay(cx, player, n, &[""]).await?;
        nn(&player)?.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(
            cx,
            Some(
                SingleEvent::new_with(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    None,
                    nn(&config(cx)?)?.game_tick(cx)? * 3,
                    "Legends Quest Gujuo Disappears",
                    Rc::new(LegendsQuestGujuoAnon1 { outer: self.rc(), player: player.clone(), n: n.clone() }),
                )?
                .into(),
            ),
        )?;
        Ok(())
    }
}
impl TalkNpcTrigger for LegendsQuestGujuo {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::GUJUO.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::GUJUO.id() {
                self.gujuo_dialogue(cx, player, Some(n), -1).await?;
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for LegendsQuestGujuo {
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (npc.get_id(cx)? == NpcId::GUJUO.id()) && (!item.get_noted(cx)?) {
                if ((item.get_catalog_id(cx)? == ItemId::GOLDEN_BOWL.id())
                    || (item.get_catalog_id(cx)? == ItemId::GOLDEN_BOWL_WITH_PURE_WATER.id()))
                    || (item.get_catalog_id(cx)? == ItemId::GOLDEN_BOWL_WITH_PLAIN_WATER.id())
                {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Aha Bwana, well done, you have made the golden bowl.",
                            "Would you like me to show you how to bless it.",
                        ],
                    )
                    .await?;
                    let menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(npc),
                        false,
                        &["Yes, I'd like to bless my golden bowl.", "No thanks, I'll wait."],
                    )
                    .await?;
                    //do not send over
                    if menu == 0 {
                        self.gujuo_bless_bowl(cx, player, Some(npc)).await?;
                    } else if menu == 1 {
                        say(cx, Some(player), Some(npc), &["No thanks, I'll wait."]).await?;
                        npcsay(cx, Some(player), Some(npc), &["Very well, let me know when you want to try?"]).await?;
                        self.gujuo_dialogue(cx, player, Some(npc), Gujuo::HOW_GOES_YOUR_QUEST_TO_RELEASE_UNGADULU)
                            .await?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((((npc.get_id(cx)? == NpcId::GUJUO.id()) && (!item.get_noted(cx)?))
            && (((item.get_catalog_id(cx)? == ItemId::GOLDEN_BOWL.id())
                || (item.get_catalog_id(cx)? == ItemId::GOLDEN_BOWL_WITH_PURE_WATER.id()))
                || (item.get_catalog_id(cx)? == ItemId::GOLDEN_BOWL_WITH_PLAIN_WATER.id()))));
    }
}
pub struct LegendsQuestGujuoAnon1 {
    outer: Rc<LegendsQuestGujuo>,
    player: Option<Player>,
    n: Option<Npc>,
}
impl SingleEventHooks for LegendsQuestGujuoAnon1 {
    fn action(&self, cx: &Cx, this: SingleEvent) -> Result<()> {
        if self.player.is_some() {
            nn(&self.player)?
                .message(cx, Some("Gujuo disapears into the Kharazi jungle as swiftly as he appeared..."))?;
        }
        if self.n.is_some() {
            nn(&self.n)?.remove(cx)?;
        }
        Ok(())
    }
    fn java_class(&self) -> &'static str {
        "fastrsc.content.plugins.authentic.quests.members.legendsquest.npcs.LegendsQuestGujuo$1"
    }
}
pub struct Gujuo {
    me: Weak<Gujuo>,
}
impl Gujuo {
    pub const SORRY_IT_WAS_A_MISTAKE: i32 = 0;
    pub const IM_LOST: i32 = 1;
    pub const NO_THANKS: i32 = 2;
    pub const I_WILL_RELEASE_UNGADULU: i32 = 3;
    pub const I_WANT_TO_DEVELOP_FRIENDLY_RELATIONS: i32 = 4;
    pub const OK_THANKS_FOR_YOUR_HELP: i32 = 5;
    pub const UNGADULU_LOOKS_STRANGE: i32 = 6;
    pub const UNGADULU_CALLED_ME_VACU: i32 = 7;
    pub const UNKNOWN_FORCES: i32 = 8;
    pub const I_NEED_TO_DOUSE_SOME_FLAMES_WITH_PURE_WATER: i32 = 9;
    pub const WHAT_KIND_OF_A_VESSEL: i32 = 10;
    pub const METAL_OF_SUN_WHAT_IS_THAT: i32 = 11;
    pub const HOW_DO_I_BLESS_THE_BOWL: i32 = 12;
    pub const WHERE_CAN_I_FIND_THIS_METAL: i32 = 13;
    pub const HOW_GOES_YOUR_QUEST_TO_RELEASE_UNGADULU: i32 = 14;
    pub const BLESS_THE_BOWL: i32 = 15;
    pub const IM_NOT_SURE_WHAT_TO_DO: i32 = 16;
    pub const CAN_YOU_HELP_ME: i32 = 17;
    pub const WHAT_DO_I_DO_NOW: i32 = 18;
    pub const I_HAVE_THE_YOMMI_TREE_SEEDS: i32 = 19;
    pub const UNGADULU_IS_FREE: i32 = 20;
    pub const WHERE_IS_THE_FETILE_SOIL: i32 = 21;
    pub const I_HAVE_GERMINATED_THE_YOMMI_TREE_SEEDS: i32 = 22;
    pub const THE_YOMMI_TREE_DIED: i32 = 23;
    pub const DOES_THE_YOMMI_TREE_HAVE_TO_HAVE_PURE_WATER: i32 = 24;
    pub const WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER: i32 = 25;
    pub const THE_WATER_POOL_HAS_DRIED_UP_AND_I_NEED_MORE_WATER: i32 = 26;
    pub const WHERE_CAN_I_GET_MORE_WATER_FOR_THE_YOMMI_TREE: i32 = 27;
    pub const I_SEARCHED_THE_CATACOMBS_THOROUGHLY_BUT_FOUND_NADA_NIET: i32 = 28;
    pub const IF_I_WENT_IN_SEARCH_OF_THE_SOURCE_COULD_U_HELP_ME: i32 = 29;
    pub const WHERE_IS_THE_SOURCE_OF_THE_SPRING_OF_PURE_WATER2: i32 = 30;
    pub const WHERE_CAN_I_FIND_SNAKE_WEED: i32 = 31;
    pub const WHERE_CAN_I_FIND_ARDRIGAL: i32 = 32;
    pub const WILL_I_NEED_THIS_POTION_I_FEEL_BRAVE_AS_I_AM: i32 = 33;
    pub const I_FOUND_WAY_INTO_CAVES: i32 = 34;
    pub const DO_YOU_KNOW_MORE_ABOUT_CAVES: i32 = 35;
    pub const WHO_IS_VIYELDI: i32 = 36;
    pub const I_FOUND_THE_SOURCE_OF_THE_SPRING_AND_I_GOT_THE_WATER: i32 = 37;
    pub const I_KILLED_THE_DEMON_AGAIN: i32 = 38;
    pub const HOW_DO_I_MAKE_THE_TOTEM_POLE: i32 = 39;
    pub const OK_I_WONT_GO: i32 = 40;
    pub fn new(cx: &Cx) -> Result<Rc<Gujuo>> {
        Ok(Rc::new_cyclic(|me| Gujuo { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Gujuo> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
