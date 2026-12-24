// Translated from fastrsc/content/plugins/authentic/quests/free/PrinceAliRescue.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::changenpc;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::do_door;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_bound_trigger::UseBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct PrinceAliRescue {
    me: Weak<PrinceAliRescue>,
}
impl PrinceAliRescue {
    pub fn new(cx: &Cx) -> Result<Rc<PrinceAliRescue>> {
        Ok(Rc::new_cyclic(|me| PrinceAliRescue { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<PrinceAliRescue> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn hassan_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        match player.get_quest_stage_quest_interface(cx, self.rc())? {
            0 => {
                npcsay(cx, Some(player), Some(n), &["Greetings. I am Hassan, Chancellor to the Emir of Al Kharid"])
                    .await?;
                let choice: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "Can I help you? You must need some help here in the desert.",
                        "Its just too hot here. How can you stand it?",
                        "Do you mind if I just kill your Warriors?",
                    ],
                )
                .await?;
                //do not send over
                if choice == 0 {
                    say(cx, Some(player), Some(n), &["Can I help you? You must need some help here in the desert."])
                        .await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I need the services of someone, yes.",
                            "If you are interested, see the spymaster, Osman",
                            "I manage the finances here. come to me when you need payment",
                        ],
                    )
                    .await?;
                    player.update_quest_stage_quest_interface_i32(cx, self.rc(), 1)?; // yepp
                } else if choice == 1 {
                    say(cx, Some(player), Some(n), &["Its just too hot here. How can you stand it?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "We manage, in our humble way. We are a wealthy town",
                            "And we have water. It cures many thirsts",
                        ],
                    )
                    .await?;
                    player.message(cx, Some("The chancellor hands you some water"))?;
                    give(cx, Some(player), ItemId::BUCKET_OF_WATER.id(), 1)?;
                } else if choice == 2 {
                    say(cx, Some(player), Some(n), &["Do you mind if I just kill your warriors?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "You are welcome. They are not expensive.",
                            "We have them here to stop the elite guard being bothered",
                            "They are a little harder to kill.",
                        ],
                    )
                    .await?;
                }
            }
            1 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Have you found the spymaster, Osman, Yet?",
                        "You cannot proceed in your task without reporting to him",
                    ],
                )
                .await?;
            }
            2 => {
                if !player.get_cache(cx)?.has_key(cx, Some("key_made"))? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I understand the Spymaster has hired you",
                            "I will pay the reward only when the Prince is rescued",
                            "I can pay some expenses once the spymaster approves it",
                        ],
                    )
                    .await?;
                } else {
                    if !player.get_cache(cx)?.has_key(cx, Some("pre_paid"))? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "You have proved your services useful to us",
                                "Here is 80 coins for the work you have already done",
                            ],
                        )
                        .await?;
                        mes(cx, &["The chancellor hands you 80 coins"])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::COINS.id(), 80)?;
                        player.get_cache(cx)?.store(cx, Some("pre_paid"), true)?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hello again adventurer",
                                "You have received payment for your tasks so far",
                                "No more will be paid until the Prince is rescued",
                            ],
                        )
                        .await?;
                    }
                }
            }
            3 => {
                if player.get_cache(cx)?.has_key(cx, Some("key_made"))? {
                    player.get_cache(cx)?.remove(cx, Some("key_made"))?;
                }
                if player.get_cache(cx)?.has_key(cx, Some("pre_paid"))? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "You have the eternal gratitude of the Emir for rescuing his son",
                            "I am authorised to pay you 700 coins",
                            "80 was put aside for the key. that leaves 620",
                        ],
                    )
                    .await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "You have the eternal gratitude of the Emir for rescuing his son",
                            "I am authorised to pay you 700 coins",
                        ],
                    )
                    .await?;
                }
                player.send_quest_complete(cx, self.get_quest_id(cx)?).await?;
            }
            -1 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You are a friend of the town of Al Kharid",
                        "If we have more tasks to complete, we will ask you.",
                        "Please, keep in contact. Good employees are not easy to find",
                    ],
                )
                .await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn jail_guard_dialogue(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        say(cx, Some(player), Some(n), &["Hi, who are you guarding here?"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(n),
            &["Can't say, all very secret. you should get out of here", "I am not supposed to talk while I guard"],
        )
        .await?;
        let choice: i32 = multi(
            cx,
            player,
            Some(n),
            &["Hey, chill out, I won't cause you trouble", "I had better leave, I don't want trouble"],
        )
        .await?;
        if choice == 0 {
            say(cx, Some(player), Some(n), &["I was just wondering what you do to relax"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["You never relax with these people, but its a good career for a young man"],
            )
            .await?;
        } else if choice == 1 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Thanks I appreciate that",
                    "Talking on duty can be punishable by having your mouth stitched up",
                    "These are tough people, no mistake",
                ],
            )
            .await?;
        }
        Ok(())
    }
    pub async fn joe_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                0 => {
                    npcsay(cx, Some(player), Some(n), &["Hi, I'm Joe, door guard for Lady Keli"]).await?;
                    say(cx, Some(player), Some(n), &["Hi, who are you guarding here?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Can't say, all very secret. you should get out of here",
                            "I am not supposed to talk while I guard",
                        ],
                    )
                    .await?;
                    let choice: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &[
                            "Hey, chill out, I won't cause you trouble",
                            "Tell me about the life of a guard",
                            "What did you want to be when you were a boy",
                            "I had better leave, I don't want trouble",
                        ],
                    )
                    .await?;
                    //do not send over
                    if choice == 0 {
                        say(cx, Some(player), Some(n), &["Hey, chill out, I won't cause you trouble"]).await?;
                        Box::pin(self.joe_dialogue(cx, player, n, Joe::CHILL)).await?;
                    } else if choice == 1 {
                        say(cx, Some(player), Some(n), &["Tell me about the life of a guard"]).await?;
                        Box::pin(self.joe_dialogue(cx, player, n, Joe::LIFE)).await?;
                    } else if choice == 2 {
                        say(cx, Some(player), Some(n), &["What did you want to be when you were a boy?"]).await?;
                        Box::pin(self.joe_dialogue(cx, player, n, Joe::BOY)).await?;
                    } else if choice == 3 {
                        say(cx, Some(player), Some(n), &["I had better leave, I don't want trouble"]).await?;
                        Box::pin(self.joe_dialogue(cx, player, n, Joe::BETTERLEAVE)).await?;
                    }
                }
                2 => {
                    if player.get_cache(cx)?.has_key(cx, Some("joe_is_drunk"))? {
                        npcsay(cx, Some(player), Some(n), &["Halt. Who goes there?"]).await?;
                        say(cx, Some(player), Some(n), &["Hello friend, i am just rescuing the prince, is that ok?"])
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Thatsh a funny joke. You are lucky i am shober", "Go in peace, friend"],
                        )
                        .await?;
                        return Ok(());
                    }
                    npcsay(cx, Some(player), Some(n), &["Hi, I'm Joe, door guard for Lady Keli"]).await?;
                    say(cx, Some(player), Some(n), &["Hi, who are you guarding here?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Can't say, all very secret, you should get out of here",
                            "I am not supposed to talk while I guard",
                        ],
                    )
                    .await?;
                    let menu2: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &[
                            "I have some beer here, fancy one?",
                            "Tell me about the life of a guard",
                            "What did you want to be when you were a boy",
                            "I had better leave, I don't want trouble",
                        ],
                    )
                    .await?;
                    //do not send over
                    if menu2 == 0 {
                        say(cx, Some(player), Some(n), &["I have some beer here, fancy one?"]).await?;
                        Box::pin(self.joe_dialogue(cx, player, n, Joe::BEER)).await?;
                    } else if menu2 == 1 {
                        say(cx, Some(player), Some(n), &["Tell me about the life of a guard"]).await?;
                        Box::pin(self.joe_dialogue(cx, player, n, Joe::LIFE)).await?;
                    } else if menu2 == 2 {
                        say(cx, Some(player), Some(n), &["What did you want to be when you were a boy?"]).await?;
                        Box::pin(self.joe_dialogue(cx, player, n, Joe::BOY)).await?;
                    } else if menu2 == 3 {
                        say(cx, Some(player), Some(n), &["I had better leave, I don't want trouble"]).await?;
                        Box::pin(self.joe_dialogue(cx, player, n, Joe::BETTERLEAVE)).await?;
                    }
                }
                3 | -1 => {
                    npcsay(cx, Some(player), Some(n), &["Halt. Who goes there? Friend or foe?"]).await?;
                    say(cx, Some(player), Some(n), &["Hi friend, I am just checking out things here"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "The Prince got away, I am in trouble",
                            "I better not talk to you, they are not sure I was drunk",
                        ],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["I won't say anything, your secret is safe with me"]).await?;
                }
                _ => {}
            }
            return Ok(());
        }
        match c_id {
            Joe::BEER => {
                if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::BEER.id())? == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Ah, that would be lovely, just one now, just to wet my throat"],
                    )
                    .await?;
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Of course, it must be tough being here without a drink",
                            "Oh dear seems like I don't have any beer",
                        ],
                    )
                    .await?;
                } else if ((player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::BEER.id())? >= 1)
                    && (player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::BEER.id())? <= 2))
                {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Ah, that would be lovely, just one now, just to wet my throat"],
                    )
                    .await?;
                    say(cx, Some(player), Some(n), &["Of course, it must be tough being here without a drink"]).await?;
                    mes(cx, &["You hand a beer to the guard, he drinks it in seconds"])?;
                    delay(cx, 3).await?;
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BEER.id())?))?;
                    npcsay(cx, Some(player), Some(n), &["Thas was perfect, i cant thank you enough"]).await?;
                    say(cx, Some(player), Some(n), &["How are you? still ok. Not too drunk?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "No, I don't get drunk with only one drink",
                            "You would need a few to do that, but thanks for the beer",
                        ],
                    )
                    .await?;
                } else if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::BEER.id())? >= 3 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Ah, that would be lovely, just one now, just to wet my throat"],
                    )
                    .await?;
                    // "must", as the recordings show, a deliberate deviation (design §2, U223).
                    say(cx, Some(player), Some(n), &["Of course, it must be tough being here without a drink"]).await?;
                    // Each hand-over's beers taken with its lines and Joe's answer in the same tick,
                    // a deliberate deviation (design §2, U216). The beers may be gone by the end of the talk, the one
                    // given first coming back, a deliberate deviation (design §2, U182).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BEER.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(()); //takes 2 more after dialogue
                    }
                    mes(cx, &["You hand a beer to the guard, he drinks it in seconds"])?;
                    npcsay(cx, Some(player), Some(n), &["Thas was perfect, i cant thank you enough"]).await?;
                    say(cx, Some(player), Some(n), &["Would you care for another, my friend?"]).await?;
                    npcsay(cx, Some(player), Some(n), &["I better not, I don't want to be drunk on duty"]).await?;
                    say(cx, Some(player), Some(n), &["Here, just keep these for later, I hate to see a thirsty guard"])
                        .await?;
                    // The two beers are taken whole or the first comes back.
                    if !ifheld(cx, player, ItemId::BEER.id(), 2)? {
                        give(cx, Some(player), ItemId::BEER.id(), 1)?;
                        return Ok(());
                    }
                    for i in 0..2 {
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BEER.id())?))?;
                    }
                    mes(cx, &["You hand two more beers to the guard"])?;
                    mes(cx, &["he takes a sip of one, and then he drinks them both"])?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Franksh, that wash just what I need to shtay on guard",
                            "No more beersh, i don't want to get drunk",
                        ],
                    )
                    .await?;
                    player.message(cx, Some("The guard is drunk, and no longer a problem"))?;
                    delay(cx, 4).await?;
                    player.get_cache(cx)?.store(cx, Some("joe_is_drunk"), true)?;
                }
            }
            Joe::CHILL => {
                say(cx, Some(player), Some(n), &["I was just wondering what you do to relax"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You never relax with these people, but its a good career for a young man",
                        "And some of the shouting I rather like",
                        "RESISTANCE IS USELESS!",
                    ],
                )
                .await?;
                let choice: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "So what do you buy with these great wages?",
                        "Tell me about the life of a guard",
                        "Would you be interested in making a little more money?",
                        "I had better leave, I don't want trouble",
                    ],
                )
                .await?;
                if choice == 0 {
                    Box::pin(self.joe_dialogue(cx, player, n, Joe::BUYWITH)).await?;
                } else if choice == 1 {
                    Box::pin(self.joe_dialogue(cx, player, n, Joe::LIFE)).await?;
                } else if choice == 2 {
                    Box::pin(self.joe_dialogue(cx, player, n, Joe::MOREMONEY)).await?;
                } else if choice == 3 {
                    Box::pin(self.joe_dialogue(cx, player, n, Joe::BETTERLEAVE)).await?;
                }
            }
            Joe::BUYWITH => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Really, after working here, theres only time for a drink or three",
                        "All us guards go to the same bar, And drink ourselves stupid",
                        "Its what I enjoy these days, that fade into unconciousness",
                        "I can't resist the sight of a really cold beer",
                    ],
                )
                .await?;
                let choice1: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "Tell me about the life of a guard",
                        "What did you want to be when you were a boy",
                        "I had better leave, I don't want trouble",
                    ],
                )
                .await?;
                //do not send over
                if choice1 == 0 {
                    say(cx, Some(player), Some(n), &["Tell me about the life of a guard"]).await?;
                    Box::pin(self.joe_dialogue(cx, player, n, Joe::LIFE)).await?;
                } else if choice1 == 1 {
                    say(cx, Some(player), Some(n), &["What did you want to be when you were a boy?"]).await?;
                    Box::pin(self.joe_dialogue(cx, player, n, Joe::BOY)).await?;
                } else if choice1 == 2 {
                    say(cx, Some(player), Some(n), &["I had better leave, I don't want trouble"]).await?;
                    Box::pin(self.joe_dialogue(cx, player, n, Joe::BETTERLEAVE)).await?;
                }
            }
            Joe::MOREMONEY => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "WHAT! are you trying to bribe me?",
                        "I may not be a great guard, but I am loyal",
                        "How DARE you try to bribe me!",
                    ],
                )
                .await?;
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "No,no, you got the wrong idea, totally",
                        "I just wondered if you wanted some part-time bodyguard work",
                    ],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Oh. sorry. no, I don't need money", "As long as you were not offering me a bribe"],
                )
                .await?;
                let choice11: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "Tell me about the life of a guard",
                        "What did you want to be when you were a boy",
                        "I had better leave, I don't want trouble",
                    ],
                )
                .await?;
                //do not send over
                if choice11 == 0 {
                    say(cx, Some(player), Some(n), &["Tell me about the life of a guard"]).await?;
                    Box::pin(self.joe_dialogue(cx, player, n, Joe::LIFE)).await?;
                } else if choice11 == 1 {
                    say(cx, Some(player), Some(n), &["What did you want to be when you were a boy?"]).await?;
                    Box::pin(self.joe_dialogue(cx, player, n, Joe::BOY)).await?;
                } else if choice11 == 2 {
                    say(cx, Some(player), Some(n), &["I had better leave, I don't want trouble"]).await?;
                    Box::pin(self.joe_dialogue(cx, player, n, Joe::BETTERLEAVE)).await?;
                }
            }
            Joe::LIFE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well, the hours are good.....",
                        ".... But most of those hours are a drag",
                        "If only I had spent more time in Knight school when I was a young boy",
                        "Maybe I wouldn't be here now, scared of Keli",
                    ],
                )
                .await?;
                let choice2: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "Hey chill out, I won't cause you trouble",
                        "What did you want to be when you were a boy",
                        "I had better leave, I don't want trouble",
                    ],
                )
                .await?;
                //do not send over
                if choice2 == 0 {
                    say(cx, Some(player), Some(n), &["Hey chill out, I won't cause you trouble"]).await?;
                    Box::pin(self.joe_dialogue(cx, player, n, Joe::CHILL)).await?;
                } else if choice2 == 1 {
                    say(cx, Some(player), Some(n), &["What did you want to be when you were a boy?"]).await?;
                    Box::pin(self.joe_dialogue(cx, player, n, Joe::BOY)).await?;
                } else if choice2 == 2 {
                    say(cx, Some(player), Some(n), &["I had better leave, I don't want trouble"]).await?;
                    Box::pin(self.joe_dialogue(cx, player, n, Joe::BETTERLEAVE)).await?;
                }
            }
            Joe::BOY => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well, I loved to sit by the lake, with my toes in the water",
                        "And shoot the fish with my bow and arrow",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["That was a strange hobby for a little boy"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["It kept us from goblin hunting, which was what most boys did", "What are you here for?"],
                )
                .await?;
                let choice3: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "Chill out, I won't cause you trouble",
                        "Tell me about the life of a guard",
                        "I had better leave, I don't want trouble",
                    ],
                )
                .await?;
                //do not send over
                if choice3 == 0 {
                    say(cx, Some(player), Some(n), &["Hey, chill out, I won't cause you trouble"]).await?;
                    Box::pin(self.joe_dialogue(cx, player, n, Joe::CHILL)).await?;
                } else if choice3 == 1 {
                    say(cx, Some(player), Some(n), &["Tell me about the life of a guard"]).await?;
                    Box::pin(self.joe_dialogue(cx, player, n, Joe::LIFE)).await?;
                } else if choice3 == 2 {
                    say(cx, Some(player), Some(n), &["I had better leave, I don't want trouble"]).await?;
                    Box::pin(self.joe_dialogue(cx, player, n, Joe::BETTERLEAVE)).await?;
                }
            }
            Joe::BETTERLEAVE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Thanks I appreciate that",
                        "Talking on duty can be punishable by having your mouth stitched up",
                        "These are tough people, no mistake",
                    ],
                )
                .await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn keli_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                0 | 1 | 2 => {
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["Are you the famous Lady Keli?", "Leader of the toughest gang of mercenary killers around?"],
                    )
                    .await?;
                    npcsay(cx, Some(player), Some(n), &["I am Keli, you have heard of me then"]).await?;
                    let choice: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "Heard of you? you are famous in Runescape!",
                            "I have heard a little, but I think Katrine is tougher",
                            "I have heard rumours that you kill people",
                            "No I have never really heard of you",
                        ],
                    )
                    .await?;
                    if choice == 0 {
                        Box::pin(self.keli_dialogue(cx, player, n, Keli::FAMOUS)).await?;
                    } else if choice == 1 {
                        Box::pin(self.keli_dialogue(cx, player, n, Keli::KATRINE)).await?;
                    } else if choice == 2 {
                        Box::pin(self.keli_dialogue(cx, player, n, Keli::KILLPEOPLE)).await?;
                    } else if choice == 3 {
                        Box::pin(self.keli_dialogue(cx, player, n, Keli::NEVERHEARD)).await?;
                    }
                }
                3 | -1 => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "You tricked me, and tied me up",
                            "You should not stay here if you want to remain alive",
                            "Guards! Guards! Kill this stranger",
                        ],
                    )
                    .await?;
                }
                _ => {}
            }
        }
        match c_id {
            Keli::FAMOUS => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Thats very kind of you to say. Reputations are not easily earnt",
                        "I have managed to succeed where many fail",
                    ],
                )
                .await?;
                let choice: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "I think Katrine is still tougher",
                        "What is your latest plan then?",
                        "You must have trained a lot for this work",
                        "I should not disturb someone as tough as you",
                    ],
                )
                .await?;
                if choice == 0 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::KATRINE)).await?;
                } else if choice == 1 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::PLAN)).await?;
                } else if choice == 2 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::TRAINED)).await?;
                } else if choice == 3 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::NOT_DISTURB)).await?;
                }
            }
            Keli::KATRINE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well you can think that all you like",
                        "I know those blackarm cowards dare not leave the city",
                        "Out here, I am toughest. You can tell them that!",
                        "Now get out of my sight, before I call my guards",
                    ],
                )
                .await?;
            }
            Keli::NOT_DISTURB => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I need to do a lot of work, goodbye",
                        "When you get a little tougher, maybe I will give you a job",
                    ],
                )
                .await?;
            }
            Keli::PLAN => {
                say(cx, Some(player), Some(n), &["Of course, you need not go into specific details"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well, I can tell you, I have a valuable prisoner here in my cells",
                        "I can expect a high reward to be paid very soon for this guy",
                        "I can't tell you who he is, but he is a lot colder now",
                    ],
                )
                .await?;
                let choice2: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "Ah, I see. You must have been very skilful",
                        "Thats great, are you sure they will pay?",
                        "Can you be sure they will not try to get him out?",
                        "I should not disturb someone as tough as you",
                    ],
                )
                .await?;
                if choice2 == 0 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::SKILLFUL)).await?;
                } else if choice2 == 1 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::GREAT)).await?;
                } else if choice2 == 2 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::BESURE)).await?;
                } else if choice2 == 3 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::NOT_DISTURB)).await?;
                }
            }
            Keli::SKILLFUL => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Yes, I did most of the work, we had to grab the Pr...",
                        "er, we had to grab him under cover of ten of his bodyguards",
                        "It was a stronke of genius",
                    ],
                )
                .await?;
                let choice3: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "Are you sure they will pay?",
                        "Can you be sure they will not try to get him out?",
                        "I should not disturb someone as tough as you",
                    ],
                )
                .await?;
                if choice3 == 0 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::GREAT)).await?;
                } else if choice3 == 1 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::BESURE)).await?;
                } else if choice3 == 2 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::NOT_DISTURB)).await?;
                }
            }
            Keli::GREAT => {
                npcsay(cx, Some(player), Some(n), &["They will pay, or we will cut his hair off and send it to them"])
                    .await?;
                say(cx, Some(player), Some(n), &["Don't you think that something tougher, maybe cut his finger off?"])
                    .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Thats a good idea, I could use talented people like you",
                        "I may call on you if I need work doing",
                    ],
                )
                .await?;
                let choice4: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "You must have been very skilful",
                        "Can you be sure they will not try to get him out?",
                        "I should not disturb someone as tough as you",
                    ],
                )
                .await?;
                if choice4 == 0 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::SKILLFUL)).await?;
                } else if choice4 == 1 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::BESURE)).await?;
                } else if choice4 == 2 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::NOT_DISTURB)).await?;
                }
            }
            Keli::BESURE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "There is no way to release him",
                        "The only key to the door is on a chain around my neck",
                        "And the locksmith who made the lock,",
                        "died suddenly when he had finished",
                        "There is not another key like this in the world",
                    ],
                )
                .await?;
                let choice5: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "Could I see the key please",
                        "That is a good way to keep secrets",
                        "I should not disturb someone as tough as you",
                    ],
                )
                .await?;
                //do not send over
                if choice5 == 0 {
                    say(cx, Some(player), Some(n), &["Could I see the key please, just for a moment"]).await?;
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::KEYPLEASE)).await?;
                } else if choice5 == 1 {
                    say(cx, Some(player), Some(n), &["That is a good way to keep secrets"]).await?;
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::SECRETS)).await?;
                } else if choice5 == 2 {
                    say(cx, Some(player), Some(n), &["I should not disturb someone as tough as you"]).await?;
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::NOT_DISTURB)).await?;
                }
            }
            Keli::KEYPLEASE => {
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "It would be something I can tell my grandchildren",
                        "When you are even more famous than you are now",
                    ],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "As you put it that way, I am sure you can see it",
                        "You cannot steal the key, it is on an Adamantite chain",
                        "I cannot see the harm",
                    ],
                )
                .await?;
                player.message(cx, Some("Keli shows you a small key on a stronglooking chain"))?;
                if (player.get_quest_stage_quest_interface(cx, self.rc())? == 2)
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SOFT_CLAY.id(), Some(false))?
                {
                    let menu1: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["Could I touch the key for a moment please", "I should not disturb someone as tough as you"],
                    )
                    .await?;
                    //do not send over
                    if menu1 == 0 {
                        say(cx, Some(player), Some(n), &["Could I touch the key a moment please"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Only for a moment then"]).await?;
                        // Both lines, the clay, the print and the thanks in one tick,
                        // a deliberate deviation (design §2, U216).
                        mes(cx, &["You put a piece of your soft clay in your hand"])?;
                        mes(cx, &["As you touch the key, you take an imprint of it"])?;
                        // The soft clay may be gone by the end of the touch, a deliberate deviation (design §2, U179).
                        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SOFT_CLAY.id())?))?
                            == ((-1) as i64)
                        {
                            return Ok(());
                        }
                        give(cx, Some(player), ItemId::KEYPRINT.id(), 1)?;
                        say(cx, Some(player), Some(n), &["Thankyou so much, you are too kind, o great Keli"]).await?;
                        npcsay(cx, Some(player), Some(n), &["You are welcome, run along now, I am very busy"]).await?;
                    } else if menu1 == 1 {
                        say(cx, Some(player), Some(n), &["I should not disturb someone as tough as you"]).await?;
                        Box::pin(self.keli_dialogue(cx, player, n, Keli::NOT_DISTURB)).await?;
                    }
                } else {
                    npcsay(cx, Some(player), Some(n), &["There, run along now, I am very busy"]).await?;
                }
            }
            Keli::SECRETS => {
                npcsay(cx, Some(player), Some(n), &["It is the best way I know", "Dead men tell no tales"]).await?;
                say(cx, Some(player), Some(n), &["I am glad I know none of your secrets, Keli"]).await?;
            }
            Keli::TRAINED => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I have used a sword since I was a small girl",
                        "I stabbed three people before I was 6 years old",
                    ],
                )
                .await?;
                let choice6: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "What is your latest plan then?",
                        "You must have trained a lot for this work",
                        "I think Katrine is still tougher",
                    ],
                )
                .await?;
                if choice6 == 0 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::PLAN)).await?;
                } else if choice6 == 1 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::TRAINED)).await?;
                } else if choice6 == 2 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::KATRINE)).await?; // this is long
                }
            }
            Keli::KILLPEOPLE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Theres always someone ready to spread rumours",
                        "I heard a rumour the other day, that some men are wearing skirts",
                        "If one of my men wore a skirt, he would wish he hadn't",
                    ],
                )
                .await?;
                let choice7: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "I think Katrine is still tougher",
                        "What is your latest plan then?",
                        "You must have trained a lot for this work",
                        "I should not disturb someone as tough as you",
                    ],
                )
                .await?;
                if choice7 == 0 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::KATRINE)).await?;
                } else if choice7 == 1 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::PLAN)).await?;
                } else if choice7 == 2 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::TRAINED)).await?;
                } else if choice7 == 3 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::NOT_DISTURB)).await?;
                }
            }
            Keli::NEVERHEARD => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You must be new to this land then",
                        "EVERYONE knows of Lady Keli and her prowess with the sword",
                    ],
                )
                .await?;
                let choice8: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "No, still doesn't ring a bell",
                        "Yes, of course I have heard of you",
                        "You must have trained a lot for this work",
                        "I should not disturb someone as tough as you",
                    ],
                )
                .await?;
                //do not send over
                if choice8 == 0 {
                    say(cx, Some(player), Some(n), &["No, your name still doesn't ring a bell"]).await?;
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::NOBELL)).await?;
                } else if choice8 == 1 {
                    say(cx, Some(player), Some(n), &["The great Lady Keli, of course I have heard of you"]).await?;
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::OFCOURSE)).await?;
                } else if choice8 == 2 {
                    say(cx, Some(player), Some(n), &["You must have trained a lot for this work"]).await?;
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::TRAINED)).await?;
                } else if choice8 == 3 {
                    say(cx, Some(player), Some(n), &["I should not disturb someone as tough as you"]).await?;
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::NOT_DISTURB)).await?;
                }
            }
            Keli::NOBELL => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Well, you know of me now", "I will ring your bell if you do not show respect"],
                )
                .await?;
                let choice9: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "I do not show respect to killers and hoodlums",
                        "You must have trained a lot for this work",
                        "I should not disturb someone as tough as you, great lady",
                    ],
                )
                .await?;
                if choice9 == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "You should, you really should",
                            "I am wealthy enough to place a bounty on your head",
                            "Or just remove your head myself",
                            "Now go, I am busy, too busy to fight a would-be hoodlum",
                        ],
                    )
                    .await?;
                } else if choice9 == 1 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::TRAINED)).await?;
                } else if choice9 == 2 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::NOT_DISTURB)).await?;
                }
            }
            Keli::OFCOURSE => {
                say(cx, Some(player), Some(n), &["You are famous in Runescape!"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Thats very kind of you to say. Reputations are not easily earnt",
                        "I have managed to succeed where many fail",
                    ],
                )
                .await?;
                let menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "I think Katrine is still tougher",
                        "What is your latest plan then?",
                        "You must have trained a lot for this work",
                        "I should not disturb someone as tough as you",
                    ],
                )
                .await?;
                if menu == 0 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::KATRINE)).await?;
                } else if menu == 1 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::PLAN)).await?;
                } else if menu == 2 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::TRAINED)).await?;
                } else if menu == 3 {
                    Box::pin(self.keli_dialogue(cx, player, n, Keli::NOT_DISTURB)).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn leela_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                0 | 1 => {
                    say(cx, Some(player), Some(n), &["What are you waiting here for"]).await?;
                    npcsay(cx, Some(player), Some(n), &["That is no concern of yours, adventurer"]).await?;
                }
                2 => {
                    if (player.get_cache(cx)?.has_key(cx, Some("joe_is_drunk"))?)
                        && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BRONZE_KEY.id(), Some(false))?
                    {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Great! The guard is now harmless",
                                "Now you just need to use the rope on Keli to remove her",
                                "Then you can go in and give everything to the prince",
                            ],
                        )
                        .await?;
                        return Ok(());
                    }
                    // With the whole escape kit Leela goes on from the key to the kit in the key's tick,
                    // a deliberate deviation (design §2, U217). Without it the talk ends at the key.
                    let mut key_given: bool = false;
                    if (player.get_cache(cx)?.has_key(cx, Some("key_sent"))?)
                        && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BRONZE_KEY.id(), Some(false))?)
                    {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["My father sent this key for you, be careful not to lose it"],
                        )
                        .await?;
                        // The key with the line, a deliberate deviation (design §2, U216).
                        mes(cx, &["Leela gives you a copy of the key to the princes door"])?;
                        give(cx, Some(player), ItemId::BRONZE_KEY.id(), 1)?;
                        player.get_cache(cx)?.remove(cx, Some("key_sent"))?;
                        key_given = true;
                    }
                    if ((((!player.get_cache(cx)?.has_key(cx, Some("joe_is_drunk"))?)
                        && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ROPE.id(), Some(false))?)
                        && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PINK_SKIRT.id(), Some(false))?)
                        && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PASTE.id(), Some(false))?)
                        && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BLONDE_WIG.id(), Some(false))?
                    {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Good, you have all the basic equipment",
                                "What are your plans to stop the guard interfering?",
                            ],
                        )
                        .await?;
                        let chose: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "I haven't spoken to him yet",
                                "I was going to attack him",
                                "I hoped to get him drunk",
                                "Maybe I could bribe him to leave",
                            ],
                        )
                        .await?;
                        if chose == 0 {
                            Box::pin(self.leela_dialogue(cx, player, n, Leela::HAVENT_SPOKE)).await?;
                        } else if chose == 1 {
                            Box::pin(self.leela_dialogue(cx, player, n, Leela::ATTACK_HIM)).await?;
                        } else if chose == 2 {
                            Box::pin(self.leela_dialogue(cx, player, n, Leela::DRUNK)).await?;
                        } else if chose == 3 {
                            Box::pin(self.leela_dialogue(cx, player, n, Leela::BRIBE)).await?;
                        }
                        return Ok(());
                    }
                    if key_given {
                        return Ok(());
                    }
                    say(cx, Some(player), Some(n), &["I am here to help you free the Prince"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Your employment is known to me.", "Now, do you know all that we need to make the break?"],
                    )
                    .await?;
                    let mut choices: Arr<Option<String>> = arr![
                        Some("I must make a disguise. What do you suggest?".to_string()),
                        Some("I need to get the key made".to_string()),
                        Some("What can i do with the guards?".to_string()),
                        Some("I will go and get the rest of the escape equipment".to_string()),
                    ];
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BRONZE_KEY.id(), Some(false))? {
                        choices = arr![
                            Some("I must make a disguise. What do you suggest?".to_string()),
                            Some("What can i do with the guards?".to_string()),
                            Some("I will go and get the rest of the escape equipment".to_string()),
                        ];
                    }
                    let mut choice: i32 = multi(cx, player, Some(n), &choices.to_vec()).await?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BRONZE_KEY.id(), Some(false))?
                        && (choice > 0)
                    {
                        //skip option of key made
                        choice += 1;
                    }
                    if choice == 0 {
                        Box::pin(self.leela_dialogue(cx, player, n, Leela::DISGUISE)).await?;
                    } else if choice == 1 {
                        Box::pin(self.leela_dialogue(cx, player, n, Leela::KEYMADE)).await?;
                    } else if choice == 2 {
                        Box::pin(self.leela_dialogue(cx, player, n, Leela::GUARDS)).await?;
                    } else if choice == 3 {
                        Box::pin(self.leela_dialogue(cx, player, n, Leela::ESCAPE)).await?;
                    }
                }
                3 | -1 => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Thankyou, Al Kharid will forever owe you for your help",
                            "I think that if there is ever anything that needs to be done,",
                            "you will be someone they can rely on",
                        ],
                    )
                    .await?;
                }
                _ => {}
            }
        }
        match c_id {
            // if you loose your items u need to get them again ? yes.
            // but how, just put the 3 case there too
            Leela::HAVENT_SPOKE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well, speaking to him may find a weakness he has",
                        "See if theres something that could stop him bothering us",
                        "Good luck with the guard. When the guard is out you can tie up Keli",
                    ],
                )
                .await?;
            }
            Leela::ATTACK_HIM => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I don't think you should",
                        "If you do the rest of the gang and Keli would attack you",
                        "The door guard should be removed first, to make it easy",
                        "Good luck with the guard. When the guard is out you can tie up Keli",
                    ],
                )
                .await?;
            }
            Leela::DRUNK => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well, thats possible. These guards do like a drink",
                        "I would think it will take at least 3 beers to do it well",
                        "You would probably have to do it all at the same time too",
                        "The effects of the local beer wear of quickly",
                        "Good luck with the guard. When the guard is out you can tie up Keli",
                    ],
                )
                .await?;
            }
            Leela::BRIBE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You could try. I don't think the emir will pay anything towards it",
                        "And we did bribe one of their guards once",
                        "Keli killed him in front of the other guards, as a deterrent",
                        "It would probably take a lot of gold",
                        "Good luck with the guard. When the guard is out you can tie up Keli",
                    ],
                )
                .await?;
            }
            Leela::DISGUISE => {
                // Make it, u cant make it with the npc playa talk
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Only the lady Keli, can wander about outside the jail",
                        "The guards will shoot to kill if they see the prince out",
                        "so we need a disguise well enough to fool them at a distance",
                    ],
                )
                .await?;
                //note: not known if there was a check for regular wig, yet osrs-rs2 didn't feature one
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BLONDE_WIG.id(), Some(false))? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "You need a wig, maybe made from wool",
                            "If you find someone who can work with wool, ask them about it",
                            "Then the old witch may be able to help you dye it",
                        ],
                    )
                    .await?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["The wig you have got, well done"]).await?;
                }
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PINK_SKIRT.id(), Some(false))? {
                        Some("You will need to get a pink skirt, same as Keli's".to_string())
                    } else {
                        Some("You have got the skirt, good".to_string())
                    }],
                )
                .await?;
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PASTE.id(), Some(false))? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "we still need something to colour the Princes skin lighter",
                            "Theres an old witch close to here, she knows about many things",
                            "She may know some way to make the skin lighter",
                        ],
                    )
                    .await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["You have the skin paint, well done", "I thought you would struggle to make that"],
                    )
                    .await?;
                }
                if (player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BLONDE_WIG.id(), Some(false))?
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PINK_SKIRT.id(), Some(false))?)
                    && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PASTE.id(), Some(false))?
                {
                    npcsay(cx, Some(player), Some(n), &["You do have everything for the disguise"]).await?;
                }
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ROPE.id(), Some(false))? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "You will still need some rope to tie up Keli, of course",
                            "I heard that there was a good ropemaker around here",
                        ],
                    )
                    .await?;
                } else {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["You have rope I see, tie up Keli", "that will be the most dangerous part of the plan"],
                    )
                    .await?;
                }
                let mut choices: Arr<Option<String>> = arr![
                    Some("I need to get the key made".to_string()),
                    Some("What can i do with the guards?".to_string()),
                    Some("I will go and get the rest of the escape equipment".to_string()),
                ];
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BRONZE_KEY.id(), Some(false))? {
                    choices = arr![
                        Some("What can i do with the guards?".to_string()),
                        Some("I will go and get the rest of the escape equipment".to_string()),
                    ];
                }
                let mut choice: i32 = multi(cx, player, Some(n), &choices.to_vec()).await?;
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BRONZE_KEY.id(), Some(false))?
                    && (choice >= 0)
                {
                    choice += 1;
                }
                if choice == 0 {
                    Box::pin(self.leela_dialogue(cx, player, n, Leela::KEYMADE)).await?;
                } else if choice == 1 {
                    Box::pin(self.leela_dialogue(cx, player, n, Leela::GUARDS)).await?;
                } else if choice == 2 {
                    Box::pin(self.leela_dialogue(cx, player, n, Leela::ESCAPE)).await?;
                }
            }
            Leela::KEYMADE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Yes, that is most important",
                        "There is no way you can get the real key.",
                        "It is on a chain around Keli's neck. almost impossible to steal",
                        "get some soft clay, and get her to show you the key somehow",
                        "then take the print, with bronze, to my father",
                    ],
                )
                .await?;
            }
            Leela::GUARDS => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Most of the guards will be easy",
                        "The disguise will get past them",
                        "The only guard who will be a problem will be the one at the door",
                        "He is talkative, try to find a weakness in him",
                        "We can discuss this more when you have the rest of the escape kit",
                    ],
                )
                .await?;
                let mut choices2: Arr<Option<String>> = arr![
                    Some("I must make a disguise. What do you suggest?".to_string()),
                    Some("I need to get the key made".to_string()),
                    Some("I will go and get the rest of the escape equipment".to_string()),
                ];
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BRONZE_KEY.id(), Some(false))? {
                    choices2 = arr![
                        Some("I must make a disguise. What do you suggest?".to_string()),
                        Some("I will go and get the rest of the escape equipment".to_string()),
                    ];
                }
                let mut choice2: i32 = multi(cx, player, Some(n), &choices2.to_vec()).await?;
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BRONZE_KEY.id(), Some(false))?
                    && (choice2 > 0)
                {
                    choice2 += 1;
                }
                if choice2 == 0 {
                    Box::pin(self.leela_dialogue(cx, player, n, Leela::DISGUISE)).await?;
                } else if choice2 == 1 {
                    Box::pin(self.leela_dialogue(cx, player, n, Leela::KEYMADE)).await?;
                } else if choice2 == 2 {
                    Box::pin(self.leela_dialogue(cx, player, n, Leela::ESCAPE)).await?;
                }
            }
            Leela::ESCAPE => {
                npcsay(cx, Some(player), Some(n), &["Good, I shall await your return with everything"]).await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn osman_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                0 => {
                    npcsay(cx, Some(player), Some(n), &["Hello, I am Osman", "What can I assist you with"]).await?;
                    let choice: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "You don't seem very tough. Who are you?",
                            "I hear wild rumours about a Prince",
                            "I am just being nosy.",
                        ],
                    )
                    .await?;
                    if choice == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I am in the employ of the Emir", "That is all you need to know"],
                        )
                        .await?;
                    } else if choice == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "The prince is not here. He is... away",
                                "If you can be trusted, speak to the chancellor, Hassan",
                            ],
                        )
                        .await?;
                    } else if choice == 2 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["That bothers me not", "The secrets of Al Kharid protect themselves"],
                        )
                        .await?;
                    }
                }
                1 => {
                    say(cx, Some(player), Some(n), &["The chancellor trusts me. I have come for instructions"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Our Prince is captive by the Lady Keli",
                            "We just need to make the rescue",
                            "There are three things we need you to do",
                        ],
                    )
                    .await?;
                    let menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["What is first thing I must do?", "What is needed second?", "And the final thing you need?"],
                    )
                    .await?;
                    //do not send over
                    if menu == 0 {
                        say(cx, Some(player), Some(n), &["What is the first thing I must do?"]).await?;
                        Box::pin(self.osman_dialogue(cx, player, n, Osman::FIRST)).await?;
                    } else if menu == 1 {
                        say(cx, Some(player), Some(n), &["What is needed second?"]).await?;
                        Box::pin(self.osman_dialogue(cx, player, n, Osman::SECOND)).await?;
                    } else if menu == 2 {
                        say(cx, Some(player), Some(n), &["And the final thing you need?"]).await?;
                        Box::pin(self.osman_dialogue(cx, player, n, Osman::FINAL_)).await?;
                    }
                }
                2 => {
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KEYPRINT.id(), Some(false))?
                        && player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BRONZE_BAR.id(), Some(false))?
                    {
                        npcsay(cx, Some(player), Some(n), &["Well done, we can make the key now."]).await?;
                        player.message(cx, Some("Osman takes the Key imprint and the bronze bar"))?;
                        // The key print or the bar may be gone by the end of the line, a deliberate deviation (design §2, U182).
                        if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::KEYPRINT.id(), Some(false))?)
                            || (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::BRONZE_BAR.id(),
                                Some(false),
                            )?)
                        {
                            return Ok(());
                        }
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::KEYPRINT.id())?))?;
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BRONZE_BAR.id())?))?;
                        player.get_cache(cx)?.store(cx, Some("key_sent"), true)?;
                        player.get_cache(cx)?.store(cx, Some("key_made"), true)?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Pick the key up from Leela.",
                                "I will let you get 80 coins from the chancellor for getting this key",
                            ],
                        )
                        .await?;
                        let wutwut: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Thankyou, I will try to find the other items",
                                "Can you tell me what I still need to get?",
                            ],
                        )
                        .await?;
                        if wutwut == 0 {
                        } else if wutwut == 1 {
                            Box::pin(self.osman_dialogue(cx, player, n, Osman::STILL_NEED)).await?;
                        }
                    } else {
                        Box::pin(self.osman_dialogue(cx, player, n, Osman::STILL_NEED)).await?;
                    }
                }
                3 => {
                    npcsay(cx, Some(player), Some(n), &["The prince is safe, and on his way home with Leela"]).await?;
                    npcsay(cx, Some(player), Some(n), &["You can pick up your payment from the chancellor"]).await?;
                }
                -1 => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Well done. A great rescue", "I will remember you if I have anything dangerous to do"],
                    )
                    .await?;
                }
                _ => {}
            }
            return Ok(());
        }
        match c_id {
            Osman::FIRST => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "The prince is guarded by some stupid guards, and a clever woman",
                        "The woman is our only way to get the prince out",
                        "Only she can walk freely about the area",
                        "I think you will need to tie her up",
                        "one coil of rope should do for that",
                        "And then disguise the prince as her to get him out without suspicion",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["How good must the disguise be?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Only enough to fool the guards at a distance",
                        "Get a skirt like hers. Same colour, same style",
                        "We will only have a short time",
                        "A blonde wig too. That is up to you to make or find",
                        "Something to colour the skin of the prince.",
                        "My daughter and top spy, leela, can help you there",
                    ],
                )
                .await?;
                let first_menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "Explain the first thing again",
                        "What is needed second?",
                        "And the final thing you need?",
                        "Okay, I better go find some things",
                    ],
                )
                .await?;
                if first_menu == 0 {
                    Box::pin(self.osman_dialogue(cx, player, n, Osman::FIRST)).await?;
                } else if first_menu == 1 {
                    Box::pin(self.osman_dialogue(cx, player, n, Osman::SECOND)).await?;
                } else if first_menu == 2 {
                    Box::pin(self.osman_dialogue(cx, player, n, Osman::FINAL_)).await?;
                } else if first_menu == 3 {
                    Box::pin(self.osman_dialogue(cx, player, n, Osman::BETTER_FIND)).await?;
                }
            }
            Osman::SECOND => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "We need the key, or a copy made",
                        "If you can get some soft clay, then you can copy the key",
                        "If you can convince Lady Keli to show it to you for a moment",
                        "She is very boastful. It should not be too hard",
                        "Bring the imprint to me, with a bar of bronze.",
                    ],
                )
                .await?;
                let choice: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "What is first thing I must do?",
                        "What exactly is needed second?",
                        "And the final thing you need?",
                        "Okay, I better go find some things",
                    ],
                )
                .await?;
                //do not send over
                if choice == 0 {
                    say(cx, Some(player), Some(n), &["What is the first thing I must do?"]).await?;
                    Box::pin(self.osman_dialogue(cx, player, n, Osman::FIRST)).await?;
                } else if choice == 1 {
                    say(cx, Some(player), Some(n), &["What exactly is needed second?"]).await?;
                    Box::pin(self.osman_dialogue(cx, player, n, Osman::SECOND)).await?;
                } else if choice == 2 {
                    say(cx, Some(player), Some(n), &["And the final thing you need?"]).await?;
                    Box::pin(self.osman_dialogue(cx, player, n, Osman::FINAL_)).await?;
                } else if choice == 3 {
                    say(cx, Some(player), Some(n), &["Okay, I better go find some things"]).await?;
                    Box::pin(self.osman_dialogue(cx, player, n, Osman::BETTER_FIND)).await?;
                }
            }
            Osman::FINAL_ => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["You will need to stop the guard at the door", "Find out if he has any weaknesses, and use them"],
                )
                .await?;
                let final_choice: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &["What is first thing I must do?", "What is needed second?", "Okay, I better go find some things"],
                )
                .await?;
                //do not send over
                if final_choice == 0 {
                    say(cx, Some(player), Some(n), &["What is the first thing I must do?"]).await?;
                    Box::pin(self.osman_dialogue(cx, player, n, Osman::FIRST)).await?;
                } else if final_choice == 1 {
                    say(cx, Some(player), Some(n), &["What is needed second?"]).await?;
                    Box::pin(self.osman_dialogue(cx, player, n, Osman::SECOND)).await?;
                } else if final_choice == 2 {
                    say(cx, Some(player), Some(n), &["Okay, I better go find some things"]).await?;
                    Box::pin(self.osman_dialogue(cx, player, n, Osman::BETTER_FIND)).await?;
                }
            }
            Osman::BETTER_FIND => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["May good luck travel with you", "Don't forget to find Leela. It can't be done without her help"],
                )
                .await?;
                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 2)?;
            }
            Osman::STILL_NEED => {
                npcsay(cx, Some(player), Some(n), &["Let me check. You need:"]).await?;
                if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BRONZE_KEY.id(), Some(false))? {
                    npcsay(cx, Some(player), Some(n), &["A print of the key in soft clay, and a bronze bar"]).await?;
                    npcsay(cx, Some(player), Some(n), &["Then collect the key from Leela"]).await?;
                } else {
                    npcsay(cx, Some(player), Some(n), &["You have the key, good"]).await?;
                }
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BLONDE_WIG.id(), Some(false))? {
                        Some("You need to make a Blonde Wig somehow. Leela may help".to_string())
                    } else {
                        Some("The wig you have got, well done".to_string())
                    }],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PINK_SKIRT.id(), Some(false))? {
                        Some("A skirt the same as Keli's,".to_string())
                    } else {
                        Some("You have the skirt, good".to_string())
                    }],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PASTE.id(), Some(false))? {
                            Some("Something to colour the Princes skin lighter".to_string())
                        } else {
                            Some("You have the skin paint, well done".to_string())
                        },
                        Some("I thought you would struggle to make that".to_string()),
                    ],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ROPE.id(), Some(false))? {
                        Some("Rope to tie Keli up with".to_string())
                    } else {
                        Some("Yes, you have the rope.".to_string())
                    }],
                )
                .await?;
                npcsay(cx, Some(player), Some(n), &["You still need some way to stop the guard from interfering"])
                    .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Once you have everything, Go to Leela", "she must be ready to get the prince away"],
                )
                .await?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn prince_ali_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        match player.get_quest_stage_quest_interface(cx, self.rc())? {
            2 => {
                say(cx, Some(player), Some(n), &["Prince, I come to rescue you"]).await?;
                npcsay(cx, Some(player), Some(n), &["That is very very kind of you, how do I get out?"]).await?;
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "With a disguise, I have removed the Lady Keli",
                        "She is tied up, but will not stay tied up for long",
                    ],
                )
                .await?;
                if (((!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BLONDE_WIG.id(), Some(false))?)
                    || (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PINK_SKIRT.id(), Some(false))?))
                    || (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PASTE.id(), Some(false))?))
                    || (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BRONZE_KEY.id(), Some(false))?)
                {
                    //from behavior on osrs just returns, no evidence rsc had otherwise behavior
                    return Ok(());
                }
                say(cx, Some(player), Some(n), &["Take this disguise, and this key"]).await?;
                // The disguise or the key may be gone by the end of the line, a deliberate deviation (design §2, U182).
                if (((!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BLONDE_WIG.id(), Some(false))?)
                    || (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PINK_SKIRT.id(), Some(false))?))
                    || (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::PASTE.id(), Some(false))?))
                    || (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BRONZE_KEY.id(), Some(false))?)
                {
                    return Ok(());
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BLONDE_WIG.id())?))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PINK_SKIRT.id())?))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PASTE.id())?))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BRONZE_KEY.id())?))?;
                // The prince's line with the hand-over, and the escape's three lines in one tick,
                // a deliberate deviation (design §2, U216).
                mes(cx, &["You hand the disguise and the key to the prince"])?;
                let lady_ali: Option<Npc> = changenpc(cx, Some(n), NpcId::PRINCE_ALI_DISGUISE.id(), false)?;
                npcsay(
                    cx,
                    Some(player),
                    lady_ali,
                    &["Thankyou my friend, I must leave you now", "My father will pay you well for this"],
                )
                .await?;
                say(cx, Some(player), lady_ali, &["Go to Leela, she is close to here"]).await?;
                nn(&lady_ali)?.remove(cx)?;
                mes(cx, &["The prince has escaped, well done!"])?;
                mes(cx, &["You are now a friend of Al kharid"])?;
                if (player.get_config(cx)?.based_map_data(cx)? >= 18) && (player.get_client_version(cx)? >= 56) {
                    mes(cx, &["And may pass through the Al Kharid toll gate for free"])?;
                }
                delay(cx, 2).await?;
                player.update_quest_stage_quest_interface_i32(cx, self.rc(), 3)?;
            }
            3 | -1 => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I owe you my life for that escape",
                        "You cannot help me this time, they know who you are",
                        "Go in peace, friend of Al Kharid",
                    ],
                )
                .await?;
            }
            _ => {}
        }
        Ok(())
    }
}
impl QuestInterface for PrinceAliRescue {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::PRINCE_ALI_RESCUE);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Prince Ali rescue".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.prince_ali_rescue.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // The coins, their line and the completion in one tick, a deliberate deviation (design §2, U216).
            if player.get_cache(cx)?.has_key(cx, Some("pre_paid"))? {
                give(cx, Some(player), ItemId::COINS.id(), 620)?;
                mes(cx, &["The chancellor pays you 620 coins"])?;
                player.get_cache(cx)?.remove(cx, Some("pre_paid"))?;
            } else {
                give(cx, Some(player), ItemId::COINS.id(), 700)?;
                mes(cx, &["The chancellor pays you 700 coins"])?;
            }
            player.message(cx, Some("You have completed the quest of the Prince of Al Kharid"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.prince_ali_rescue.get().reward(cx)?;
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
impl OpBoundTrigger for PrinceAliRescue {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 45) && (obj.get_y(cx)? == 640));
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 45 {
                if obj.get_y(cx)? == 640 {
                    let keli: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::LADY_KELI.id(), 20)?;
                    if player.get_x(cx)? <= 198 {
                        if keli.is_some() {
                            player.message(
                                cx,
                                Some("You'd better get rid of Lady Keli before trying to go through there"),
                            )?;
                            return Ok(());
                        }
                        player.message(cx, Some("The door is locked"))?;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BRONZE_KEY.id(), Some(false))? {
                            player.message(cx, Some("Maybe you should try using your key on it"))?;
                        }
                    } else {
                        player.message(cx, Some("You go through the door"))?;
                        do_door(cx, obj, player)?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for PrinceAliRescue {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        // AGGIE -> separate file
        // NED -> separate file
        return Ok(data_conversions::in_array(
            cx,
            Some(arr![
                NpcId::LADY_KELI.id(),
                NpcId::HASSAN.id(),
                NpcId::OSMAN.id(),
                NpcId::JOE.id(),
                NpcId::LEELA.id(),
                NpcId::PRINCE_ALI.id(),
                NpcId::JAILGUARD.id(),
            ]),
            n.get_id(cx)?,
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            //border guard in separate file
            if n.get_id(cx)? == NpcId::LADY_KELI.id() {
                self.keli_dialogue(cx, player, n, -1).await?;
            } else if n.get_id(cx)? == NpcId::HASSAN.id() {
                self.hassan_dialogue(cx, player, n).await?;
            } else if n.get_id(cx)? == NpcId::OSMAN.id() {
                self.osman_dialogue(cx, player, n, -1).await?;
            } else if n.get_id(cx)? == NpcId::JOE.id() {
                self.joe_dialogue(cx, player, n, -1).await?;
            } else if n.get_id(cx)? == NpcId::LEELA.id() {
                self.leela_dialogue(cx, player, n, -1).await?;
            } else if n.get_id(cx)? == NpcId::PRINCE_ALI.id() {
                self.prince_ali_dialogue(cx, player, n, -1).await?;
            } else if n.get_id(cx)? == NpcId::JAILGUARD.id() {
                self.jail_guard_dialogue(cx, player, n).await?;
            }
            Ok(())
        })
    }
}
impl UseBoundTrigger for PrinceAliRescue {
    fn block_use_bound(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == 45) && (obj.get_y(cx)? == 640))
            && (item.get_catalog_id(cx)? == ItemId::BRONZE_KEY.id()));
    }
    fn on_use_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == 45) && (item.get_catalog_id(cx)? == ItemId::BRONZE_KEY.id()) {
                if obj.get_y(cx)? == 640 {
                    let keli: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::LADY_KELI.id(), 20)?;
                    if player.get_x(cx)? <= 198 {
                        if keli.is_some() {
                            player.message(
                                cx,
                                Some("You'd better get rid of Lady Keli before trying to go through there"),
                            )?;
                            return Ok(());
                        } else {
                            if player.get_quest_stage_quest_interface(cx, self.rc())? == 2 {
                                player.message(cx, Some("You unlock the door"))?;
                                player.message(cx, Some("You go through the door"))?;
                                do_door(cx, obj, player)?;
                            } else {
                                player.message(cx, Some("I have no reason to do this"))?;
                            }
                        }
                    } else {
                        player.message(cx, Some("You go through the door"))?;
                        do_door(cx, obj, player)?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for PrinceAliRescue {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::LADY_KELI.id()) && (item.get_catalog_id(cx)? == ItemId::ROPE.id()));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (npc.get_id(cx)? == NpcId::LADY_KELI.id()) && (item.get_catalog_id(cx)? == ItemId::ROPE.id()) {
                if player.get_cache(cx)?.has_key(cx, Some("joe_is_drunk"))?
                    && (player.get_quest_stage_quest_interface(cx, self.rc())? == 2)
                {
                    npc.remove(cx)?;
                    player.message(cx, Some("You overpower Keli, tie her up, and put her in a cupboard"))?;
                } else if player.get_cache(cx)?.has_key(cx, Some("joe_is_drunk"))? {
                    player
                        .message(cx, Some("You have rescued the prince already, you cannot use the same plan again"))?;
                } else {
                    player.message(
                        cx,
                        Some("You cannot tie Keli up until you have all equipment and disabled the guard"),
                    )?;
                }
            }
            Ok(())
        })
    }
}
pub struct Joe {
    me: Weak<Joe>,
}
impl Joe {
    pub const BEER: i32 = 6;
    pub const BETTERLEAVE: i32 = 3;
    pub const BOY: i32 = 2;
    pub const BUYWITH: i32 = 4;
    pub const CHILL: i32 = 0;
    pub const LIFE: i32 = 1;
    pub const MOREMONEY: i32 = 5;
    pub fn new(cx: &Cx) -> Result<Rc<Joe>> {
        Ok(Rc::new_cyclic(|me| Joe { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Joe> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct Keli {
    me: Weak<Keli>,
}
impl Keli {
    pub const BESURE: i32 = 9;
    pub const FAMOUS: i32 = 0;
    pub const GREAT: i32 = 10;
    pub const KATRINE: i32 = 1;
    pub const KEYPLEASE: i32 = 14;
    pub const KILLPEOPLE: i32 = 5;
    pub const NEVERHEARD: i32 = 7;
    pub const NOBELL: i32 = 12;
    pub const NOT_DISTURB: i32 = 2;
    pub const OFCOURSE: i32 = 13;
    pub const PLAN: i32 = 3;
    pub const SECRETS: i32 = 11;
    pub const SKILLFUL: i32 = 8;
    pub const TRAINED: i32 = 4;
    pub fn new(cx: &Cx) -> Result<Rc<Keli>> {
        Ok(Rc::new_cyclic(|me| Keli { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Keli> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct Leela {
    me: Weak<Leela>,
}
impl Leela {
    pub const ATTACK_HIM: i32 = 6;
    pub const BRIBE: i32 = 5;
    pub const DISGUISE: i32 = 0;
    pub const DRUNK: i32 = 4;
    pub const ESCAPE: i32 = 3;
    pub const GUARDS: i32 = 2;
    pub const HAVENT_SPOKE: i32 = 7;
    pub const KEYMADE: i32 = 1;
    pub fn new(cx: &Cx) -> Result<Rc<Leela>> {
        Ok(Rc::new_cyclic(|me| Leela { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Leela> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
// NOTE: Lady dissapear when you tie her up, when you rescue prince he gets
// switched to lady. after talking she dissapear again. Then she respawns
// with joe the guard
pub struct Osman {
    me: Weak<Osman>,
}
impl Osman {
    pub const BETTER_FIND: i32 = 3;
    pub const FINAL_: i32 = 2;
    pub const FIRST: i32 = 0;
    pub const SECOND: i32 = 1;
    pub const STILL_NEED: i32 = 4;
    pub fn new(cx: &Cx) -> Result<Rc<Osman>> {
        Ok(Rc::new_cyclic(|me| Osman { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Osman> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
