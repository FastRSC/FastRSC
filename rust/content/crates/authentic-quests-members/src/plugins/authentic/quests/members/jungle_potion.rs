// Translated from fastrsc/content/plugins/authentic/quests/members/Jungle_Potion.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc_world_i32_i32_i32;
use fastrsc_content_api::api::plugins::functions::addobject;
use fastrsc_content_api::api::plugins::functions::at_quest_stage;
use fastrsc_content_api::api::plugins::functions::at_quest_stages;
use fastrsc_content_api::api::plugins::functions::complete_quest;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::functions::is_object;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::set_quest_stage;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::triggers::op_bound_trigger::OpBoundTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct Jungle_Potion {
    me: Weak<Jungle_Potion>,
}
impl Jungle_Potion {
    pub fn new(cx: &Cx) -> Result<Rc<Jungle_Potion>> {
        Ok(Rc::new_cyclic(|me| Jungle_Potion { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Jungle_Potion> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn trufitus_dialogue(&self, cx: &Cx, player: Player, n: Npc, path: i32) -> Result<()> {
        let mut s_opt: i32 = -1;
        if path == 0 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "My people are afraid to stay in the village.",
                    "They have returned to the jungle",
                    "I need to commune with the gods",
                    "to see what fate befalls us",
                    "you could help me by collecting",
                    "some herbs that I need.",
                ],
            )
            .await?;
            s_opt = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["Me, how can I help?", "I am very sorry, but I don't have time for that at the moment."],
            )
            .await?;
        //do not send over
        } else if path == 1 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "My people are afraid to stay in the village",
                    "They have returned to the jungle",
                    "I need to commune with my gods",
                    "to see what fate befalls us",
                    "You may be able to help with this",
                ],
            )
            .await?;
            s_opt = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["Me! How can I help?", "I am sorry, but I don't have time for that."],
            )
            .await?;
            //do not send over
        }
        if s_opt == 0 {
            say(cx, Some(player), Some(n), &["Me, how can I help?"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "I need to make a special brew",
                    "A potion that helps me to commune with the gods.",
                    "For this potion, I need very",
                    "special herbs that are only found in",
                    "deep jungle",
                    "I can guide you only so far as the",
                    "herbs are not easy to find",
                    "With some luck, you will find each herb in turn",
                    "and bring it to me. I will give you",
                    "details of where to find the next herb. ",
                    "In return I will give you training in Herblaw",
                ],
            )
            .await?;
            let opts: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &[
                    "Hmm, sounds difficult, I don't know if I am ready for the challenge",
                    "It sounds like just the challenge for me!",
                ],
            )
            .await?;
            //do not send over
            if opts == 0 {
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &["Hmm, sounds difficult, I don't know if I am ready for the challenge"],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Very well then Bwana",
                        "maybe you will return to me invigorated",
                        "and ready to take up the challenge one day ?",
                    ],
                )
                .await?;
            } else if opts == 1 {
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "It sounds like just the challenge for me.",
                        "And it would make a nice break from killing things !",
                    ],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "That is excellent then Bwana!",
                        "The first herb you need to gather is called",
                        "'Snake Weed'",
                        "It grows near vines in an area to the south west",
                        "where the ground turns soft and water kisses your feet.",
                    ],
                )
                .await?;
                set_quest_stage(cx, player, self.rc(), 1)?;
                player.get_cache(cx)?.store(cx, Some("got_snake_weed"), false)?;
            }
        } else if s_opt == 1 {
            say(cx, Some(player), Some(n), &["I am very sorry, but I don't have time for that."]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Very well then Bwana",
                    "may your journeys bring you much joy",
                    "maybe you will pass this way again and",
                    "you will then take up my proposal",
                    "but for now, farewell !",
                ],
            )
            .await?;
        }
        Ok(())
    }
    pub async fn trufitis_chat(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if n.get_id(cx)? == NpcId::TRUFITUS.id() {
            if c_id == (-1) {
                /* TRUFITUS **/
                match player.get_quest_stage_quest_interface(cx, self.rc())? {
                    0 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Greetings Bwana,",
                                "I am Trufitus Shakaya of the",
                                "Taie Bwo Wannai Village. ",
                                "Welcome to our humble settlement.",
                            ],
                        )
                        .await?;
                        let opt: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "What does Bwana mean?",
                                "Taie Bwo Wannai? What does that mean?",
                                "It's a nice village, where is everyone?",
                            ],
                        )
                        .await?;
                        //do not send over
                        if opt == 0 {
                            say(cx, Some(player), Some(n), &["What does Bwana mean?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Gracious sir, it means 'friend'",
                                    "And friends come in peace",
                                    "I assume that you come in peace?",
                                ],
                            )
                            .await?;
                            let s: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["Yes, of course I do.", "What does a warrior like me know about peace?"],
                            )
                            .await?;
                            //do not send over
                            if s == 0 {
                                say(cx, Some(player), Some(n), &["Yes, of course I do!"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Well, that is good news", "as I may have a proposition for you"],
                                )
                                .await?;
                                let s1: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &["A proposition eh, sounds interesting!", "I am sorry, but I am very busy"],
                                )
                                .await?;
                                if s1 == 0 {
                                    npcsay(cx, Some(player), Some(n), &["I hoped that you would think so."]).await?;
                                    self.trufitus_dialogue(cx, player, n, 0).await?;
                                } else if s1 == 1 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Very well then",
                                            "may your journeys bring you much joy",
                                            "maybe you will pass this way again",
                                            "and you will then take up my proposal,",
                                            "but for now",
                                            "fare thee well",
                                        ],
                                    )
                                    .await?;
                                }
                            } else if s == 1 {
                                say(cx, Some(player), Some(n), &["What does a warrior like me know about peace?"])
                                    .await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "When you grow weary of violence",
                                        "and seek a more enlightened path",
                                        "please pay me a visit",
                                        "as I may have a proposal for you",
                                        "Now I need to attend to the plight",
                                        "of my people, please excuse me",
                                    ],
                                )
                                .await?;
                            }
                        } else if opt == 1 {
                            say(cx, Some(player), Some(n), &["Taie Bwo Wannai? What does that mean?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["It means 'small clearing in the jungle'", "But now it is the name of our village."],
                            )
                            .await?;
                            let ss: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["It's a nice village, where is everyone?", "I am sorry, but I am very busy"],
                            )
                            .await?;
                            //do not send over
                            if ss == 0 {
                                say(cx, Some(player), Some(n), &["It seems like a nice village, where is everyone?"])
                                    .await?;
                                self.trufitus_dialogue(cx, player, n, 1).await?;
                            } else if ss == 1 {
                                say(cx, Some(player), Some(n), &["I am sorry, but I am very busy"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Very well then",
                                        "may your journeys bring you much joy",
                                        "maybe you will pass this way again",
                                        "and you will then take up my proposal,",
                                        "but for now",
                                        "fare thee well",
                                    ],
                                )
                                .await?;
                            }
                        } else if opt == 2 {
                            say(cx, Some(player), Some(n), &["It seems like a nice village, where is everyone?"])
                                .await?;
                            self.trufitus_dialogue(cx, player, n, 1).await?;
                        }
                    }
                    1 => {
                        player.get_cache(cx)?.store(cx, Some("got_snake_weed"), false)?;
                        npcsay(cx, Some(player), Some(n), &["Hello Bwana, do you have the Snake Weed?"]).await?;
                        let option: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Of course!", "Not yet, sorry, what's the clue again?"],
                        )
                        .await?;
                        //do not send over
                        if option == 0 {
                            say(cx, Some(player), Some(n), &["Of Course!"]).await?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::SNAKE_WEED.id(),
                                Some(false),
                            )? {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Please don't try to deceive me!",
                                        "I really need that Snake Weed if I am to make this potion",
                                    ],
                                )
                                .await?;
                            } else {
                                // DONE
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Great, you have the 'Snake Weed'",
                                        "Ok, the next herb is called, 'Ardrigal'",
                                        "it is related to the palm and grows",
                                        "to the East in its brother's shady profusion.",
                                    ],
                                )
                                .await?;
                                player.message(cx, Some("You give the Snake Weed to Trufitus"))?;
                                // The snake weed may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::SNAKE_WEED.id())?))?
                                    == ((-1) as i64)
                                {
                                    return Ok(());
                                }
                                npcsay(cx, Some(player), Some(n), &["Many thanks for the 'Snake Weed'"]).await?;
                                set_quest_stage(cx, player, self.rc(), 2)?;
                                player.get_cache(cx)?.store(cx, Some("got_ardigal"), false)?;
                                //no longer needed
                                player.get_cache(cx)?.remove(cx, Some("got_snake_weed"))?;
                            }
                        } else if option == 1 {
                            say(cx, Some(player), Some(n), &["Not yet, sorry, what's the clue again?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "It is related to the palm and grows",
                                    "well to the north in its brother's shady profusion.",
                                    "I really need that Snake Weed if I am to make this potion",
                                ],
                            )
                            .await?;
                        }
                    }
                    2 => {
                        player.get_cache(cx)?.store(cx, Some("got_ardigal"), false)?;
                        npcsay(cx, Some(player), Some(n), &["Hello again, have you been able to get the Ardrigal ?"])
                            .await?;
                        let o: i32 =
                            multi_player_npc_bool_strs(cx, player, Some(n), false, &["Of course!", "Not yet, sorry."])
                                .await?;
                        //do not send over
                        if o == 0 {
                            say(cx, Some(player), Some(n), &["Of Course!"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ARDRIGAL.id(), Some(false))? {
                                // DONE
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Ah, I see you have found the 'Ardrigal'",
                                        "you are doing well Bwana, the next",
                                        "herb is called, 'Sito Foil' and grows best",
                                        "where the ground has been blackened",
                                        "by the living flame.",
                                    ],
                                )
                                .await?;
                                mes(cx, &["You give the Ardrigal to Trufitus"])?;
                                delay(cx, 3).await?;
                                // The ardrigal may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::ARDRIGAL.id())?))?
                                    == ((-1) as i64)
                                {
                                    return Ok(());
                                }
                                set_quest_stage(cx, player, self.rc(), 3)?;
                                player.get_cache(cx)?.store(cx, Some("got_sito_foil"), false)?;
                                //no longer needed
                                player.get_cache(cx)?.remove(cx, Some("got_ardigal"))?;
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Please don't try to deceive me!",
                                        "I still require Ardrigal,",
                                        "this potion will remain incomplete without it.",
                                    ],
                                )
                                .await?;
                            }
                        } else if o == 1 {
                            say(cx, Some(player), Some(n), &["Not yet, sorry."]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I still require Ardrigal,", "this potion will remain incomplete without it."],
                            )
                            .await?;
                        }
                    }
                    3 => {
                        player.get_cache(cx)?.store(cx, Some("got_sito_foil"), false)?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Greetings Bwana", "have you been successful in getting Sito Foil?"],
                        )
                        .await?;
                        let os: i32 =
                            multi_player_npc_bool_strs(cx, player, Some(n), false, &["Of course!", "Not yet, sorry."])
                                .await?;
                        //do not send over
                        if os == 0 {
                            // DONE
                            say(cx, Some(player), Some(n), &["Of Course!"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SITO_FOIL.id(), Some(false))? {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Well done Bwana, just two more herbs",
                                        "to collect. The next herb is called, 'Volencia Moss'",
                                        "And it clings to rocks for it's existence",
                                        "It is difficult to see, so you must search for it well.",
                                    ],
                                )
                                .await?;
                                mes(cx, &["You give the Sito Foil to Trufitus"])?;
                                delay(cx, 3).await?;
                                // The sito foil may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::SITO_FOIL.id())?))?
                                    == ((-1) as i64)
                                {
                                    return Ok(());
                                }
                                set_quest_stage(cx, player, self.rc(), 4)?;
                                player.get_cache(cx)?.store(cx, Some("got_volencia_moss"), false)?;
                                //no longer needed
                                player.get_cache(cx)?.remove(cx, Some("got_sito_foil"))?;
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Please don't try to deceive me!",
                                        "I still require Sito Foil, every herb is vital.",
                                    ],
                                )
                                .await?;
                            }
                        } else if os == 1 {
                            say(cx, Some(player), Some(n), &["Not yet, sorry."]).await?;
                            npcsay(cx, Some(player), Some(n), &["I still require Sito Foil, every herb is vital."])
                                .await?;
                        }
                    }
                    4 => {
                        player.get_cache(cx)?.store(cx, Some("got_volencia_moss"), false)?;
                        npcsay(cx, Some(player), Some(n), &["Greetings Bwana", "Do you have the 'Volencia Moss' ?"])
                            .await?;
                        let oo: i32 =
                            multi_player_npc_bool_strs(cx, player, Some(n), false, &["Of course!", "Not yet, sorry."])
                                .await?;
                        //do not send over
                        if oo == 0 {
                            say(cx, Some(player), Some(n), &["Of Course!"]).await?;
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::VOLENCIA_MOSS.id(),
                                Some(false),
                            )? {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Please don't try to deceive me!",
                                        "I know it is difficult to find, but I do need Volencia Moss",
                                        "After that herb, you only have one more to find.",
                                    ],
                                )
                                .await?;
                            } else {
                                // DONE
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Ah, Volencia Moss, beautiful!",
                                        "One final herb and the potion will",
                                        "be complete. This is the most difficult to",
                                        "find as it inhabits the darkness of the",
                                        "underground. It is called 'Rogues Purse'",
                                        "And is found in the darkest place on the Island",
                                        "A secret entrance to the caverns is set into",
                                        "The Northern cliffs of this land",
                                        "Take care Bwana as it may be very dangerous",
                                    ],
                                )
                                .await?;
                                mes(cx, &["You give the Volencia Moss to Trufitus"])?;
                                delay(cx, 3).await?;
                                // The volencia moss may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::VOLENCIA_MOSS.id())?))?
                                    == ((-1) as i64)
                                {
                                    return Ok(());
                                }
                                set_quest_stage(cx, player, self.rc(), 5)?;
                                player.get_cache(cx)?.store(cx, Some("got_rogues_purse"), false)?;
                                //no longer needed
                                player.get_cache(cx)?.remove(cx, Some("got_volencia_moss"))?;
                            }
                        } else if oo == 1 {
                            say(cx, Some(player), Some(n), &["Not yet, sorry."]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I know it is difficult to find, but I do need Volencia Moss",
                                    "After that herb, you only have one more to find.",
                                ],
                            )
                            .await?;
                        }
                    }
                    5 => {
                        player.get_cache(cx)?.store(cx, Some("got_rogues_purse"), false)?;
                        npcsay(cx, Some(player), Some(n), &["Have you found 'Rogues Purse' ?"]).await?;
                        let ol: i32 =
                            multi(cx, player, Some(n), &["Yes Sir, indeedy I do!", "Not yet, sorry."]).await?;
                        if ol == 0 {
                            if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::ROGUES_PURSE.id(),
                                Some(false),
                            )? {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Please don't try to deceive me!",
                                        "Rogues Purse is the last herb",
                                        "for the potion and possibly the most",
                                        "difficult to find but I do need it.",
                                    ],
                                )
                                .await?;
                            } else {
                                // DONE
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Most excellent Bwana!",
                                        "You have returned all the herbs to me",
                                        "and I can now finish the preparations",
                                        "for the potion and thankfully divine with the gods.",
                                        "Many blessings on you!",
                                        "I must now prepare",
                                        "please excuse me while I make",
                                        "the arrangements",
                                    ],
                                )
                                .await?;
                                player.message(cx, Some("You give the Rogues Purse to Trufitus"))?;
                                // The rogues purse may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::ROGUES_PURSE.id())?))?
                                    == ((-1) as i64)
                                {
                                    return Ok(());
                                }
                                player.message(cx, Some("Trufitus shows you some techniques in Herblaw"))?;
                                complete_quest(cx, player, self.rc()).await?; // COMPLETED AND FULLY WORKING
                                //no longer needed
                                player.get_cache(cx)?.remove(cx, Some("got_rogues_purse"))?;
                            }
                        } else if ol == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Rogues Purse is the last herb",
                                    "for the potion and possibly the most",
                                    "difficult to find but I do need it.",
                                ],
                            )
                            .await?;
                        }
                    }
                    -1 => {
                        // Two after completion dialogues (first dialogue with
                        // cache is used only once after Quest)
                        if player.get_cache(cx)?.has_key(cx, Some("jungle_completed"))? {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "My greatest respects Bwana",
                                    "I have communed with the gods",
                                    "and the future looks good for my people",
                                    "We are happy now that the gods are not angry with us",
                                    "With some blessings we will be safe here.",
                                ],
                            )
                            .await?;
                            player.get_cache(cx)?.remove(cx, Some("jungle_completed"))?;
                            return Ok(());
                        }
                        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                            == (-1)
                        {
                            let conv: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 3)?;
                            if conv == 0 {
                                say(cx, Some(player), Some(n), &["Greetings"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Hello Bwana.",
                                        "I conclude that you have been succesful.",
                                        "Mosol sent word that the village is clearing of Zombies.",
                                        "You have done us all a great dead!",
                                        "Why not go and visit him and have a look around Shilo",
                                        "village. You may find some interesting things there!",
                                    ],
                                )
                                .await?;
                            } else if conv == 1 {
                                say(cx, Some(player), Some(n), &["Hello!"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Hello again Bwana.!",
                                        "Well Done again for helping to defeat Rashiliyia.",
                                        "Hopefully things will return to normal around here now.",
                                    ],
                                )
                                .await?;
                            } else if conv == 2 {
                                say(cx, Some(player), Some(n), &["Hello Bwana!"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Greetings!",
                                        "I hope things are going well for you now.",
                                        "I have no new information since last we spoke.",
                                        "Needless to say, that if something does come up",
                                        "I will certainly get in touch directly.",
                                    ],
                                )
                                .await?;
                            }
                        } else if (player
                            .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                            == 1)
                            || (player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                                == 2)
                        {
                            /*
                             * Handle shilo village start.
                             */
                            say(cx, Some(player), Some(n), &["Greetings."]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Greetings Bwana!", "You look like you have some serious news..."],
                            )
                            .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well, I think I may have.",
                                    "I have just spoken to Mosol Rei and he says that ",
                                    "Rashiliyia has returned...",
                                ],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(n), &["Oh dear, it is more serious than I imagined."])
                                .await?;
                            let mut menu: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &[
                                    "How are you anyway my friend?",
                                    "What do you know about Rashiliyia?",
                                    "What do you know about Mosol Rei?",
                                ],
                            )
                            .await?;
                            if menu == 0 {
                                npcsay(cx, Some(player), Some(n), &["I'm very well thanks."]).await?;
                                let sub_menu: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &["What do you know about Rashiliyia?", "What do you know about Mosol Rei?"],
                                )
                                .await?;
                                if sub_menu == 0 {
                                    Box::pin(self.trufitis_chat(
                                        cx,
                                        player,
                                        n,
                                        Trufitus::WHAT_DO_YOU_KNOW_ABOUT_RASHILIYIA,
                                    ))
                                    .await?;
                                } else if sub_menu == 1 {
                                    Box::pin(self.trufitis_chat(
                                        cx,
                                        player,
                                        n,
                                        Trufitus::WHAT_DO_YOU_KNOW_ABOUT_MOSEL_REI,
                                    ))
                                    .await?;
                                }
                            } else if menu == 1 {
                                Box::pin(self.trufitis_chat(
                                    cx,
                                    player,
                                    n,
                                    Trufitus::WHAT_DO_YOU_KNOW_ABOUT_RASHILIYIA,
                                ))
                                .await?;
                            } else if menu == 2 {
                                Box::pin(self.trufitis_chat(cx, player, n, Trufitus::WHAT_DO_YOU_KNOW_ABOUT_MOSEL_REI))
                                    .await?;
                            }
                        } else if at_quest_stages(
                            cx,
                            player,
                            fastrsc_content_api::api::constants::quests::SHILO_VILLAGE,
                            &[3, 4, 5],
                        )? {
                            say(cx, Some(player), Some(n), &["Greetings..."]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Greetings Bwana, you have been away!",
                                    "The situation with Rashiliyia is worsening!",
                                    "I pray that you have some good news for me.",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["I think I found the temple of Ah Za Rhoon."]).await?;
                            let mut menu: i32 = 0;
                            if (player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                                == 4)
                                || (player
                                    .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                                    == 5)
                            {
                                menu = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &[
                                        "I have some items that I need help with.",
                                        "I need some help with the Temple of Ah Za Rhoon.",
                                        "I have just buried Zadimus's corpse.",
                                    ],
                                )
                                .await?;
                            } else {
                                menu = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &[
                                        "I have some items that I need help with.",
                                        "I need some help with the Temple of Ah Za Rhoon.",
                                    ],
                                )
                                .await?;
                            }
                            if menu == 0 {
                                Box::pin(self.trufitis_chat(cx, player, n, Trufitus::SHOW_ME_TEMPLE_ITEMS)).await?;
                            } else if menu == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "If you have found the temple, you should search it",
                                        "thoroughly and see if there are any clues about",
                                        "Rashiliyia.",
                                    ],
                                )
                                .await?;
                                Box::pin(self.trufitis_chat(cx, player, n, Trufitus::SHOW_ME_TEMPLE_ITEMS)).await?;
                            } else if (menu == 2)
                                && ((player
                                    .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                                    == 4)
                                    || (player.get_quest_stage(
                                        cx,
                                        fastrsc_content_api::api::constants::quests::SHILO_VILLAGE,
                                    )? == 5))
                            {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Something seems different about you. You look like ", "you have seen a ghost?"],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["It just so happens that I have!"]).await?;
                                npcsay(cx, Some(player), Some(n), &["Oh! So you managed to bury Zadimus's Corpse?"])
                                    .await?;
                                say(cx, Some(player), Some(n), &["Yes, it was pretty grisly!"]).await?;
                                let m: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(n),
                                    false,
                                    &[
                                        "The spirit said something about keys and kin?",
                                        "The spirit rambled on about some nonsense.",
                                    ],
                                )
                                .await?;
                                //do not send over
                                if m == 0 {
                                    say(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[" \"The spirit said something about keys and kin?\""],
                                    )
                                    .await?;
                                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::KEYS_AND_KIN)).await?;
                                } else if m == 1 {
                                    say(cx, Some(player), Some(n), &["The spirit rambled on about some nonsense."])
                                        .await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["Oh, so it most likely was not very important then?"],
                                    )
                                    .await?;
                                }
                            }
                        } else if player
                            .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                            == 6
                        {
                            let mut chat: i32 = 0;
                            say(cx, Some(player), Some(n), &["Greetings..."]).await?;
                            if !player.get_cache(cx)?.has_key(cx, Some("read_tomb_notes"))? {
                                npcsay(cx, Some(player), Some(n), &["Greetings Bwana, did you find Rashiliyias Tomb?"])
                                    .await?;
                                say(cx, Some(player), Some(n), &["Yes, I think so."]).await?;
                                chat = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(n),
                                    false,
                                    &[
                                        "I think I found Bervirius Tomb",
                                        "I have some items that I need help with.",
                                        "I need some help with the Temple of Ah Za Rhoon.",
                                    ],
                                )
                                .await?;
                                //do not send over
                                if chat == 0 {
                                    say(cx, Some(player), Some(n), &["I think I found Bervirius Tomb."]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Congratulations Bwana,",
                                            "but perhaps you need to make a thorough",
                                            "examination of the Ah Za Rhoon temple first?",
                                            "Show me any items you have found though.",
                                            "I may be able to help.",
                                        ],
                                    )
                                    .await?;
                                } else if chat == 1 {
                                    say(cx, Some(player), Some(n), &["I have some items that I need help with."])
                                        .await?;
                                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::SHOW_ME_TEMPLE_ITEMS)).await?;
                                } else if chat == 2 {
                                    say(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["I need some help with the Temple of Ah Za Rhoon."],
                                    )
                                    .await?;
                                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_AH_ZA_RHOON_TEMPLE))
                                        .await?;
                                }
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Greetings Bwana, did you find the tomb of Bervirius?"],
                                )
                                .await?;
                                chat = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &[
                                        "Yes, I found his tomb.",
                                        "No, I didn't find a thing.",
                                        "I actually need help with something else.",
                                    ],
                                )
                                .await?;
                                if chat == 0 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "That is truly great news Bwana!",
                                            "You are certainly very resourceful.",
                                            "If you have found any items that you need help with",
                                            "please let me see them and I will help as much as I can.",
                                        ],
                                    )
                                    .await?;
                                    let ex5: i32 = multi(
                                        cx,
                                        player,
                                        Some(n),
                                        &[
                                            "I actually need help with something else.",
                                            "I didn't find anything in the tomb.",
                                        ],
                                    )
                                    .await?;
                                    if ex5 == 0 {
                                        Box::pin(self.trufitis_chat(
                                            cx,
                                            player,
                                            n,
                                            Trufitus::ACTUALLY_NEED_HELP_WITH_SOMETHING_ELSE,
                                        ))
                                        .await?;
                                    } else if ex5 == 1 {
                                        Box::pin(self.trufitis_chat(
                                            cx,
                                            player,
                                            n,
                                            Trufitus::DIDNT_FIND_ANYTHING_IN_THE_TOMB,
                                        ))
                                        .await?;
                                    }
                                } else if chat == 1 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "That is a shame Bwana, we really do need to act against",
                                            "Rashiliyia soon if we are ever to stand a chance of defeating her.",
                                        ],
                                    )
                                    .await?;
                                    let chat2: i32 = multi(
                                        cx,
                                        player,
                                        Some(n),
                                        &[
                                            "Actually I did find the tomb, I was just joking.",
                                            "I actually need help with something else.",
                                            "I didn't find anything in the tomb.",
                                        ],
                                    )
                                    .await?;
                                    if chat2 == 0 {
                                        npcsay(
                                            cx,
                                            Some(player),
                                            Some(n),
                                            &[
                                                "Well, Bwana, this is no laughing matter.",
                                                "We need to take this very seriously and act now!",
                                                "If you have found any items at the tomb that you need help ",
                                                "with please let me see them and I will help as much as I can.",
                                            ],
                                        )
                                        .await?;
                                        let ex4: i32 = multi(
                                            cx,
                                            player,
                                            Some(n),
                                            &[
                                                "I didn't find anything in the tomb.",
                                                "I actually need help with something else.",
                                            ],
                                        )
                                        .await?;
                                        if ex4 == 0 {
                                            Box::pin(self.trufitis_chat(
                                                cx,
                                                player,
                                                n,
                                                Trufitus::DIDNT_FIND_ANYTHING_IN_THE_TOMB,
                                            ))
                                            .await?;
                                        } else if ex4 == 1 {
                                            Box::pin(self.trufitis_chat(
                                                cx,
                                                player,
                                                n,
                                                Trufitus::ACTUALLY_NEED_HELP_WITH_SOMETHING_ELSE,
                                            ))
                                            .await?;
                                        }
                                    } else if chat2 == 1 {
                                        Box::pin(self.trufitis_chat(
                                            cx,
                                            player,
                                            n,
                                            Trufitus::ACTUALLY_NEED_HELP_WITH_SOMETHING_ELSE,
                                        ))
                                        .await?;
                                    } else if chat2 == 2 {
                                        Box::pin(self.trufitis_chat(
                                            cx,
                                            player,
                                            n,
                                            Trufitus::DIDNT_FIND_ANYTHING_IN_THE_TOMB,
                                        ))
                                        .await?;
                                    }
                                } else if chat == 2 {
                                    Box::pin(self.trufitis_chat(
                                        cx,
                                        player,
                                        n,
                                        Trufitus::ACTUALLY_NEED_HELP_WITH_SOMETHING_ELSE,
                                    ))
                                    .await?;
                                }
                            }
                        } else if player
                            .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                            == 7
                        {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "You may want to start looking for Rashiliyia's Tomb.",
                                    "Do you need extra help with locating it?",
                                ],
                            )
                            .await?;
                            let off: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &[
                                    "Yes please.",
                                    "No thanks, I've got a good idea where it is.",
                                    "I actually need help with something else.",
                                ],
                            )
                            .await?;
                            if off == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "You may like to start checking North of Ah Za Rhoon.",
                                        "There must be some clue as to what to look for when locating",
                                        "the tomb. Was there anything else at the tomb of Bervirius?",
                                    ],
                                )
                                .await?;
                                let off2: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &["Just a Dolmen with some symbols on it.", "Nothing that was significant."],
                                )
                                .await?;
                                if off2 == 0 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Well, what symbols were they, perhaps that will",
                                            "give a clue to the location?",
                                        ],
                                    )
                                    .await?;
                                } else if off2 == 1 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Oh, perhaps you should take another look at them?",
                                            "Any scrap of information might be useful.",
                                        ],
                                    )
                                    .await?;
                                }
                            } else if off == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Well, that is very good Bwana,", "perhaps you should locate it already?"],
                                )
                                .await?;
                            } else if off == 2 {
                                Box::pin(self.trufitis_chat(
                                    cx,
                                    player,
                                    n,
                                    Trufitus::ACTUALLY_NEED_HELP_WITH_SOMETHING_ELSE,
                                ))
                                .await?;
                            }
                        } else if player
                            .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                            == 8
                        {
                            if (player.get_cache(cx)?.has_key(cx, Some("dolmen_zombie"))?
                                && player.get_cache(cx)?.has_key(cx, Some("dolmen_skeleton"))?)
                                && player.get_cache(cx)?.has_key(cx, Some("dolmen_ghost"))?
                            {
                                say(cx, Some(player), Some(n), &["Hello"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Greetings again Bwana.",
                                        "I hope that you have managed to locate Rashiliyias Tomb.",
                                        "Again, if you found any interesting items, please show",
                                        "them to me.",
                                    ],
                                )
                                .await?;
                                let new_menu2: i32 =
                                    multi(cx, player, Some(n), &["What should I do now?", "Thanks!"]).await?;
                                if new_menu2 == 0 {
                                    player.message(cx, Some("Trufitus scratches his head."))?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "Well Bwana, if you have Rashiliyias remains,",
                                            "you need to find a way to put her spirit to rest.",
                                            "Perhaps there was a clue with one of the artifacts",
                                            "that you have?",
                                            "Why not have a look through the artifacts that you have ",
                                            "found and see if there is something clue that might help?",
                                            "If you do not have her remains, ",
                                            "you will need to find them.",
                                        ],
                                    )
                                    .await?;
                                } else if new_menu2 == 1 {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["You're more than welcome Bwana!", "Good luck for the rest of your quest."],
                                    )
                                    .await?;
                                }
                                return Ok(());
                            } else if player.get_cache(cx)?.has_key(cx, Some("rashiliya_corpse"))? {
                                say(cx, Some(player), Some(n), &["Hello..."]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Greetings Bwana, I sense that something dreadful has happened.",
                                        "Mosol Rei has sent word to me to say that the village is over",
                                        "run with Zombies. Tell me, did you find Rashiliyias Tomb?",
                                    ],
                                )
                                .await?;
                                let opt_d: i32 = multi(
                                    cx,
                                    player,
                                    Some(n),
                                    &[
                                        "Yes, I found the tomb.",
                                        "I found Rashiliyias remains but I dropped them.",
                                        "I found nothing.",
                                    ],
                                )
                                .await?;
                                if opt_d == 0 {
                                    npcsay(cx, Some(player), Some(n), &["And what happened then?"]).await?;
                                    let subopt: i32 = multi(
                                        cx,
                                        player,
                                        Some(n),
                                        &["I found Rashiliyias remains but I dropped them.", "I found nothing."],
                                    )
                                    .await?;
                                    if subopt == 0 {
                                        Box::pin(self.trufitis_chat(cx, player, n, Trufitus::DROPED_RASHILIYIA))
                                            .await?;
                                    } else if subopt == 1 {
                                        Box::pin(self.trufitis_chat(cx, player, n, Trufitus::FOUND_NOTHING)).await?;
                                    }
                                } else if opt_d == 1 {
                                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::DROPED_RASHILIYIA)).await?;
                                } else if opt_d == 2 {
                                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::FOUND_NOTHING)).await?;
                                }
                                return Ok(());
                            }
                            say(cx, Some(player), Some(n), &["Hello again.."]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["And greetings to you Bwana!", "Have you found anything new Bwana?"],
                            )
                            .await?;
                            let tomb: i32 = multi(
                                cx,
                                player,
                                Some(n),
                                &[
                                    "Nope, I haven't found anything.",
                                    "Yes, I've found Rashiliyia's Tomb!",
                                    "I get choked when I go into Rashiliyias Tomb.",
                                ],
                            )
                            .await?;
                            if tomb == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Well, that is a pity? Perhaps you should keep on looking?"],
                                )
                                .await?;
                            } else if tomb == 1 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Very good Bwana, this is very good!", "Did you find her remains?"],
                                )
                                .await?;
                                let new_menu: i32 = multi_player_npc_bool_strs(
                                    cx,
                                    player,
                                    Some(n),
                                    false,
                                    &["Yes, In fact I did!", "Nope, I haven't found them yet."],
                                )
                                .await?;
                                //do not send over
                                if new_menu == 0 {
                                    say(cx, Some(player), Some(n), &["Yes, In fact I did!"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "This is truly great Bwana.",
                                            "If you need help with the remains, ",
                                            "please show them to me.",
                                        ],
                                    )
                                    .await?;
                                } else if new_menu == 1 {
                                    say(cx, Some(player), Some(n), &["No, I haven't found them yet."]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &[
                                            "You really need to find the remains before we",
                                            "can hope to defeat her and remove her influence from",
                                            "Shilo village.",
                                        ],
                                    )
                                    .await?;
                                }
                            } else if tomb == 2 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Maybe you have missed something, a special clue?",
                                        "It might be worth searching the temple of Ah Za Rhoon again.",
                                        "Or go back to Bervirius Tomb",
                                        "for a more thorough search.",
                                    ],
                                )
                                .await?;
                            }
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Greetings once again Bwana,", "I have no more news since we last spoke."],
                            )
                            .await?;
                        }
                    }
                    _ => {}
                }
            }
        }
        match c_id {
            Trufitus::DROPED_RASHILIYIA => {
                mes(cx, &["Trufitus looks at you in amazement..."])?;
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I am truly speechless bwana.",
                        "How could you have been so careless.",
                        "You will need to get into her tomb again.",
                        "To see if you can reclaim her remains once more",
                        "Wait...I hear a voice....",
                    ],
                )
                .await?;
                let mut zadimus: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::ZADIMUS.id(), 10)?;
                if zadimus.is_none() {
                    zadimus = addnpc_world_i32_i32_i32(
                        cx,
                        player.get_world(cx)?,
                        NpcId::ZADIMUS.id(),
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                    )?;
                    npcsay(
                        cx,
                        Some(player),
                        zadimus,
                        &[
                            "Rashiliyia has returned to her tomb and her power grows",
                            "you must gain entry to her resting place and",
                            "sanctify her remains in the manner of her son.",
                            "Remember, 'I am the key, but only kin may approach her.'",
                        ],
                    )
                    .await?;
                    mes(cx, &["The apparition fades into nothingness."])?;
                    delay(cx, 3).await?;
                    if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BONE_SHARD.id())? {
                        mes(cx, &["A shard of bone appears on the ground in front of you."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You take the bone shard and place it into your inventory."])?;
                        delay(cx, 3).await?;
                        give(cx, Some(player), ItemId::BONE_SHARD.id(), 1)?;
                    }
                    nn(&zadimus)?.remove(cx)?;
                }
            }
            Trufitus::FOUND_NOTHING => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You really should try to find the tomb.",
                        "It is our only chance if we hope to defeat Rashiliyia!",
                    ],
                )
                .await?;
            }
            Trufitus::DIDNT_FIND_ANYTHING_IN_THE_TOMB => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Maybe you need to look around a little more.",
                        "There must be some small detail at least that can help us",
                    ],
                )
                .await?;
                let chat3: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["I have some items that I need some help with.", "I actually need help with something else."],
                )
                .await?;
                if chat3 == 0 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::SHOW_ME_TEMPLE_ITEMS2)).await?;
                } else if chat3 == 1 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::ACTUALLY_NEED_HELP_WITH_SOMETHING_ELSE))
                        .await?;
                }
            }
            Trufitus::HELP_WITH_ZADIMUS => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "All I know is that Zadimus was a high priest of Zamorak,",
                        "Rashiliyia loved him but he did not return her affections.",
                        "When she become a more powerful sorceress, she attacked the",
                        "Ah Za Rhoon temple to Zamorak that Zadimus built and ",
                        "reduced it to rubble. What his fate was, I do not know. ",
                        "If you find anything relating to him at the temple of ",
                        "Ah Za Rhoon, please let me see it.",
                    ],
                )
                .await?;
                let ex: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "Is there any sacred ground around here?",
                        "I need help with Bervirius.",
                        "I need help with Rashliyia.",
                        "I need some help with the Temple of Ah Za Rhoon.",
                        "Ok, thanks!",
                    ],
                )
                .await?;
                if ex == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "The ground in the centre of the village is very sacred to us",
                            "Maybe you could try there ?",
                        ],
                    )
                    .await?;
                } else if ex == 1 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_BERVIRIUS)).await?;
                } else if ex == 2 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_RASH)).await?;
                } else if ex == 3 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_AH_ZA_RHOON_TEMPLE)).await?;
                } else if ex == 4 {
                    npcsay(cx, Some(player), Some(n), &["You're quite welcome Bwana."]).await?;
                }
            }
            Trufitus::HELP_WITH_AH_ZA_RHOON_TEMPLE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "If you have found the temple, you should search it",
                        "thoroughly and see if there are any clues about",
                        "Rashiliyia.",
                    ],
                )
                .await?;
                let ex3: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "I need help with Rashlilia.",
                        "I need help with Zadimus.",
                        "I have some items that I need help with.",
                        "I need help with Bervirius.",
                        "Ok, thanks!",
                    ],
                )
                .await?;
                //do not send over
                if ex3 == 0 {
                    say(cx, Some(player), Some(n), &["I need help with Rashliyia."]).await?;
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_RASH)).await?;
                } else if ex3 == 1 {
                    say(cx, Some(player), Some(n), &["I need help with Zadimus."]).await?;
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_ZADIMUS)).await?;
                } else if ex3 == 2 {
                    say(cx, Some(player), Some(n), &["I have some items that I need help with."]).await?;
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::SHOW_ME_TEMPLE_ITEMS)).await?;
                } else if ex3 == 3 {
                    say(cx, Some(player), Some(n), &["I need help with Bervirius."]).await?;
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_BERVIRIUS)).await?;
                } else if ex3 == 4 {
                    say(cx, Some(player), Some(n), &["Ok, thanks!"]).await?;
                    npcsay(cx, Some(player), Some(n), &["You're quite welcome Bwana."]).await?;
                }
            }
            Trufitus::HELP_WITH_BERVIRIUS => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Bervirius is the Son of Rashiliyia.",
                        "His tomb may hold some clues as to how",
                        "Rashiliyia may be defeated.",
                    ],
                )
                .await?;
                let ex2: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "I need help with Zadimus.",
                        "I have some items that I need help with.",
                        "I need help with Rashliyia.",
                        "I need some help with the Temple of Ah Za Rhoon.",
                        "Ok, thanks!",
                    ],
                )
                .await?;
                if ex2 == 0 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_ZADIMUS)).await?;
                } else if ex2 == 1 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::SHOW_ME_TEMPLE_ITEMS)).await?;
                } else if ex2 == 2 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_RASH)).await?;
                } else if ex2 == 3 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_AH_ZA_RHOON_TEMPLE)).await?;
                } else if ex2 == 4 {
                    npcsay(cx, Some(player), Some(n), &["You're quite welcome Bwana."]).await?;
                }
            }
            Trufitus::HELP_WITH_RASH => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "We need to find Rashiliyia's resting place ",
                        "and learn how to put her spirit to rest. ",
                        "You may find some clues to her resting place",
                        "in Ah Za Rhoon or Bervirius Tomb.",
                    ],
                )
                .await?;
                let b: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "I need help with Zadimus.",
                        "I have some items that I need help with.",
                        "I need help with Bervirius.",
                        "I need some help with the Temple of Ah Za Rhoon.",
                        "Ok, thanks!",
                    ],
                )
                .await?;
                if b == 0 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_ZADIMUS)).await?;
                } else if b == 1 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::SHOW_ME_TEMPLE_ITEMS)).await?;
                } else if b == 2 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_BERVIRIUS)).await?;
                } else if b == 3 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_AH_ZA_RHOON_TEMPLE)).await?;
                } else if b == 4 {
                    npcsay(cx, Some(player), Some(n), &["You're quite welcome Bwana."]).await?;
                }
            }
            Trufitus::ACTUALLY_NEED_HELP_WITH_SOMETHING_ELSE => {
                npcsay(cx, Some(player), Some(n), &["What could I possibly help you with Bwana?"]).await?;
                let c: i32 = multi_player_npc_bool_strs(
                    cx,
                    player,
                    Some(n),
                    false,
                    &[
                        "I need help with Rashiliyia.",
                        "I need help with Zadimus.",
                        "I have some items that I need help with.",
                        "I need help with Bervirius.",
                        "Ok, thanks!",
                    ],
                )
                .await?;
                //do not send over
                if c == 0 {
                    say(cx, Some(player), Some(n), &["I need help with Rashliyia."]).await?;
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_RASH)).await?;
                } else if c == 1 {
                    say(cx, Some(player), Some(n), &["I need help with Zadimus."]).await?;
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_ZADIMUS)).await?;
                } else if c == 2 {
                    say(cx, Some(player), Some(n), &["I have some items that I need help with."]).await?;
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::SHOW_ME_TEMPLE_ITEMS)).await?;
                } else if c == 3 {
                    say(cx, Some(player), Some(n), &["I need help with Bervirius."]).await?;
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_BERVIRIUS)).await?;
                } else if c == 4 {
                    say(cx, Some(player), Some(n), &["Ok, thanks!"]).await?;
                    npcsay(cx, Some(player), Some(n), &["You're quite welcome Bwana."]).await?;
                }
            }
            Trufitus::WHAT_DO_YOU_KNOW_ABOUT_MOSEL_REI => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I know he is a brave warrior, he lives in a village south of here.",
                        "Your journeys have taken you far!",
                    ],
                )
                .await?;
                let opt: i32 =
                    multi(cx, player, Some(n), &["What do you know about Rashiliyia?", "Do you trust him?"]).await?;
                if opt == 0 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::WHAT_DO_YOU_KNOW_ABOUT_RASHILIYIA)).await?;
                } else if opt == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "He is a little headstrong, but for the right reasons.",
                            "I think he is generally to be trusted.",
                        ],
                    )
                    .await?;
                    let opt2: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["What do you know about Rashiliyia?", "Mosol Rei said something about a legend?"],
                    )
                    .await?;
                    if opt2 == 0 {
                        Box::pin(self.trufitis_chat(cx, player, n, Trufitus::WHAT_DO_YOU_KNOW_ABOUT_RASHILIYIA))
                            .await?;
                    } else if opt2 == 1 {
                        Box::pin(self.trufitis_chat(cx, player, n, Trufitus::SOMETHING_ABOUT_A_LEGEND)).await?;
                    }
                }
            }
            Trufitus::WHAT_DO_YOU_KNOW_ABOUT_RASHILIYIA => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Hmmm, it's been a long time since I heard that name.",
                        "She is the Queen of the Undead.",
                        "and a more fearsome enemy you will be unlikely to find.",
                        "I fear that you bring me news that she has returned to plague us once again?",
                        "Alas I know of no weakness that she has.",
                    ],
                )
                .await?;
                let opt3: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "So there is nothing we can do?",
                        "Should I start to evacuate the island?",
                        "Mosol Rei said something about a legend?",
                    ],
                )
                .await?;
                if opt3 == 0 {
                    npcsay(cx, Some(player), Some(n), &["Not that I can think of"]).await?;
                    let opt8: i32 =
                        multi(cx, player, Some(n), &["Oh, ok!", "Should I start to evacuate the Island?"]).await?;
                    if opt8 == 0 {
                        Box::pin(self.trufitis_chat(cx, player, n, Trufitus::OH_OK)).await?;
                    } else if opt8 == 1 {
                        Box::pin(self.trufitis_chat(cx, player, n, Trufitus::EVACUATE_ISLAND)).await?;
                    }
                } else if opt3 == 1 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::EVACUATE_ISLAND)).await?;
                } else if opt3 == 2 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::SOMETHING_ABOUT_A_LEGEND)).await?;
                }
            }
            Trufitus::SOMETHING_ABOUT_A_LEGEND => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Ah, yes, there is a legend, but it is lost in the midst of antiquity...",
                        "The last place to hold any details regarding this mystery",
                        "was in the temple of Ah-Za_Rhoon",
                        "And that has long since vanished, it crumbled into dust.",
                    ],
                )
                .await?;
                let opt4: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["Why was it called Ah Za Rhoon?", "Do you know anything more about the temple?"],
                )
                .await?;
                if opt4 == 0 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::AH_ZA_RHOON)).await?;
                } else if opt4 == 1 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::MORE_ABOUT_THE_TEMPLE)).await?;
                }
            }
            Trufitus::MORE_ABOUT_THE_TEMPLE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Not much",
                        "I would say that is about it...",
                        "Even the great priest Zadimus who built the temple did not survive.",
                        "Some say that Rashiliyia caused the temple to colapse.",
                        "She was angry at Zadimus for not returning her affections.",
                        "She was a great sorceress even before they met.",
                    ],
                )
                .await?;
                let opt6: i32 = multi(cx, player, Some(n), &["Tell me more", "Are there any traps there?"]).await?;
                if opt6 == 0 {
                    npcsay(cx, Some(player), Some(n), &["I don't know anymore.", "You're very demanding aren't you!"])
                        .await?;
                } else if opt6 == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "How am I supposed to know?",
                            "Alot of what I know is most probably wrong",
                            "But some of it seems right to me.",
                            "Excuse me but I must get back to my studies.",
                        ],
                    )
                    .await?;
                }
            }
            Trufitus::EVACUATE_ISLAND => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Yes, that may be a good idea",
                        "Many people could die!",
                        "If only there was a way to defeat her!",
                    ],
                )
                .await?;
                let opt7: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["Mosol Rei said something about a legend?", "Will you pack your things now?"],
                )
                .await?;
                if opt7 == 0 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::SOMETHING_ABOUT_A_LEGEND)).await?;
                } else if opt7 == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I will wait and see what will happen.",
                            "Maybe she does not have the power to strike too far from her resting place?",
                            "But there are many things that I need to do now",
                        ],
                    )
                    .await?;
                    let opt9: i32 = multi(cx, player, Some(n), &["Is her resting place important?", "Oh, ok!"]).await?;
                    if opt9 == 0 {
                        Box::pin(self.trufitis_chat(cx, player, n, Trufitus::RESTING_PLACE)).await?;
                    } else if opt9 == 1 {
                        Box::pin(self.trufitis_chat(cx, player, n, Trufitus::OH_OK)).await?;
                    }
                }
            }
            Trufitus::THANKS_FOR_THE_INFORMATION => {
                npcsay(cx, Some(player), Some(n), &["What information?"]).await?;
                mes(cx, &["Trufitus looks at you blankly, then wanders off."])?;
                delay(cx, 3).await?;
                npcsay(cx, Some(player), Some(n), &["Hmmm, well, you are welcome bwana."]).await?;
            }
            Trufitus::AH_ZA_RHOON => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "It is from an ancient language.",
                        "The direct translation is...",
                        "'Magnificence floating on water'",
                        "But my research makes me believe that the temple was built on land",
                        "And most likely between large bodies of water, for example large lakes.",
                        "However, many people have searched for the temple, and have failed.",
                        "I would hate to see you waste your time on a pointless search like that.",
                    ],
                )
                .await?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == 1 {
                    player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE, 2)?;
                }
                let opt5: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["Thanks for the information!", "Do you know anything more about the temple?"],
                )
                .await?;
                if opt5 == 0 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::THANKS_FOR_THE_INFORMATION)).await?;
                } else if opt5 == 1 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::MORE_ABOUT_THE_TEMPLE)).await?;
                }
            }
            Trufitus::OH_OK => {
                npcsay(cx, Some(player), Some(n), &["Yes, it's a bit sad really, I liked that village."]).await?;
                mes(cx, &["Trufitus seems deeply touched..."])?;
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["Well, I hope you will excuse me, but I need to get back to my studies."],
                )
                .await?;
            }
            Trufitus::WEAKNESS => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I am not sure, but the legend about her certainly is long",
                        "It's a pity that the temple of Ah Za Rhoon has crumbled",
                        "as there my be some clues that could help us to defeat her.",
                        "Usually, the largest problem is locating her resting place.",
                    ],
                )
                .await?;
                let opt12: i32 =
                    multi(cx, player, Some(n), &["Why was it called Ah Za Rhoon?", "Is her resting place important?"])
                        .await?;
                if opt12 == 0 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::AH_ZA_RHOON)).await?;
                } else if opt12 == 1 {
                    Box::pin(self.trufitis_chat(cx, player, n, Trufitus::RESTING_PLACE)).await?;
                }
            }
            Trufitus::RESTING_PLACE => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Only a few people ever reported seeing a ghost like wraith",
                        "It only ever appeared in the place where her bones were laid to rest",
                        "Of course, she only has to get one of her minions to move the bones",
                        "And she has a new land to unleash her undead plague.",
                    ],
                )
                .await?;
                let opt10: i32 = multi(cx, player, Some(n), &["What are minions?", "What are onions?"]).await?;
                if opt10 == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Minions are the fiendish undead creatures that she controls.",
                            "She has very few living worshippers, but they need to be dealt with at some point",
                            "Usually a strong creature of some sort will be guarding her remains",
                            "And of course, she is a very powerful spell caster herself ",
                            "Not to be tackled lightly",
                        ],
                    )
                    .await?;
                    let opt13: i32 =
                        multi(cx, player, Some(n), &["Thanks for the information!", "Does she have any weaknesses?"])
                            .await?;
                    if opt13 == 0 {
                        Box::pin(self.trufitis_chat(cx, player, n, Trufitus::THANKS_FOR_THE_INFORMATION)).await?;
                    } else if opt13 == 1 {
                        Box::pin(self.trufitis_chat(cx, player, n, Trufitus::WEAKNESS)).await?;
                    }
                } else if opt10 == 1 {
                    mes(cx, &["Trufitus looks at you blankly"])?;
                    delay(cx, 3).await?;
                    npcsay(cx, Some(player), Some(n), &["Surely you mean Minions?"]).await?;
                    say(
                        cx,
                        Some(player),
                        Some(n),
                        &["Yes of course, I mean Minions, what made you think I said Onions?"],
                    )
                    .await?;
                    mes(cx, &["Trufitus frowns at you but continues about...minions..."])?;
                    delay(cx, 3).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Minions are the fiendish undead creatures that Rashiliyia controls.",
                            "She has very few living worshippers, but they need to be dealt with at some point",
                            "Usually a strong creature of some sort will be guarding the bones",
                            "And it is not to be tackled lightly",
                        ],
                    )
                    .await?;
                    let opt11: i32 =
                        multi(cx, player, Some(n), &["Thanks for the information!", "Does she have any weaknesses?"])
                            .await?;
                    if opt11 == 0 {
                        Box::pin(self.trufitis_chat(cx, player, n, Trufitus::THANKS_FOR_THE_INFORMATION)).await?;
                    } else if opt11 == 1 {
                        Box::pin(self.trufitis_chat(cx, player, n, Trufitus::WEAKNESS)).await?;
                    }
                }
            }
            Trufitus::SHOW_ME_TEMPLE_ITEMS2 => {
                Box::pin(self.show_me_items_dialogue(cx, player, n, 1)).await?;
            }
            Trufitus::SHOW_ME_TEMPLE_ITEMS => {
                Box::pin(self.show_me_items_dialogue(cx, player, n, 0)).await?;
            }
            Trufitus::KEYS_AND_KIN => {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Hmmm, maybe it's a clue of some kind?",
                        "Well, Rashiliyias only kin, Bervirius, is entombed",
                        "on a small island which lies to the South West.",
                        "I will do some research into this as well.",
                        "But I think we must take this clue literally",
                        "and get some item that belonged to Bervirius",
                        "as it may be the only way to approach Rashiliyia.",
                    ],
                )
                .await?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == 4 {
                    player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE, 5)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn show_me_items_dialogue(&self, cx: &Cx, player: Player, n: Npc, path: i32) -> Result<()> {
        if path == 0 {
            npcsay(cx, Some(player), Some(n), &["Well, just let me see the item and I'll help as much as I can."])
                .await?;
        } else if path == 1 {
            npcsay(cx, Some(player), Some(n), &["Well, just show me the items and I'll help as much as I can."])
                .await?;
        }
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? >= 6 {
            let opt_temp: i32 = multi(
                cx,
                player,
                Some(n),
                &[
                    "I need help with Zadimus.",
                    "I need help with Bervirius.",
                    "I need help with Rashliyia.",
                    "I need some help with the Temple of Ah Za Rhoon.",
                    "Ok, thanks!",
                ],
            )
            .await?;
            if opt_temp == 0 {
                Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_BERVIRIUS)).await?;
            } else if opt_temp == 1 {
                Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_RASH)).await?;
            } else if opt_temp == 2 {
                Box::pin(self.trufitis_chat(cx, player, n, Trufitus::HELP_WITH_AH_ZA_RHOON_TEMPLE)).await?;
            } else if opt_temp == 3 {
                npcsay(cx, Some(player), Some(n), &["You're quite welcome Bwana."]).await?;
            }
            return Ok(());
        }
        //no stone-plaque in bank or inventory
        if (!nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::STONE_PLAQUE.id())?)
            && (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::STONE_PLAQUE.id())?)
        {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["Look for something that can identify the place.", "Leave no stone unturned."],
            )
            .await?;
        } else {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["We need to identify that the place you have found", "is indeed Ah Za Rhoon."],
            )
            .await?;
        }
        //player has not explored inner Ah Za Rhoon
        if !player.get_cache(cx)?.has_key(cx, Some("obtained_shilo_info"))? {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Look for details of Rashiliyias Kin, these may be well hidden.",
                    "There is a legend about Rashiliyia, look for it in the temple.",
                    "Look for something relating to Zadimus at the temple.",
                    "And best of luck!",
                ],
            )
            .await?;
        } else {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "Any scrolls or information about Rashiliyias Kin would be helpful",
                    "Have you got any items concerning Rashiliyia?",
                    "If so, please show me them.",
                    "There must be something relating to Zadimus at the temple",
                    "Did you find anything? If so, let me see it.",
                    "And best of luck!",
                ],
            )
            .await?;
        }
        Ok(())
    }
    pub fn has_cache_key_set_true(&self, cx: &Cx, player: Player, key: String) -> Result<bool> {
        return Ok(player.get_cache(cx)?.has_key(cx, Some(&key))? && player.get_cache(cx)?.get_boolean(cx, Some(&key))?);
    }
}
impl QuestInterface for Jungle_Potion {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::JUNGLE_POTION);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Jungle potion (members)".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.jungle_potion.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(true);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("You gain experience in Herblaw !"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.jungle_potion.get().reward(cx)?;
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
            player.get_cache(cx)?.store(cx, Some("jungle_completed"), true)?;
            Ok(())
        })
    }
}
impl OpBoundTrigger for Jungle_Potion {
    fn block_op_bound(&self, cx: &Cx, player: Player, obj: GameObject, click: i32) -> Result<bool> {
        return Ok(obj.get_id(cx)? == QuestObjects::ROGUES_PURSE_WALL);
    }
    fn on_op_bound<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, click: i32) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if is_object(cx, obj, QuestObjects::ROGUES_PURSE_WALL)? {
                if (((!player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::UNIDENTIFIED_ROGUES_PURSE.id(),
                    Some(false),
                )?) && (!player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::ROGUES_PURSE.id(),
                    Some(false),
                )?)) && (!self.has_cache_key_set_true(cx, player, "got_rogues_purse".to_string())?))
                    && at_quest_stage(cx, player, self.rc(), 5)?
                {
                    mes(cx, &["Small amounts of herb fungus are growing at the base of this cavern wall"])?;
                    delay(cx, 3).await?;
                    addobject(
                        cx,
                        ItemId::UNIDENTIFIED_ROGUES_PURSE.id(),
                        1,
                        player.get_x(cx)?,
                        player.get_y(cx)?,
                        player,
                    )?;
                    player.get_cache(cx)?.store(cx, Some("got_rogues_purse"), true)?;
                } else {
                    player.message(cx, Some("You find nothing of interest."))?;
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for Jungle_Potion {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((((obj.get_id(cx)? == QuestObjects::SNAKE_JUNGLE_VINE)
            || is_object(cx, obj, QuestObjects::ARDRIGAL_PALM_TREE)?)
            || is_object(cx, obj, QuestObjects::SITO_SCORCHED_EARTH)?)
            || is_object(cx, obj, QuestObjects::VOLENCIA_ROCKS)?);
    }
    //Trufitus to drop trick, unless the player is on the legends quest (for snakes weed + ardrigal)
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if is_object(cx, obj, QuestObjects::SNAKE_JUNGLE_VINE)? {
                if (!at_quest_stage(cx, player, self.rc(), 1)?)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 0)
                {
                    player.message(cx, Some("Yep, it looks like a vine..."))?;
                    return Ok(());
                }
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 1)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? <= 6)
                {
                    player.message(cx, Some("Yep, it looks like a vine..."))?;
                    return Ok(());
                }
                if ((!player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::UNIDENTIFIED_SNAKE_WEED.id(),
                    Some(false),
                )?) && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SNAKE_WEED.id(), Some(false))?))
                    && ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 6)
                        || ((!self.has_cache_key_set_true(cx, player, "got_snake_weed".to_string())?)
                            && at_quest_stage(cx, player, self.rc(), 1)?))
                {
                    mes(cx, &["Small amounts of a herb are growing near this vine"])?;
                    delay(cx, 3).await?;
                    addobject(cx, ItemId::UNIDENTIFIED_SNAKE_WEED.id(), 1, obj.get_x(cx)?, obj.get_y(cx)?, player)?;
                    if at_quest_stage(cx, player, self.rc(), 1)? {
                        player.get_cache(cx)?.store(cx, Some("got_snake_weed"), true)?;
                    }
                } else {
                    player.message(cx, Some("Yep, it looks like a vine..."))?;
                }
            } else if is_object(cx, obj, QuestObjects::ARDRIGAL_PALM_TREE)? {
                if (player.get_quest_stage_quest_interface(cx, self.rc())? < 1)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? == 0)
                {
                    player.message(cx, Some("You find nothing of interest this time, sorry!"))?;
                    return Ok(());
                }
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 1)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? <= 6)
                {
                    player.message(cx, Some("You find nothing of interest this time, sorry!"))?;
                    return Ok(());
                }
                if ((!player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::UNIDENTIFIED_ARDRIGAL.id(),
                    Some(false),
                )?) && (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ARDRIGAL.id(), Some(false))?))
                    && ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? >= 6)
                        || ((!self.has_cache_key_set_true(cx, player, "got_ardigal".to_string())?)
                            && at_quest_stage(cx, player, self.rc(), 2)?))
                {
                    mes(cx, &["You find a herb plant growing at the base of the palm"])?;
                    delay(cx, 3).await?;
                    addobject(cx, ItemId::UNIDENTIFIED_ARDRIGAL.id(), 1, obj.get_x(cx)?, obj.get_y(cx)?, player)?;
                    if at_quest_stage(cx, player, self.rc(), 2)? {
                        player.get_cache(cx)?.store(cx, Some("got_ardigal"), true)?;
                    }
                } else {
                    player.message(cx, Some("You find nothing of interest this time, sorry!"))?;
                }
            } else if is_object(cx, obj, QuestObjects::SITO_SCORCHED_EARTH)? {
                if (((!player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::UNIDENTIFIED_SITO_FOIL.id(),
                    Some(false),
                )?) && (!player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::SITO_FOIL.id(),
                    Some(false),
                )?)) && (!self.has_cache_key_set_true(cx, player, "got_sito_foil".to_string())?))
                    && at_quest_stage(cx, player, self.rc(), 3)?
                {
                    mes(cx, &["A small herb plant is growing in the scorched soil."])?;
                    delay(cx, 3).await?;
                    addobject(cx, ItemId::UNIDENTIFIED_SITO_FOIL.id(), 1, obj.get_x(cx)?, obj.get_y(cx)?, player)?;
                    player.get_cache(cx)?.store(cx, Some("got_sito_foil"), true)?;
                } else {
                    player.message(cx, Some("You just find scorched earth."))?;
                }
            } else if is_object(cx, obj, QuestObjects::VOLENCIA_ROCKS)? {
                if (((!player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::UNIDENTIFIED_VOLENCIA_MOSS.id(),
                    Some(false),
                )?) && (!player.get_carried_items(cx)?.has_catalog_id(
                    cx,
                    ItemId::VOLENCIA_MOSS.id(),
                    Some(false),
                )?)) && (!self.has_cache_key_set_true(cx, player, "got_volencia_moss".to_string())?))
                    && at_quest_stage(cx, player, self.rc(), 4)?
                {
                    mes(cx, &["Small amounts of herb moss are growing at the base of this rock"])?;
                    delay(cx, 3).await?;
                    addobject(cx, ItemId::UNIDENTIFIED_VOLENCIA_MOSS.id(), 1, obj.get_x(cx)?, obj.get_y(cx)?, player)?;
                    player.get_cache(cx)?.store(cx, Some("got_volencia_moss"), true)?;
                } else {
                    player.message(cx, Some("You find nothing of interest."))?;
                }
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for Jungle_Potion {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::TRUFITUS.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::TRUFITUS.id() {
                self.trufitis_chat(cx, player, n, -1).await?;
            }
            Ok(())
        })
    }
}
//herbs should only be obtainable if player is assigned to find them, must pass with
pub struct Trufitus {
    me: Weak<Trufitus>,
}
impl Trufitus {
    pub const WHAT_DO_YOU_KNOW_ABOUT_MOSEL_REI: i32 = 0;
    pub const WHAT_DO_YOU_KNOW_ABOUT_RASHILIYIA: i32 = 1;
    pub const SOMETHING_ABOUT_A_LEGEND: i32 = 2;
    pub const MORE_ABOUT_THE_TEMPLE: i32 = 3;
    pub const EVACUATE_ISLAND: i32 = 4;
    pub const THANKS_FOR_THE_INFORMATION: i32 = 5;
    pub const AH_ZA_RHOON: i32 = 6;
    pub const RESTING_PLACE: i32 = 7;
    pub const OH_OK: i32 = 8;
    pub const WEAKNESS: i32 = 9;
    pub const SHOW_ME_TEMPLE_ITEMS: i32 = 10;
    pub const SHOW_ME_TEMPLE_ITEMS2: i32 = 11;
    pub const KEYS_AND_KIN: i32 = 12;
    pub const ACTUALLY_NEED_HELP_WITH_SOMETHING_ELSE: i32 = 13;
    pub const HELP_WITH_RASH: i32 = 14;
    pub const HELP_WITH_ZADIMUS: i32 = 15;
    pub const HELP_WITH_BERVIRIUS: i32 = 16;
    pub const HELP_WITH_AH_ZA_RHOON_TEMPLE: i32 = 17;
    pub const DIDNT_FIND_ANYTHING_IN_THE_TOMB: i32 = 18;
    pub const DROPED_RASHILIYIA: i32 = 19;
    pub const FOUND_NOTHING: i32 = 20;
    pub fn new(cx: &Cx) -> Result<Rc<Trufitus>> {
        Ok(Rc::new_cyclic(|me| Trufitus { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Trufitus> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct QuestObjects {
    me: Weak<QuestObjects>,
}
impl QuestObjects {
    pub const SNAKE_JUNGLE_VINE: i32 = 564;
    pub const ARDRIGAL_PALM_TREE: i32 = 553;
    pub const SITO_SCORCHED_EARTH: i32 = 554;
    pub const VOLENCIA_ROCKS: i32 = 555;
    pub const ROGUES_PURSE_WALL: i32 = 151;
    pub fn new(cx: &Cx) -> Result<Rc<QuestObjects>> {
        Ok(Rc::new_cyclic(|me| QuestObjects { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<QuestObjects> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
