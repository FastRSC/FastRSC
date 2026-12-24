// Translated from fastrsc/content/plugins/authentic/quests/members/legendsquest/npcs/LegendsQuestUngadulu.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc_i32_i32_i32_i32_player;
use fastrsc_content_api::api::plugins::functions::changenpc;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::mes_npc_strs;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npc_walk_from_player;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::attack_npc_trigger::AttackNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::escape_npc_trigger::EscapeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::player_range_npc_trigger::PlayerRangeNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::spell_npc_trigger::SpellNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::ext::java::util::concurrent::time_unit::TimeUnit;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LegendsQuestUngadulu {
    me: Weak<LegendsQuestUngadulu>,
}
impl LegendsQuestUngadulu {
    pub fn new(cx: &Cx) -> Result<Rc<LegendsQuestUngadulu>> {
        Ok(Rc::new_cyclic(|me| LegendsQuestUngadulu { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LegendsQuestUngadulu> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn ungadulu_talk_to_dialogue(cx: &Cx, player: Player, mut n: Option<Npc>, c_id: i32) -> Result<()> {
        if nn(&n)?.get_id(cx)? == NpcId::UNGADULU.id() {
            if c_id == (-1) {
                'sw1: {
                    match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? {
                        2 | 3 => {
                            npcsay(cx, Some(player), n, &["Please run for your life..."]).await?;
                            mes_npc_strs(cx, n, &["The Shaman seems to be fighting an inner battle."])?;
                            delay(cx, 2).await?;
                            npcsay(cx, Some(player), n, &["Go...go now...!"]).await?;
                            n = changenpc(cx, n, NpcId::EVIL_UNGADULU.id(), true)?;
                            mes_npc_strs(cx, n, &["The Shaman seems to change in front of your eyes..."])?;
                            delay(cx, 2).await?;
                            LegendsQuestUngadulu::evil_ungadulu(cx, player, n).await?;
                        }
                        4 => {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Greetings bwana...many thanks for defeating the demon...",
                                    "and releasing me from this dreadful possesion...",
                                    "Pray tell me, what can I do to repay this great favour?",
                                ],
                            )
                            .await?;
                            let menu: i32 = multi(
                                cx,
                                player,
                                n,
                                &[
                                    "I need to collect some Yommi tree seeds for Gujuo.",
                                    "How do I get out of here?",
                                    "Ok, thanks...",
                                ],
                            )
                            .await?;
                            if menu == 0 {
                                Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Ungadulu::COLLECT_SOME_YOMMI_SEEDS_FOR_GUJUO,
                                ))
                                .await?;
                            } else if menu == 1 {
                                Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Ungadulu::HOW_DO_I_GET_OUT_OF_HERE,
                                ))
                                .await?;
                            } else if menu == 2 {
                                Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Ungadulu::OK_THANKS,
                                ))
                                .await?;
                            }
                        }
                        5 => {
                            npcsay(cx, Some(player), n, &["Hello Bwana, how goes your quest with the Yommi tree?"])
                                .await?;
                            let opt: i32 = multi(
                                cx,
                                player,
                                n,
                                &[
                                    "I have germinated the seeds.",
                                    "Where do I plant the seeds?",
                                    "I need more Yommi tree seeds.",
                                ],
                            )
                            .await?;
                            if opt == 0 {
                                Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Ungadulu::I_HAVE_GERMINATED_THE_SEEDS,
                                ))
                                .await?;
                            } else if opt == 1 {
                                Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Ungadulu::WHERE_DO_I_PLANT_THE_SEEDS,
                                ))
                                .await?;
                            } else if opt == 2 {
                                Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Ungadulu::I_NEED_MORE_YOMMI_TREE_SEEDS,
                                ))
                                .await?;
                            }
                        }
                        6 => {
                            npcsay(cx, Some(player), n, &["Hello Bwana, how goes your quest with the Yommi tree?"])
                                .await?;
                            let new_menu4: i32 = multi(
                                cx,
                                player,
                                n,
                                &[
                                    "The magic pool has dried up and I need some more pure water.",
                                    "Where can I get more pure water?",
                                    "I need more Yommi tree seeds.",
                                ],
                            )
                            .await?;
                            if new_menu4 == 0 {
                                Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Ungadulu::THE_MAGIC_POOL_HAS_DRIED_UP,
                                ))
                                .await?;
                            } else if new_menu4 == 1 {
                                Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Ungadulu::WHERE_CAN_I_GET_MORE_PURE_WATER,
                                ))
                                .await?;
                            } else if new_menu4 == 2 {
                                Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Ungadulu::I_NEED_MORE_YOMMI_TREE_SEEDS,
                                ))
                                .await?;
                            }
                        }
                        7 => {
                            if player.get_cache(cx)?.has_key(cx, Some("met_spirit"))?
                                && player.get_cache(cx)?.has_key(cx, Some("killed_viyeldi"))?
                            {
                                npcsay(cx, Some(player), n, &["Hello Bwana, how goes your quest to find the water ?"])
                                    .await?;
                                let new_menu9: i32 = multi(
                                    cx,
                                    player,
                                    n,
                                    &[
                                        "I have killed Viyeldi!",
                                        "I met a spirit in the Viyeldi Caves.",
                                        "The spirit told me to kill Viyeldi.",
                                        "Do you know anything about daggers?",
                                        "I need more Yommi tree seeds.",
                                    ],
                                )
                                .await?;
                                if new_menu9 == 0 {
                                    Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                        cx,
                                        player,
                                        n,
                                        Ungadulu::I_HAVE_KILLED_VIYELDI,
                                    ))
                                    .await?;
                                } else if new_menu9 == 1 {
                                    Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                        cx,
                                        player,
                                        n,
                                        Ungadulu::I_MET_A_SPIRIT_IN_THE_VIYELDI_CAVES,
                                    ))
                                    .await?;
                                } else if new_menu9 == 2 {
                                    Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                        cx,
                                        player,
                                        n,
                                        Ungadulu::THE_SPIRIT_TOLD_ME_TO_KILL_VIYELDI,
                                    ))
                                    .await?;
                                } else if new_menu9 == 3 {
                                    Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                        cx,
                                        player,
                                        n,
                                        Ungadulu::DO_YOU_KNOW_ANYTHING_ABOUT_DAGGERS,
                                    ))
                                    .await?;
                                } else if new_menu9 == 4 {
                                    Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                        cx,
                                        player,
                                        n,
                                        Ungadulu::I_NEED_MORE_YOMMI_TREE_SEEDS,
                                    ))
                                    .await?;
                                }
                            } else if player.get_cache(cx)?.has_key(cx, Some("met_spirit"))?
                                && (!player.get_cache(cx)?.has_key(cx, Some("killed_viyeldi"))?)
                            {
                                npcsay(cx, Some(player), n, &["Hello Bwana, how goes your quest to find the water ?"])
                                    .await?;
                                let new_menu9: i32 = multi(
                                    cx,
                                    player,
                                    n,
                                    &[
                                        "I met a spirit in the Viyeldi Caves.",
                                        "The spirit told me to kill Viyeldi.",
                                        "Do you know anything about daggers?",
                                        "I need more Yommi tree seeds.",
                                        "Ok, thanks...",
                                    ],
                                )
                                .await?;
                                if new_menu9 == 0 {
                                    Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                        cx,
                                        player,
                                        n,
                                        Ungadulu::I_MET_A_SPIRIT_IN_THE_VIYELDI_CAVES,
                                    ))
                                    .await?;
                                } else if new_menu9 == 1 {
                                    Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                        cx,
                                        player,
                                        n,
                                        Ungadulu::THE_SPIRIT_TOLD_ME_TO_KILL_VIYELDI,
                                    ))
                                    .await?;
                                } else if new_menu9 == 2 {
                                    Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                        cx,
                                        player,
                                        n,
                                        Ungadulu::DO_YOU_KNOW_ANYTHING_ABOUT_DAGGERS,
                                    ))
                                    .await?;
                                } else if new_menu9 == 3 {
                                    Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                        cx,
                                        player,
                                        n,
                                        Ungadulu::I_NEED_MORE_YOMMI_TREE_SEEDS,
                                    ))
                                    .await?;
                                } else if new_menu9 == 4 {
                                    Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                        cx,
                                        player,
                                        n,
                                        Ungadulu::OK_THANKS,
                                    ))
                                    .await?;
                                }
                            } else {
                                npcsay(cx, Some(player), n, &["Hello Bwana, how goes your quest with the Yommi tree?"])
                                    .await?;
                                let new_menu9: i32 = multi(
                                    cx,
                                    player,
                                    n,
                                    &[
                                        "I am on a quest to get more pure water.",
                                        "What do you know about the source of the sacred water?",
                                        "I need more Yommi tree seeds.",
                                    ],
                                )
                                .await?;
                                if new_menu9 == 0 {
                                    Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                        cx,
                                        player,
                                        n,
                                        Ungadulu::I_AM_ON_A_QUEST_TO_GET_MORE_PURE_WATER,
                                    ))
                                    .await?;
                                } else if new_menu9 == 1 {
                                    Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                        cx,
                                        player,
                                        n,
                                        Ungadulu::WHAT_DO_YOU_KNOW_ABOUT_THE_SOURCE_OF_THE_SACRED_WATER,
                                    ))
                                    .await?;
                                } else if new_menu9 == 2 {
                                    Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                        cx,
                                        player,
                                        n,
                                        Ungadulu::I_NEED_MORE_YOMMI_TREE_SEEDS,
                                    ))
                                    .await?;
                                }
                            }
                        }
                        8 => {
                            if !player.get_cache(cx)?.has_key(cx, Some("crafted_totem_pole"))? {
                                mes_npc_strs(cx, n, &["You approach Ungadulu..."])?;
                                delay(cx, 2).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    n,
                                    &[
                                        "Blessings on you Bwana.",
                                        "Did you use the spell and kill the spirit?",
                                        "Do you have the sacred water yet?",
                                    ],
                                )
                                .await?;
                                mes_npc_strs(
                                    cx,
                                    n,
                                    &["The Shaman looks so excited about seeing you that he is about to burst."],
                                )?;
                                delay(cx, 2).await?;
                                let f_menu: i32 = multi(
                                    cx,
                                    player,
                                    n,
                                    &[
                                        "Yes, I've killed the Spirit.",
                                        "Yes, I've got the water.",
                                        "I need more Yommi tree seeds.",
                                    ],
                                )
                                .await?;
                                if f_menu == 0 {
                                    Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                        cx,
                                        player,
                                        n,
                                        Ungadulu::I_HAVE_KILLED_THE_SPIRIT,
                                    ))
                                    .await?;
                                } else if f_menu == 1 {
                                    Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                        cx,
                                        player,
                                        n,
                                        Ungadulu::I_HAVE_GOT_THE_WATER,
                                    ))
                                    .await?;
                                } else if f_menu == 2 {
                                    Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                        cx,
                                        player,
                                        n,
                                        Ungadulu::I_NEED_MORE_YOMMI_TREE_SEEDS,
                                    ))
                                    .await?;
                                }
                                break 'sw1;
                            } else {
                                //per-wiki
                                if (!player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::TOTEM_POLE.id(),
                                    Some(false),
                                )?) && (!player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::YOMMI_TREE_SEED.id(),
                                    Some(false),
                                )?) {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        n,
                                        &["I see you have no totem pole, or Yommi tree seeds, is everything Ok?"],
                                    )
                                    .await?;
                                    let menuopts: i32 = multi(
                                        cx,
                                        player,
                                        n,
                                        &["Yes, everything's fine.", "I need more Yommi tree seeds."],
                                    )
                                    .await?;
                                    if menuopts == 0 {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            n,
                                            &[
                                                "Your Legendary exploits are travelling the whole jungle.",
                                                "How goes your quest to grow the sacred Yommi tree ?",
                                            ],
                                        )
                                        .await?;
                                        let submenu: i32 = multi(
                                            cx,
                                            player,
                                            n,
                                            &[
                                                "I've already made the totem pole.",
                                                "I'm not sure what to do with the Totem pole.",
                                                "Ok, thanks...",
                                            ],
                                        )
                                        .await?;
                                        if submenu == 0 {
                                            Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                                cx,
                                                player,
                                                n,
                                                Ungadulu::MADE_TOTEM_POLE,
                                            ))
                                            .await?;
                                        } else if submenu == 1 {
                                            Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                                cx,
                                                player,
                                                n,
                                                Ungadulu::WHAT_DO_TOTEM_POLE,
                                            ))
                                            .await?;
                                        } else if submenu == 2 {
                                            Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                                cx,
                                                player,
                                                n,
                                                Ungadulu::OK_THANKS,
                                            ))
                                            .await?;
                                        }
                                    } else if menuopts == 1 {
                                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                            cx,
                                            player,
                                            n,
                                            Ungadulu::I_NEED_MORE_YOMMI_TREE_SEEDS,
                                        ))
                                        .await?;
                                    }
                                } else {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        n,
                                        &[
                                            "Your Legendary exploits are travelling the whole jungle.",
                                            "How goes your quest to grow the sacred Yommi tree ?",
                                        ],
                                    )
                                    .await?;
                                    let submenu: i32 = multi(
                                        cx,
                                        player,
                                        n,
                                        &[
                                            "I've already made the totem pole.",
                                            "I'm not sure what to do with the Totem pole.",
                                            "Ok, thanks...",
                                        ],
                                    )
                                    .await?;
                                    if submenu == 0 {
                                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                            cx,
                                            player,
                                            n,
                                            Ungadulu::MADE_TOTEM_POLE,
                                        ))
                                        .await?;
                                    } else if submenu == 1 {
                                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                            cx,
                                            player,
                                            n,
                                            Ungadulu::WHAT_DO_TOTEM_POLE,
                                        ))
                                        .await?;
                                    } else if submenu == 2 {
                                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                            cx,
                                            player,
                                            n,
                                            Ungadulu::OK_THANKS,
                                        ))
                                        .await?;
                                    }
                                }
                            }
                        }
                        9 => {
                            //per wiki
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Your Legendary exploits are travelling the whole jungle.",
                                    "How goes your quest to grow the sacred Yommi tree ?",
                                ],
                            )
                            .await?;
                            let new_menu10: i32 = multi(
                                cx,
                                player,
                                n,
                                &[
                                    "I've killed Nezikchened the Demon again.",
                                    "I've replaced the evil Totem pole.",
                                    "Ok, thanks...",
                                ],
                            )
                            .await?;
                            if new_menu10 == 0 {
                                Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Ungadulu::KILLED_DEMON_AGAIN,
                                ))
                                .await?;
                            } else if new_menu10 == 1 {
                                Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Ungadulu::REPLACED_EVIL_TOTEM,
                                ))
                                .await?;
                            } else if new_menu10 == 2 {
                                Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                    cx,
                                    player,
                                    n,
                                    Ungadulu::OK_THANKS,
                                ))
                                .await?;
                            }
                        }
                        10 | 11 | -1 => {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Your Legendary exploits are travelling the whole jungle.",
                                    "Gujuo has been to see me. ",
                                    "He told me that you have been given a sacred totem pole.",
                                    "It was constructed by one of my ancestors many moons ago.",
                                    "It is a noble prize Bwana, you have earned it,",
                                    "look after it well.",
                                ],
                            )
                            .await?;
                        }
                        _ => {}
                    }
                }
            }
            match c_id {
                Ungadulu::OK_THANKS => {
                    npcsay(cx, Some(player), n, &["My sincerest pleasure Bwana..."]).await?;
                }
                Ungadulu::WHAT_DO_I_DO_NOW => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Well, you should be able to plant the Yommi tree.",
                            "And then water it with the sacred water.",
                            "You should then be able to start making the Totem pole.",
                            "So long as you have banished the spirit",
                            "And managed to get some of the sacred water.",
                        ],
                    )
                    .await?;
                    let y_menu: i32 = multi(
                        cx,
                        player,
                        n,
                        &["Yes, I've got the water.", "Yes, I've killed the Spirit.", "Ok, thanks..."],
                    )
                    .await?;
                    if y_menu == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::I_HAVE_GOT_THE_WATER,
                        ))
                        .await?;
                    } else if y_menu == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::I_HAVE_KILLED_THE_SPIRIT,
                        ))
                        .await?;
                    } else if y_menu == 2 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::I_HAVE_KILLED_THE_SPIRIT => {
                    say(cx, Some(player), n, &["The spirit actually turned out to be the Demon - Nezikchened."])
                        .await?;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "That's truly a miracle Bwana,",
                            "very few come out of Viyeldi's caves alive.",
                            "And you managed to defeat Nezikchened a second time?",
                            "You are truly a legend bwana.",
                            "Do you have the sacred water yet?",
                        ],
                    )
                    .await?;
                    let f_menu: i32 =
                        multi(cx, player, n, &["Yes, I've got the water.", "What do I do now?", "Ok, thanks..."])
                            .await?;
                    if f_menu == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::I_HAVE_GOT_THE_WATER,
                        ))
                        .await?;
                    } else if f_menu == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::WHAT_DO_I_DO_NOW,
                        ))
                        .await?;
                    } else if f_menu == 2 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::I_HAVE_GOT_THE_WATER => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "That is truly great Bwana...well done!",
                            "You have the spirit of the jungle lion",
                            "Did you use the spell and kill the spirit?",
                        ],
                    )
                    .await?;
                    let x_menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        n,
                        false,
                        &["Yes, I've killed the Spirit.", "What do I do now?", "Ok, thanks..."],
                    )
                    .await?;
                    //do not send over
                    if x_menu == 0 {
                        say(cx, Some(player), n, &["Yes, I've killed the Spirit."]).await?;
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::I_HAVE_KILLED_THE_SPIRIT,
                        ))
                        .await?;
                    } else if x_menu == 1 {
                        say(cx, Some(player), n, &["What do I do now ?"]).await?;
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::WHAT_DO_I_DO_NOW,
                        ))
                        .await?;
                    } else if x_menu == 2 {
                        say(cx, Some(player), n, &["Ok, thanks..."]).await?;
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::DO_YOU_KNOW_ANYTHING_ABOUT_DAGGERS => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "I know something about them, especially magical daggers.",
                            "If you have a specific one, show it to me and I'll help",
                            "as much as I can.",
                        ],
                    )
                    .await?;
                    let killed_viyeldi: bool = player.get_cache(cx)?.has_key(cx, Some("killed_viyeldi"))?;
                    let mut menu_opts: Arr<Option<String>>;
                    if killed_viyeldi {
                        menu_opts = arr![
                            Some("I have killed Viyeldi!".to_string()),
                            Some("The spirit told me to kill Viyeldi.".to_string()),
                            Some("Ok, thanks...".to_string()),
                        ];
                    } else {
                        menu_opts = arr![
                            Some("I met a spirit in the Viyeldi Caves.".to_string()),
                            Some("The spirit told me to kill Viyeldi.".to_string()),
                            Some("Ok, thanks...".to_string()),
                        ];
                    }
                    let reply3: i32 = multi(cx, player, n, &menu_opts.to_vec()).await?;
                    if reply3 == 0 {
                        if killed_viyeldi {
                            Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                cx,
                                player,
                                n,
                                Ungadulu::I_HAVE_KILLED_VIYELDI,
                            ))
                            .await?;
                        } else {
                            Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                cx,
                                player,
                                n,
                                Ungadulu::I_MET_A_SPIRIT_IN_THE_VIYELDI_CAVES,
                            ))
                            .await?;
                        }
                    } else if reply3 == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::THE_SPIRIT_TOLD_ME_TO_KILL_VIYELDI,
                        ))
                        .await?;
                    } else if reply3 == 2 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::I_HAVE_KILLED_VIYELDI => {
                    npcsay(cx, Some(player), n, &["Why on earth did you do that?"]).await?;
                    mes_npc_strs(cx, n, &["The Shaman screams at you..."])?;
                    delay(cx, 2).await?;
                    say(
                        cx,
                        Some(player),
                        n,
                        &[
                            "A spirit called Echned Zekin said I had to avenge his spirit",
                            "by killing Viyeldi if I wanted to get the pure water.",
                        ],
                    )
                    .await?;
                    mes_npc_strs(cx, n, &["The Shaman puts his head in his hands."])?;
                    delay(cx, 2).await?;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Bwana, you have been tricked by a spirit !",
                            "And you have done the worst thing imaginable.",
                            "Viyeldi was the sorcerer who controlled the Hero's who protect.",
                            "the source.",
                            "The spirits of these hero's are now free",
                            "to be controlled by other, more powerful forces.",
                            "Most likely the spirit that tricked you.",
                        ],
                    )
                    .await?;
                    let reply4: i32 = multi(
                        cx,
                        player,
                        n,
                        &["Do you know anything about daggers?", "What can we do?", "Ok, thanks..."],
                    )
                    .await?;
                    if reply4 == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::DO_YOU_KNOW_ANYTHING_ABOUT_DAGGERS,
                        ))
                        .await?;
                    } else if reply4 == 1 {
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::HOLY_FORCE_SPELL.id(),
                            Some(false),
                        )? {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "You can use that Holy Force spell to try and defeat the spirit.",
                                    "Come back and let me know if I can help in any other way.",
                                ],
                            )
                            .await?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &["I am not sure at this time Bwana.", "Give me a few moments to think.", "Hmmm...."],
                            )
                            .await?;
                            mes_npc_strs(cx, n, &["The Shaman looks as if he's thinking very deeply."])?;
                            delay(cx, 2).await?;
                            mes_npc_strs(cx, n, &["The wizened old Shaman hands over a piece of paper."])?;
                            delay(cx, 2).await?;
                            npcsay(
                                cx,
                                Some(player),
                                n,
                                &[
                                    "Take this spell and pray that you can defeat",
                                    "this evil spirit before it's too late.",
                                ],
                            )
                            .await?;
                            give(cx, Some(player), ItemId::HOLY_FORCE_SPELL.id(), 1)?;
                            npcsay(cx, Some(player), n, &["I'll take that dagger from you now!"]).await?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::GLOWING_DARK_DAGGER.id())?))?;
                        }
                    } else if reply4 == 2 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::I_MET_A_SPIRIT_IN_THE_VIYELDI_CAVES => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "You did well to come to me Bwana...",
                            "As I said, I am an expert in spirits of the underworld...",
                            "In most circumstances you should just ignore them.",
                            "However, beware as many spirits will try to trick you.",
                        ],
                    )
                    .await?;
                    let reply2: i32 =
                        multi(cx, player, n, &["The spirit told me to kill Viyeldi.", "Ok, thanks..."]).await?;
                    if reply2 == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::THE_SPIRIT_TOLD_ME_TO_KILL_VIYELDI,
                        ))
                        .await?;
                    } else if reply2 == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::THE_SPIRIT_TOLD_ME_TO_KILL_VIYELDI => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "That sounds very strange Bwana,",
                            "I'm glad to see that you didn't comit such a foul act.",
                            "I can make a spell that would help you to defeat the spirit.",
                            "But I need an item that belongs to the spirit to make it work.",
                            "If you have something like that, please show it to me.",
                            "And I'll give you the spell.",
                            "Beware of everyone in these caves,",
                            "I was tricked very easily and was enslaved, as you well know.",
                        ],
                    )
                    .await?;
                    let reply: i32 =
                        multi(cx, player, n, &["I met a spirit in the Viyeldi Caves.", "Ok, thanks..."]).await?;
                    if reply == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::I_MET_A_SPIRIT_IN_THE_VIYELDI_CAVES,
                        ))
                        .await?;
                    } else if reply == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::WHAT_DO_YOU_KNOW_ABOUT_THE_SOURCE_OF_THE_SACRED_WATER => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "It is said that the caves where the stream is located, ",
                            "are littered with strange remains of a past civilisation.",
                            "The dwarves are said to have excavated the area in search",
                            "of the source of the sacred water.",
                            "Something bad must have happened because soon the area was cursed.",
                            "Anyone who entered the area looking for the source of the water,",
                            "And who died, would be forver cursed to protect the water...",
                            "...forever...",
                        ],
                    )
                    .await?;
                    let new_menu8: i32 =
                        multi(cx, player, n, &["I am on a quest to get more pure water.", "Ok, thanks..."]).await?;
                    if new_menu8 == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::I_AM_ON_A_QUEST_TO_GET_MORE_PURE_WATER,
                        ))
                        .await?;
                    } else if new_menu8 == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::I_AM_ON_A_QUEST_TO_GET_MORE_PURE_WATER => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Well, good luck with your quest Bwana.",
                            "You may well find it worthwhile exploring these catacombs.",
                            "There is said to be an entrance to the Viyeldi caves.",
                            "Which is where the sacred source of the magic pool exists.",
                            "Beware though as it is said that the area is cursed.",
                            "Anyone who is killed seeking the sacred water,",
                            "will forever be sworn to protect it's secret.",
                        ],
                    )
                    .await?;
                    let new_menu7: i32 = multi(
                        cx,
                        player,
                        n,
                        &["What do you know about the source of the sacred water?", "Ok, thanks..."],
                    )
                    .await?;
                    if new_menu7 == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::WHAT_DO_YOU_KNOW_ABOUT_THE_SOURCE_OF_THE_SACRED_WATER,
                        ))
                        .await?;
                    } else if new_menu7 == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::THE_MAGIC_POOL_HAS_DRIED_UP => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Hmmm, that sounds odd..",
                            "I'm sure that Gujuo will tell you the same as me though.",
                            "Searching for the source of the water pool will be difficult.",
                            "However, with some help, it might be possible.",
                        ],
                    )
                    .await?;
                    let new_menu6: i32 =
                        multi(cx, player, n, &["Where can I get more pure water?", "Ok, thanks..."]).await?;
                    if new_menu6 == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::WHERE_CAN_I_GET_MORE_PURE_WATER,
                        ))
                        .await?;
                    } else if new_menu6 == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::WHERE_CAN_I_GET_MORE_PURE_WATER => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "There is said to be a stream of the sacred water that exists underground.",
                            "I'm sure that Gujuo will tell you quite a lot about it.",
                            "I'm have not explored outside of this room, but I have heard",
                            "that there is a door within these catacombs which challenges any",
                            "person with a riddle.",
                            "Very few have solved the riddle, ",
                            "and fewer have been returned alive if they did solve it.",
                            "You can try to explore these caverns, it may help.",
                            "You may just be able to find the Viyeldi caves.",
                            "That is where the sacred source of the pure water resides...",
                        ],
                    )
                    .await?;
                    let new_menu5: i32 = multi(
                        cx,
                        player,
                        n,
                        &["The magic pool has dried up and I need some more pure water.", "Ok, thanks..."],
                    )
                    .await?;
                    if new_menu5 == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::THE_MAGIC_POOL_HAS_DRIED_UP,
                        ))
                        .await?;
                    } else if new_menu5 == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::I_NEED_MORE_YOMMI_TREE_SEEDS => {
                    if player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::GERMINATED_YOMMI_TREE_SEED.id(),
                        Some(false),
                    )? || player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::YOMMI_TREE_SEED.id(),
                        Some(false),
                    )? {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "You already have some Yommi tree seeds...",
                                "Use those first and then come back to me if you need any more.",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("Ungadulu goes back to his studies."))?;
                    } else {
                        mes_npc_strs(cx, n, &["Ungadulu gives you some more seeds.."])?;
                        delay(cx, 2).await?;
                        give(cx, Some(player), ItemId::GERMINATED_YOMMI_TREE_SEED.id(), 3)?;
                        npcsay(cx, Some(player), n, &["Take more care of these this time around."]).await?;
                    }
                }
                Ungadulu::I_HAVE_GERMINATED_THE_SEEDS => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Great Bwana, now go plant them in the fertile soil.",
                            "You should soon have a great Yommi tree worthy of a most marvelous",
                            "totem pole.",
                        ],
                    )
                    .await?;
                    let opt3: i32 = multi(cx, player, n, &["Where do I plant the seeds?", "Ok, thanks..."]).await?;
                    if opt3 == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::WHERE_DO_I_PLANT_THE_SEEDS,
                        ))
                        .await?;
                    } else if opt3 == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::WHERE_DO_I_PLANT_THE_SEEDS => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Above ground and spaced out througout the whole jungle area",
                            "are specially cultivated ferteile soil areas.",
                            "Seek one out and plant the Yommi tree in that...",
                            "be prepared to water it though...",
                        ],
                    )
                    .await?;
                    let opt2: i32 = multi(cx, player, n, &["I have germinated the seeds.", "Ok, thanks..."]).await?;
                    if opt2 == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::I_HAVE_GERMINATED_THE_SEEDS,
                        ))
                        .await?;
                    } else if opt2 == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::HOW_DO_I_GET_OUT_OF_HERE => {
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MAGICAL_FIRE_PASS.id(), Some(false))? {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "Just use the Magical Fire Pass that I gave you to",
                                "get past the flames...",
                                "Then you should be able to find your way out through",
                                "the cave entrance that you came in.",
                            ],
                        )
                        .await?;
                    } else {
                        npcsay(cx, Some(player), n, &["Well, the way you came, but here..."]).await?;
                        mes_npc_strs(cx, n, &["The Shaman scrawls a some strange markings onto a piece of paper."])?;
                        delay(cx, 2).await?;
                        give(cx, Some(player), ItemId::MAGICAL_FIRE_PASS.id(), 1)?;
                        player.message(cx, Some("He hands the paper to you..."))?;
                        npcsay(cx, Some(player), n, &["This will allow you to pass the fire without harm in future."])
                            .await?;
                    }
                    let chapter: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "I need to collect some Yommi tree seeds for Gujuo.",
                            "What will you do now?",
                            "Ok, thanks...",
                        ],
                    )
                    .await?;
                    if chapter == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::COLLECT_SOME_YOMMI_SEEDS_FOR_GUJUO,
                        ))
                        .await?;
                    } else if chapter == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::WHAT_WILL_YOU_DO_NOW,
                        ))
                        .await?;
                    } else if chapter == 2 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::WHAT_WILL_YOU_DO_NOW => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "I will remain here in the protection of the flaming Octagram",
                            "and continue my research into the spirit world...",
                            "I am somewhat of an authority with my recent experience!",
                            "But do remember me from time to time and come to visit an old man.",
                            "You never know, I may be able to help in you in the future.",
                            "And repay you the favour of releasing me from that terrible Demon...",
                        ],
                    )
                    .await?;
                    let chapter2: i32 = multi(
                        cx,
                        player,
                        n,
                        &[
                            "I need to collect some Yommi tree seeds for Gujuo.",
                            "How do I get out of here?",
                            "Ok, thanks...",
                        ],
                    )
                    .await?;
                    if chapter2 == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::COLLECT_SOME_YOMMI_SEEDS_FOR_GUJUO,
                        ))
                        .await?;
                    } else if chapter2 == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::HOW_DO_I_GET_OUT_OF_HERE,
                        ))
                        .await?;
                    } else if chapter2 == 2 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::COLLECT_SOME_YOMMI_SEEDS_FOR_GUJUO => {
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::YOMMI_TREE_SEED.id(), Some(false))? {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "Oh, yes, Bwana...you will be doing a great favour to our people",
                                "by doing this..however, you must know that it is a difficult task.",
                                "the Yommi tree is difficult to grow. You must have a natural ability",
                                "with such things to have a chance...",
                            ],
                        )
                        .await?;
                        mes_npc_strs(
                            cx,
                            n,
                            &["The Shaman holds out his gnarly old hand and reveals three largish green seeds."],
                        )?;
                        delay(cx, 2).await?;
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "Here you go...",
                                "Accept these with my gratitude...",
                                "You'll need to soak them in pure water before planting them.",
                                "I notice that you are already familiar with it ",
                                "to have passed the flaming Octagram.",
                            ],
                        )
                        .await?;
                        give(cx, Some(player), ItemId::YOMMI_TREE_SEED.id(), 3)?;
                        let new_menu: i32 = multi(
                            cx,
                            player,
                            n,
                            &[
                                "How do I grow the Yommi tree.",
                                "What do you know about the pure water.",
                                "Ok, thanks...",
                            ],
                        )
                        .await?;
                        if new_menu == 0 {
                            Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                cx,
                                player,
                                n,
                                Ungadulu::HOW_DO_I_GROW_THE_YOMMI_TREE,
                            ))
                            .await?;
                        } else if new_menu == 1 {
                            Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                cx,
                                player,
                                n,
                                Ungadulu::WHAT_DO_YOU_KNOW_ABOUT_THE_PURE_WATER,
                            ))
                            .await?;
                        } else if new_menu == 2 {
                            Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                cx,
                                player,
                                n,
                                Ungadulu::OK_THANKS,
                            ))
                            .await?;
                        }
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            n,
                            &[
                                "You already have some Yommi tree seeds, use those first..",
                                "and let me know how you get along.",
                            ],
                        )
                        .await?;
                        let option2: i32 = multi(
                            cx,
                            player,
                            n,
                            &["How do I grow the Yommi tree.", "What do you know about the pure water."],
                        )
                        .await?;
                        if option2 == 0 {
                            Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                cx,
                                player,
                                n,
                                Ungadulu::HOW_DO_I_GROW_THE_YOMMI_TREE,
                            ))
                            .await?;
                        } else if option2 == 1 {
                            Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                                cx,
                                player,
                                n,
                                Ungadulu::WHAT_DO_YOU_KNOW_ABOUT_THE_PURE_WATER,
                            ))
                            .await?;
                        }
                    }
                }
                Ungadulu::HOW_DO_I_GROW_THE_YOMMI_TREE => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "A good question Bwana...but it is essentially quite simple.",
                            "First you will need to soak the seeds in some pure water...",
                            "This will help to geminate the seed and begin the growing process.",
                            "The Yommi tree is sacred and is also slightly magical.",
                            "You need to seek out a patch of fertile earth. ",
                            "Such places are located around the jungle and should give ",
                            "the Yommi tree a good chance of survival.",
                            "The tree should show some remarkable growth quite early",
                            "But will slow down, you may be able to speed the process up ",
                            "by watering the tree with more pure water, although",
                            "it can be difficult to find it.",
                        ],
                    )
                    .await?;
                    let option: i32 = multi(
                        cx,
                        player,
                        n,
                        &["What will you do now?", "What do you know about the pure water.", "Ok, thanks..."],
                    )
                    .await?;
                    if option == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::WHAT_WILL_YOU_DO_NOW,
                        ))
                        .await?;
                    } else if option == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::WHAT_DO_YOU_KNOW_ABOUT_THE_PURE_WATER,
                        ))
                        .await?;
                    } else if option == 2 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::WHAT_DO_YOU_KNOW_ABOUT_THE_PURE_WATER => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Hmmm, the pure water is sacred to us.",
                            "It is from a sacred spring which is fed from deep underground.",
                            "It is said that the spring is protected by spirits of long ",
                            "dead adventurers who went in search of the springs source..",
                            "But it is likely a myth and the source of the spring is buried",
                            "deep in the ground with no chance of access.",
                        ],
                    )
                    .await?;
                    let next: i32 =
                        multi(cx, player, n, &["What will you do now?", "How do I get out of here?", "Ok, thanks..."])
                            .await?;
                    if next == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::WHAT_WILL_YOU_DO_NOW,
                        ))
                        .await?;
                    } else if next == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::HOW_DO_I_GET_OUT_OF_HERE,
                        ))
                        .await?;
                    } else if next == 2 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::MADE_TOTEM_POLE => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "This is great news Bwana, you've done really well.",
                            "Perhaps we can start to rally our people together now.",
                            "And live once again without fear in the jungle.",
                        ],
                    )
                    .await?;
                    let otheropts: i32 =
                        multi(cx, player, n, &["I'm not sure what to do with the Totem pole.", "Ok, thanks..."])
                            .await?;
                    if otheropts == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::WHAT_DO_TOTEM_POLE,
                        ))
                        .await?;
                    } else if otheropts == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::WHAT_DO_TOTEM_POLE => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Well, Bwana, you can simply replace the corrupted totem",
                            "pole with the good one you have created.",
                            "This will make my people very happy.",
                        ],
                    )
                    .await?;
                    let otheropts2: i32 =
                        multi(cx, player, n, &["I've already made the totem pole.", "Ok, thanks..."]).await?;
                    if otheropts2 == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::MADE_TOTEM_POLE,
                        ))
                        .await?;
                    } else if otheropts2 == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::KILLED_DEMON_AGAIN => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "If you have killed him for the third time,",
                            "then you have banished him from our world completely.",
                            "This is indeed a legendary accomplishment Bwana,",
                            "you should feel proud.",
                        ],
                    )
                    .await?;
                    let other: i32 =
                        multi(cx, player, n, &["I've replaced the evil Totem pole.", "Ok, thanks..."]).await?;
                    if other == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::REPLACED_EVIL_TOTEM,
                        ))
                        .await?;
                    } else if other == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                Ungadulu::REPLACED_EVIL_TOTEM => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Many thanks Bwana, my people are truly grateful.",
                            "Have you seen Gujuo, I am sure that he may have something",
                            "for you as a token of our appreciation.",
                        ],
                    )
                    .await?;
                    let other2: i32 =
                        multi(cx, player, n, &["I've killed Nezikchened the Demon again.", "Ok, thanks..."]).await?;
                    if other2 == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::KILLED_DEMON_AGAIN,
                        ))
                        .await?;
                    } else if other2 == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, Ungadulu::OK_THANKS))
                            .await?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn evil_ungadulu(cx: &Cx, player: Player, mut n: Option<Npc>) -> Result<()> {
        npcsay(cx, Some(player), n, &["Ha Ha ha Vacu...now you will be my pawn..."]).await?;
        mes_npc_strs(cx, n, &["The Shaman starts an incantation..."])?;
        delay(cx, 2).await?;
        npcsay(cx, Some(player), n, &["Iles Resti Yam Darkus Spiritus Possesi Yanai.."]).await?;
        mes_npc_strs(cx, n, &["You feel a strange power coming over you..."])?;
        delay(cx, 2).await?;
        player.damage(cx, 5)?;
        player.get_skills(cx)?.set_level(
            cx,
            skill::attack(cx)?.id(cx)?,
            player.get_skills(cx)?.get_level(cx, skill::attack(cx)?.id(cx)?)? - 5,
        )?;
        player.get_skills(cx)?.set_level(
            cx,
            skill::defense(cx)?.id(cx)?,
            player.get_skills(cx)?.get_level(cx, skill::defense(cx)?.id(cx)?)? - 5,
        )?;
        player.get_skills(cx)?.set_level(
            cx,
            skill::strength(cx)?.id(cx)?,
            player.get_skills(cx)?.get_level(cx, skill::strength(cx)?.id(cx)?)? - 5,
        )?;
        mes_npc_strs(cx, n, &["The Shaman seems to get stronger..."])?;
        delay(cx, 2).await?;
        mes_npc_strs(cx, n, &["The Shaman seems to return to normal..."])?;
        delay(cx, 2).await?;
        n = changenpc(cx, n, NpcId::UNGADULU.id(), true)?;
        npcsay(cx, Some(player), n, &["Run, run away...", "Run like the leapard bwana..."]).await?;
        Ok(())
    }
    pub async fn ungadulu_wall_dialogue(cx: &Cx, player: Player, mut n: Option<Npc>, c_id: i32) -> Result<()> {
        if nn(&n)?.get_id(cx)? == NpcId::UNGADULU.id() {
            if c_id == (-1) {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? {
                    2 | 3 => {
                        player.message(cx, Some("You see a white robed figure gesturing to you."))?;
                        npcsay(cx, Some(player), n, &["Please come no closer...the flames will incinerate you."])
                            .await?;
                        let menu: i32 =
                            multi(cx, player, n, &["How can I extinguish the flames?", "Who are you?"]).await?;
                        if menu == 0 {
                            Box::pin(LegendsQuestUngadulu::ungadulu_wall_dialogue(
                                cx,
                                player,
                                n,
                                Ungadulu::EXTINGUISH_THE_FLAMES,
                            ))
                            .await?;
                        } else if menu == 1 {
                            Box::pin(LegendsQuestUngadulu::ungadulu_wall_dialogue(
                                cx,
                                player,
                                n,
                                Ungadulu::WHO_ARE_YOU,
                            ))
                            .await?;
                        }
                    }
                    4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | -1 => {
                        LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, n, -1).await?;
                    }
                    _ => {}
                }
            }
            match c_id {
                Ungadulu::EXTINGUISH_THE_FLAMES => {
                    npcsay(cx, Some(player), n, &["Please don't try to extinguish..."]).await?;
                    n = changenpc(cx, n, NpcId::EVIL_UNGADULU.id(), true)?;
                    npcsay(cx, Some(player), n, &["Yes, douse the flames with water, pure water...foo..."]).await?;
                    delay_none(cx).await?;
                    n = changenpc(cx, n, NpcId::UNGADULU.id(), true)?;
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &[
                            "Please, leave now...don't listen to me...",
                            "I beg you,leave now, don't touch the flames...",
                        ],
                    )
                    .await?;
                    let opt: i32 = multi(cx, player, n, &["Where do I get pure water from ?", "Who are you?"]).await?;
                    if opt == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_wall_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::WHERE_DO_I_GET_PURE_WATER_FROM,
                        ))
                        .await?;
                    } else if opt == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_wall_dialogue(cx, player, n, Ungadulu::WHO_ARE_YOU))
                            .await?;
                    }
                }
                Ungadulu::WHO_ARE_YOU => {
                    npcsay(
                        cx,
                        Some(player),
                        n,
                        &["I am Ungadulu,trapped here many years now...", "Leave these caves and save yourself..."],
                    )
                    .await?;
                    n = changenpc(cx, n, NpcId::EVIL_UNGADULU.id(), true)?;
                    npcsay(cx, Some(player), n, &["Wait...get pure water from the pool...above lands..."]).await?;
                    delay_none(cx).await?;
                    n = changenpc(cx, n, NpcId::UNGADULU.id(), true)?;
                    npcsay(cx, Some(player), n, &["Please Bwana, don't listen to me...run, save yourself..."]).await?;
                    let menu: i32 =
                        multi(cx, player, n, &["How can I extinguish the flames?", "Where do I get pure water from ?"])
                            .await?;
                    if menu == 0 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_wall_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::EXTINGUISH_THE_FLAMES,
                        ))
                        .await?;
                    } else if menu == 1 {
                        Box::pin(LegendsQuestUngadulu::ungadulu_wall_dialogue(
                            cx,
                            player,
                            n,
                            Ungadulu::WHERE_DO_I_GET_PURE_WATER_FROM,
                        ))
                        .await?;
                    }
                }
                Ungadulu::WHERE_DO_I_GET_PURE_WATER_FROM => {
                    npcsay(cx, Some(player), n, &["Please, leave now..."]).await?;
                    n = changenpc(cx, n, NpcId::EVIL_UNGADULU.id(), true)?;
                    npcsay(cx, Some(player), n, &["...from the above lands...hurry and release me..."]).await?;
                    n = changenpc(cx, n, NpcId::UNGADULU.id(), true)?;
                    npcsay(cx, Some(player), n, &["Leave here, please, go...now..."]).await?;
                    n = changenpc(cx, n, NpcId::EVIL_UNGADULU.id(), true)?;
                    npcsay(cx, Some(player), n, &["Hurry, Vacu, the heat kills me...ha ha ha"]).await?;
                    n = changenpc(cx, n, NpcId::UNGADULU.id(), true)?;
                    player.message(cx, Some("The Shaman throws himself down on the floor and starts shaking."))?;
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 2 {
                        player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST, 3)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}
impl AttackNpcTrigger for LegendsQuestUngadulu {
    fn block_attack_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::UNGADULU.id()) || (n.get_id(cx)? == NpcId::EVIL_UNGADULU.id()));
    }
    fn on_attack_npc<'a>(&'a self, cx: &'a Cx, player: Player, affectedmob: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if affectedmob.get_id(cx)? == NpcId::UNGADULU.id() {
                player.message(cx, Some("You feel a strange force coming over you..."))?;
                player.message(cx, Some("You feel weakened...."))?;
                player.get_skills(cx)?.set_level(cx, skill::attack(cx)?.id(cx)?, 0)?;
                player.get_skills(cx)?.set_level(cx, skill::strength(cx)?.id(cx)?, 0)?;
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 9)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == (-1))
                {
                    mes(cx, &["The Shaman casts a debilitating spell on you.."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["You're sent reeling backwards through the flames.."])?;
                    delay(cx, 2).await?;
                    player.teleport(cx, 454, 3702)?;
                    player.damage(cx, 5)?;
                    npcsay(cx, Some(player), Some(affectedmob), &["Think twice in future before attacking me.."])
                        .await?;
                    say(cx, Some(player), Some(affectedmob), &["Ughhh!"]).await?;
                    return Ok(());
                }
                player.start_combat(cx, Some(affectedmob.into()))?;
            } else if affectedmob.get_id(cx)? == NpcId::EVIL_UNGADULU.id() {
                player.message(cx, Some("A strange power stops you from attacking the Shaman."))?;
                LegendsQuestUngadulu::evil_ungadulu(cx, player, Some(affectedmob)).await?;
            }
            Ok(())
        })
    }
}
impl EscapeNpcTrigger for LegendsQuestUngadulu {
    fn block_escape_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::UNGADULU.id());
    }
    fn on_escape_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::UNGADULU.id() {
                n.reset_combat_event(cx)?;
                npc_walk_from_player(cx, player, Some(n))?;
                delay_none(cx).await?;
                npcsay(cx, Some(player), Some(n), &["Run then....run away....", "Save yourself...."]).await?;
                player.get_skills(cx)?.set_level(
                    cx,
                    skill::attack(cx)?.id(cx)?,
                    (player.get_skills(cx)?.get_max_stat(cx, skill::attack(cx)?.id(cx)?)? - 19)
                        + player.get_skills(cx)?.get_level(cx, skill::attack(cx)?.id(cx)?)?,
                )?;
                player.get_skills(cx)?.set_level(
                    cx,
                    skill::strength(cx)?.id(cx)?,
                    (player.get_skills(cx)?.get_max_stat(cx, skill::strength(cx)?.id(cx)?)? - 19)
                        + player.get_skills(cx)?.get_level(cx, skill::strength(cx)?.id(cx)?)?,
                )?;
                player.message(cx, Some("Strangely, you start to feel better."))?;
            }
            Ok(())
        })
    }
}
impl PlayerRangeNpcTrigger for LegendsQuestUngadulu {
    fn block_player_range_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::UNGADULU.id()) || (n.get_id(cx)? == NpcId::EVIL_UNGADULU.id()));
    }
    fn on_player_range_npc<'a>(&'a self, cx: &'a Cx, player: Player, affectedmob: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if affectedmob.get_id(cx)? == NpcId::UNGADULU.id() {
                player.message(cx, Some("You feel a strange force coming over you..."))?;
                player.message(cx, Some("You feel weakened...."))?;
                player.get_skills(cx)?.set_level(cx, skill::attack(cx)?.id(cx)?, 0)?;
                player.get_skills(cx)?.set_level(cx, skill::strength(cx)?.id(cx)?, 0)?;
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 9)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == (-1))
                {
                    mes(cx, &["The Shaman casts a debilitating spell on you.."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["You're sent reeling backwards through the flames.."])?;
                    delay(cx, 2).await?;
                    player.teleport(cx, 454, 3702)?;
                    player.damage(cx, 5)?;
                    npcsay(cx, Some(player), Some(affectedmob), &["Think twice in future before attacking me.."])
                        .await?;
                    say(cx, Some(player), Some(affectedmob), &["Ughhh!"]).await?;
                    return Ok(());
                }
                player.start_combat(cx, Some(affectedmob.into()))?;
            } else if affectedmob.get_id(cx)? == NpcId::EVIL_UNGADULU.id() {
                player.message(cx, Some("A strange power stops you from attacking the Shaman."))?;
                LegendsQuestUngadulu::evil_ungadulu(cx, player, Some(affectedmob)).await?;
            }
            Ok(())
        })
    }
}
impl SpellNpcTrigger for LegendsQuestUngadulu {
    fn block_spell_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::UNGADULU.id()) || (n.get_id(cx)? == NpcId::EVIL_UNGADULU.id()));
    }
    fn on_spell_npc<'a>(&'a self, cx: &'a Cx, player: Player, affectedmob: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if affectedmob.get_id(cx)? == NpcId::UNGADULU.id() {
                player.message(cx, Some("You feel a strange force coming over you..."))?;
                player.message(cx, Some("You feel weakened...."))?;
                player.get_skills(cx)?.set_level(cx, skill::attack(cx)?.id(cx)?, 0)?;
                player.get_skills(cx)?.set_level(cx, skill::strength(cx)?.id(cx)?, 0)?;
                player.message(cx, Some("The spell fizzles and dies..."))?;
                player.message(cx, Some("Some sort of magical effect seems to be protecting the Shaman."))?;
                return Ok(());
            } else if affectedmob.get_id(cx)? == NpcId::EVIL_UNGADULU.id() {
                player.message(cx, Some("A strange power stops you from attacking the Shaman."))?;
                LegendsQuestUngadulu::evil_ungadulu(cx, player, Some(affectedmob)).await?;
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for LegendsQuestUngadulu {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::UNGADULU.id()) || (n.get_id(cx)? == NpcId::EVIL_UNGADULU.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::UNGADULU.id() {
                LegendsQuestUngadulu::ungadulu_talk_to_dialogue(cx, player, Some(n), -1).await?;
            } else if n.get_id(cx)? == NpcId::EVIL_UNGADULU.id() {
                LegendsQuestUngadulu::evil_ungadulu(cx, player, Some(n)).await?;
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for LegendsQuestUngadulu {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::UNGADULU.id())
            && (((item.get_catalog_id(cx)? == ItemId::BOOKING_OF_BINDING.id())
                || (item.get_catalog_id(cx)? == ItemId::GLOWING_DARK_DAGGER.id()))
                || (item.get_catalog_id(cx)? == ItemId::DARK_DAGGER.id())));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (npc.get_id(cx)? == NpcId::UNGADULU.id()) && (item.get_catalog_id(cx)? == ItemId::DARK_DAGGER.id()) {
                // NOT KILLED VIEYLDY - dark dagger
                mes_npc_strs(cx, Some(npc), &["You hand the dagger over to the Shaman."])?;
                delay(cx, 2).await?;
                mes_npc_strs(cx, Some(npc), &["The Shaman's face turns pale..."])?;
                delay(cx, 2).await?;
                if player.get_cache(cx)?.has_key(cx, Some("killed_viyeldi"))? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "Oh dear Bwana, I sense something terrible has happened.",
                            "This dagger is a portent of some evil action...",
                            "Please, reveal to me anything that you have done",
                            "so that I might understand this better.",
                        ],
                    )
                    .await?;
                    let killed: i32 =
                        multi(cx, player, Some(npc), &["I've killed Viyeldi.", "Er, I can't think of anything."])
                            .await?;
                    if killed == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &[
                                "Poor Viyeldi',",
                                "He was the guardian of the dead hero's that protected the source.",
                                "Their tormented spirits will now be at the beck and",
                                "call of the one who gave you the dagger.",
                            ],
                        )
                        .await?;
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::HOLY_FORCE_SPELL.id(),
                            Some(false),
                        )? {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Take the Holy Force spell I gave you and pray that you",
                                    "can defeat this spirit before it's too late.",
                                ],
                            )
                            .await?;
                        } else {
                            give(cx, Some(player), ItemId::HOLY_FORCE_SPELL.id(), 1)?;
                            mes_npc_strs(cx, Some(npc), &["The wizened old Shaman hands over a piece of paper."])?;
                            delay(cx, 2).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Take this spell and pray that you can defeat",
                                    "this evil spirit before it's too late.",
                                    "The spell will force the spirit to reveal its true self.",
                                    "And it will also be vulerable to normal attacks.",
                                ],
                            )
                            .await?;
                        }
                    } else if killed == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Well, that is strange...", "I sense a growing evil power since you visited the caves."],
                        )
                        .await?;
                        player.message(cx, Some("The Wizened old Shaman mutters to himself and wanders off."))?;
                    }
                    return Ok(());
                }
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "This dagger has been made for one purpose only...",
                        "Praise the gods that you brought it to me.",
                        "I can make you a spell with this item which will force the spirit",
                        "to reveal its true self.",
                        "Once activated, you will be able to attack it like",
                        "a normal creature.",
                    ],
                )
                .await?;
                // The dagger may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                give(cx, Some(player), ItemId::HOLY_FORCE_SPELL.id(), 1)?;
                mes_npc_strs(cx, Some(npc), &["The Shaman takes the dagger and gives you a folded piece of paper."])?;
                delay(cx, 2).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Use this spell on the Spirit.",
                        "It will force the spirit to show it's true self.",
                        "And it will also be vulerable to normal attacks.",
                    ],
                )
                .await?;
            } else if (npc.get_id(cx)? == NpcId::UNGADULU.id())
                && (item.get_catalog_id(cx)? == ItemId::GLOWING_DARK_DAGGER.id())
            {
                // KILLED VIYELDI - glowing dark dagger
                mes_npc_strs(cx, Some(npc), &["You hand the dagger over to the Shaman."])?;
                delay(cx, 2).await?;
                mes_npc_strs(cx, Some(npc), &["The Shaman's face turns pale..."])?;
                delay(cx, 2).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Oh dear Bwana.",
                        "Poor Viyeldi's spirit is trapped inside this weapon.",
                        "No doubt the evil spirit that told you to kill Viyeldi,",
                        "is planning to use it for some vile purpose.",
                        "I will try to release Viyeldi's spirit from the dagger.",
                        "Here, you take this spell...",
                    ],
                )
                .await?;
                // The dagger may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                give(cx, Some(player), ItemId::HOLY_FORCE_SPELL.id(), 1)?;
                mes_npc_strs(cx, Some(npc), &["The Shaman takes the dagger and gives you a folded piece of paper."])?;
                delay(cx, 2).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Use this spell on the Spirit.",
                        "It will force the spirit to show it's true self.",
                        "And it will also be vulerable to normal attacks.",
                    ],
                )
                .await?;
            } else if (npc.get_id(cx)? == NpcId::UNGADULU.id())
                && (item.get_catalog_id(cx)? == ItemId::BOOKING_OF_BINDING.id())
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 3 {
                    mes_npc_strs(cx, Some(npc), &["You open the book of binding in front of Ungadulu."])?;
                    delay(cx, 3).await?;
                    mes_npc_strs(cx, Some(npc), &["A blinding light fills the room..."])?;
                    delay(cx, 2).await?;
                    mes_npc_strs(cx, Some(npc), &["A supernatural light falls on Ungadulu..."])?;
                    delay(cx, 2).await?;
                    mes_npc_strs(cx, Some(npc), &["And a mighty demon forms in front of you..."])?;
                    delay(cx, 2).await?;
                    let nez: Option<Npc> = addnpc_i32_i32_i32_i32_player(
                        cx,
                        NpcId::NEZIKCHENED.id(),
                        npc.get_x(cx)?,
                        npc.get_y(cx)?,
                        TimeUnit::SECONDS.to_millis(cx, 500)? as i32,
                        player,
                    )?;
                    if nez.is_some() {
                        npcsay(
                            cx,
                            Some(player),
                            nez,
                            &["Curse you foul intruder...your faith will help you little here."],
                        )
                        .await?;
                        nn(&nez)?.start_combat(cx, Some(player.into()))?;
                        player.get_skills(cx)?.set_level(
                            cx,
                            skill::prayer(cx)?.id(cx)?,
                            ((player.get_skills(cx)?.get_level(cx, skill::prayer(cx)?.id(cx)?)? as f64) / 4.0).ceil()
                                as i32,
                        )?;
                        mes(cx, &["A sense of hopelessness fills your body..."])?;
                        delay(cx, 2).await?;
                        npcsay(
                            cx,
                            Some(player),
                            nez,
                            &["'Ere near to death ye comes now that ye has meddled in my dealings.."],
                        )
                        .await?;
                        if player.get_cache(cx)?.has_key(cx, Some("holy_water_neiz"))? {
                            player.message(cx, Some("The holy water starts smoking on the Demons skin..."))?;
                            npcsay(cx, Some(player), nez, &["Ahhhrhhhhhghhhh...it burns....."]).await?;
                            // silverlight effect may also be present
                            for i in 0..3 {
                                let current_stat: i32 = npc.get_skills(cx)?.get_level(cx, i)?;
                                let new_stat: i32 = current_stat - (((current_stat as f64) * 0.15) as i32);
                                npc.get_skills(cx)?.set_level(cx, i, new_stat)?;
                            }
                        }
                    }
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Ha, ha ha! There's no need to use that on me any more...", "I'm cured now, remember..."],
                    )
                    .await?;
                }
            }
            Ok(())
        })
    }
}
pub struct Ungadulu {
    me: Weak<Ungadulu>,
}
impl Ungadulu {
    pub const EXTINGUISH_THE_FLAMES: i32 = 0;
    pub const WHO_ARE_YOU: i32 = 1;
    pub const WHERE_DO_I_GET_PURE_WATER_FROM: i32 = 2;
    pub const HOW_DO_I_GET_OUT_OF_HERE: i32 = 3;
    pub const WHAT_WILL_YOU_DO_NOW: i32 = 4;
    pub const COLLECT_SOME_YOMMI_SEEDS_FOR_GUJUO: i32 = 5;
    pub const HOW_DO_I_GROW_THE_YOMMI_TREE: i32 = 6;
    pub const WHAT_DO_YOU_KNOW_ABOUT_THE_PURE_WATER: i32 = 7;
    pub const WHERE_DO_I_PLANT_THE_SEEDS: i32 = 8;
    pub const I_HAVE_GERMINATED_THE_SEEDS: i32 = 9;
    pub const I_NEED_MORE_YOMMI_TREE_SEEDS: i32 = 10;
    pub const WHERE_CAN_I_GET_MORE_PURE_WATER: i32 = 11;
    pub const THE_MAGIC_POOL_HAS_DRIED_UP: i32 = 12;
    pub const I_AM_ON_A_QUEST_TO_GET_MORE_PURE_WATER: i32 = 13;
    pub const WHAT_DO_YOU_KNOW_ABOUT_THE_SOURCE_OF_THE_SACRED_WATER: i32 = 14;
    pub const I_HAVE_KILLED_VIYELDI: i32 = 15;
    pub const I_MET_A_SPIRIT_IN_THE_VIYELDI_CAVES: i32 = 16;
    pub const THE_SPIRIT_TOLD_ME_TO_KILL_VIYELDI: i32 = 17;
    pub const DO_YOU_KNOW_ANYTHING_ABOUT_DAGGERS: i32 = 18;
    pub const I_HAVE_KILLED_THE_SPIRIT: i32 = 19;
    pub const I_HAVE_GOT_THE_WATER: i32 = 20;
    pub const WHAT_DO_I_DO_NOW: i32 = 21;
    pub const OK_THANKS: i32 = 22;
    pub const MADE_TOTEM_POLE: i32 = 23;
    pub const WHAT_DO_TOTEM_POLE: i32 = 24;
    pub const KILLED_DEMON_AGAIN: i32 = 25;
    pub const REPLACED_EVIL_TOTEM: i32 = 26;
    pub fn new(cx: &Cx) -> Result<Rc<Ungadulu>> {
        Ok(Rc::new_cyclic(|me| Ungadulu { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Ungadulu> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
