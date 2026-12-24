// Translated from fastrsc/content/plugins/authentic/quests/members/digsite/DigsiteExaminer.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct DigsiteExaminer {
    me: Weak<DigsiteExaminer>,
    pub correct_answers: Field<i32>,
}
impl DigsiteExaminer {
    pub fn new(cx: &Cx) -> Result<Rc<DigsiteExaminer>> {
        #[allow(unused_mut)]
        let mut this_correct_answers: i32 = 0;
        Ok(Rc::new_cyclic(|me| DigsiteExaminer { me: me.clone(), correct_answers: Field::new(this_correct_answers) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DigsiteExaminer> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn digsite_examiner_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if n.get_id(cx)? == NpcId::EXAMINER.id() {
            if c_id == (-1) {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? {
                    -1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hi there",
                                "My colleague tells me you helped to uncover",
                                "A hidden altar to the god zaros",
                                "A great scholar and archaeologist indeed!",
                                "Good health and prosperity to you",
                            ],
                        )
                        .await?;
                        let final_menu: i32 =
                            multi(cx, player, Some(n), &["Thanks!", "I have lost my trowel!"]).await?;
                        if final_menu == 1 {
                            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TROWEL.id(), Some(false))? {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Really ?", "Look in your backpack and make sure first"],
                                )
                                .await?;
                            } else {
                                give(cx, Some(player), ItemId::TROWEL.id(), 1)?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Deary me.. that was a good one as well",
                                        "It's a good job I have another",
                                        "Here you go",
                                    ],
                                )
                                .await?;
                            }
                        }
                    }
                    0 => {
                        say(cx, Some(player), Some(n), &["Hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Ah hello there",
                                "I am the resident lecturer on antiquities and artifacts",
                                "I also set the earth sciences exams",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["earth sciences ?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["That is right dear", "The world of RuneScape holds many wonders beneath it's surface"],
                        )
                        .await?;
                        let menu: i32 = multi(cx, player, Some(n), &["Can I take an exam ?", "Interesting..."]).await?;
                        if menu == 0 {
                            /*
                             * Start of Digsite Quest.
                             */
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "You can if you get this letter of recommendation stamped",
                                    "By the curator of varrock museum",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Oh right, I'll see what I can do"]).await?;
                            give(cx, Some(player), ItemId::UNSTAMPED_LETTER_OF_RECOMMENDATION.id(), 1)?;
                            player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE, 1)?;
                        } else if menu == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["You could gain much with an understanding of the world below"],
                            )
                            .await?;
                        }
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["Hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Hello again"]).await?;
                        if player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::STAMPED_LETTER_OF_RECOMMENDATION.id(),
                            Some(false),
                        )? {
                            say(cx, Some(player), Some(n), &["Here is the stamped letter you asked for"]).await?;
                            // The letter may be gone by the end of the talk, a deliberate deviation (design §2, U179).
                            if player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::STAMPED_LETTER_OF_RECOMMENDATION.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE, 2)?;
                            npcsay(cx, Some(player), Some(n), &["Good good, we will begin the exam..."]).await?;
                            Box::pin(self.digsite_examiner_dialogue(
                                cx,
                                player,
                                n,
                                ExaminerNPC::START_EXAM_AND_MENU_ONE,
                            ))
                            .await?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["I am still waiting for your stamped letter of recommendation"],
                            )
                            .await?;
                            let opt: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["I have lost the letter you gave me", "All right I'll try and get it"],
                            )
                            .await?;
                            //do not send over
                            if opt == 0 {
                                say(cx, Some(player), Some(n), &["I have lost the letter you gave me"]).await?;
                                if player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::UNSTAMPED_LETTER_OF_RECOMMENDATION.id(),
                                    Some(false),
                                )? {
                                    npcsay(cx, Some(player), Some(n), &["Oh now come on", "You have it with you!"])
                                        .await?;
                                } else {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["That was foolish!", "Take this one and keep it safe this time..."],
                                    )
                                    .await?;
                                    give(cx, Some(player), ItemId::UNSTAMPED_LETTER_OF_RECOMMENDATION.id(), 1)?;
                                }
                            } else if opt == 1 {
                                say(cx, Some(player), Some(n), &["All right i'll try and get it"]).await?;
                                npcsay(cx, Some(player), Some(n), &["I am sure you wont get any problems"]).await?;
                            }
                        }
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["Hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Hello again", "Are you ready for another shot at the exam ?"],
                        )
                        .await?;
                        let opt2: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Yes I certainly am", "No, not at the moment"],
                        )
                        .await?;
                        //do not send over
                        if opt2 == 0 {
                            say(cx, Some(player), Some(n), &["Yes I certainly am"]).await?;
                            Box::pin(self.digsite_examiner_dialogue(
                                cx,
                                player,
                                n,
                                ExaminerNPC::START_EXAM_AND_MENU_ONE,
                            ))
                            .await?;
                        } else if opt2 == 1 {
                            say(cx, Some(player), Some(n), &["Sorry, I didn't mean to disturb you..."]).await?;
                            npcsay(cx, Some(player), Some(n), &["Oh, no problem at all"]).await?;
                        }
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["Hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Hi there"]).await?;
                        let opt3: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "I am ready for the next exam section",
                                "I am stuck on a question",
                                "Sorry, I didn't mean to disturb you...",
                                "I have lost my trowel!",
                            ],
                        )
                        .await?;
                        if opt3 == 0 {
                            Box::pin(self.digsite_examiner_dialogue(
                                cx,
                                player,
                                n,
                                ExaminerNPC::START_EXAM2_AND_MENU_ONE,
                            ))
                            .await?;
                        } else if opt3 == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well well, have you not been doing your studies ?",
                                    "I am not going to give you the answers",
                                    "Talk to the other students and remember the answers",
                                ],
                            )
                            .await?;
                        } else if opt3 == 2 {
                            npcsay(cx, Some(player), Some(n), &["Oh, no problem at all"]).await?;
                        } else if opt3 == 3 {
                            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TROWEL.id(), Some(false))? {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Really ?", "Look in your backpack and make sure first"],
                                )
                                .await?;
                            } else {
                                give(cx, Some(player), ItemId::TROWEL.id(), 1)?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Deary me.. that was a good one as well",
                                        "It's a good job I have another",
                                        "Here you go",
                                    ],
                                )
                                .await?;
                            }
                        }
                    }
                    4 => {
                        say(cx, Some(player), Some(n), &["Hello"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Ah hello again"]).await?;
                        let opt4: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "I am ready for the last part of the exam",
                                "I am stuck on a question",
                                "Sorry, I didn't mean to disturb you...",
                                "I have lost my trowel!",
                            ],
                        )
                        .await?;
                        if opt4 == 0 {
                            Box::pin(self.digsite_examiner_dialogue(
                                cx,
                                player,
                                n,
                                ExaminerNPC::START_EXAM3_AND_MENU_ONE,
                            ))
                            .await?;
                        } else if opt4 == 1 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well well, have you not been doing your studies ?",
                                    "I am not going to give you the answers",
                                    "Talk to the other students and remember the answers",
                                ],
                            )
                            .await?;
                        } else if opt4 == 2 {
                            npcsay(cx, Some(player), Some(n), &["Oh, no problem at all"]).await?;
                        } else if opt4 == 3 {
                            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TROWEL.id(), Some(false))? {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Really ?", "Look in your backpack and make sure first"],
                                )
                                .await?;
                            } else {
                                give(cx, Some(player), ItemId::TROWEL.id(), 1)?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Deary me.. that was a good one as well",
                                        "It's a good job I have another",
                                        "Here you go",
                                    ],
                                )
                                .await?;
                            }
                        }
                    }
                    5 | 6 => {
                        say(cx, Some(player), Some(n), &["Hello"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hi",
                                "You have finished all the earth science exams now",
                                "Congratulations on your graduation",
                                "You now have free access to dig anywhere on the digsite",
                            ],
                        )
                        .await?;
                        let opt5: i32 = multi(cx, player, Some(n), &["Thanks!", "I have lost my trowel!"]).await?;
                        if opt5 == 1 {
                            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TROWEL.id(), Some(false))? {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Really ?", "Look in your backpack and make sure first"],
                                )
                                .await?;
                            } else {
                                give(cx, Some(player), ItemId::TROWEL.id(), 1)?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Deary me.. that was a good one as well",
                                        "It's a good job I have another",
                                        "Here you go",
                                    ],
                                )
                                .await?;
                            }
                        }
                    }
                    _ => {}
                }
            }
            match c_id {
                ExaminerNPC::START_EXAM_AND_MENU_ONE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Okay, we will start with the first level exam:",
                            "Earth sciences level 1 - Beginner",
                            "Question 1 - Earth sciences overview...",
                            "Can you tell me what earth sciences is ?",
                        ],
                    )
                    .await?;
                    self.correct_answers.set(0);
                    let mut menu1: i32 = 0;
                    if (player.get_cache(cx)?.has_key(cx, Some("student_orange_c"))?
                        && player.get_cache(cx)?.has_key(cx, Some("student_green_c"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("student_purple_c"))?
                    {
                        menu1 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "The study of the earth, It's contents and It's history",
                                "The study of planets, and the history of forming worlds",
                                "The combination of all skills applied to the working of the earth",
                            ],
                        )
                        .await?;
                    //do not send over
                    } else {
                        menu1 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &[
                                "The study of gardening, planting and fruiting vegetation",
                                "The study of planets, and the history of worlds",
                                "The combination of all skills applied to the working of the earth",
                            ],
                        )
                        .await?;
                        //do not send over
                    }
                    if menu1 == 0 {
                        if (player.get_cache(cx)?.has_key(cx, Some("student_orange_c"))?
                            && player.get_cache(cx)?.has_key(cx, Some("student_green_c"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("student_purple_c"))?
                        {
                            say(cx, Some(player), Some(n), &["The study of the earth, It's contents and It's history"])
                                .await?;
                            self.correct_answers.set(self.correct_answers.get() + 1);
                        } else {
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["The study of gardening, planting and fruiting vegetation"],
                            )
                            .await?;
                        }
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM_MENU_TWO))
                            .await?;
                    } else if menu1 == 1 {
                        say(cx, Some(player), Some(n), &["The study of planets, and the history of forming worlds"])
                            .await?;
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM_MENU_TWO))
                            .await?;
                    } else if menu1 == 2 {
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &["The combination of all skills applied to the working of the earth"],
                        )
                        .await?;
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM_MENU_TWO))
                            .await?;
                    }
                }
                ExaminerNPC::START_EXAM_MENU_TWO => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Okay, next question...",
                            "Earth sciences level 1",
                            "Question 2 - Elligibility",
                            "Can you tell me what people are allowed to use the digsite ?",
                        ],
                    )
                    .await?;
                    let mut menu2: i32 = 0;
                    if (player.get_cache(cx)?.has_key(cx, Some("student_orange_c"))?
                        && player.get_cache(cx)?.has_key(cx, Some("student_green_c"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("student_purple_c"))?
                    {
                        menu2 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Professors, students and workmen only",
                                "Local residents, and contractors only",
                                "All that have passed the appropriate earth sciences exam",
                            ],
                        )
                        .await?;
                    } else {
                        menu2 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Magic users, miners and their escorts",
                                "Professors, students and workmen only",
                                "Local residents, and contractors only",
                            ],
                        )
                        .await?;
                    }
                    if menu2 == 0 {
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM_MENU_THREE))
                            .await?;
                    } else if menu2 == 1 {
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM_MENU_THREE))
                            .await?;
                    } else if menu2 == 2 {
                        if (player.get_cache(cx)?.has_key(cx, Some("student_orange_c"))?
                            && player.get_cache(cx)?.has_key(cx, Some("student_green_c"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("student_purple_c"))?
                        {
                            self.correct_answers.set(self.correct_answers.get() + 1);
                        }
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM_MENU_THREE))
                            .await?;
                    }
                }
                ExaminerNPC::START_EXAM_MENU_THREE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Okay, next question...",
                            "Earth sciences level 1",
                            "Question 3 - Health and safety",
                            "Can you tell me the proper safety points when working in a digsite ?",
                        ],
                    )
                    .await?;
                    let mut menu3: i32 = 0;
                    if (player.get_cache(cx)?.has_key(cx, Some("student_orange_c"))?
                        && player.get_cache(cx)?.has_key(cx, Some("student_green_c"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("student_purple_c"))?
                    {
                        menu3 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Overcoats and facemasks to be worn at all times",
                                "Gloves and boots to be worn at all times, proper tools must be used",
                                "Protective clothing to be worn, tools kept away from site",
                            ],
                        )
                        .await?;
                    } else {
                        menu3 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Heat-resistant clothing to be worn at all times",
                                "Overcoats and facemasks to be worn at all times",
                                "Protective clothing to be worn, tools kept away from site",
                            ],
                        )
                        .await?;
                    }
                    if menu3 == 0 {
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM_FINAL)).await?;
                    } else if menu3 == 1 {
                        if (player.get_cache(cx)?.has_key(cx, Some("student_orange_c"))?
                            && player.get_cache(cx)?.has_key(cx, Some("student_green_c"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("student_purple_c"))?
                        {
                            self.correct_answers.set(self.correct_answers.get() + 1);
                        }
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM_FINAL)).await?;
                    } else if menu3 == 2 {
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM_FINAL)).await?;
                    }
                }
                ExaminerNPC::START_EXAM_FINAL => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Okay, that covers level 1 Earthsciences exam", "Let's see how you did..."],
                    )
                    .await?;
                    delay(cx, 5).await?;
                    if ((player.get_cache(cx)?.has_key(cx, Some("student_orange_c"))?
                        && player.get_cache(cx)?.has_key(cx, Some("student_green_c"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("student_purple_c"))?)
                        && (self.correct_answers.get() == 3)
                    {
                        npcsay(cx, Some(player), Some(n), &["You got all the questions correct, well done"]).await?;
                        say(cx, Some(player), Some(n), &["Hey! Excellent!"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "You have now passed the Earth sciences level 1 general exam",
                                "Here is your certificate to prove it",
                                "You also get a decent trowel to dig with",
                            ],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(n), &["Here you go..."]).await?;
                        player.message(cx, Some("The examiner hands you a trowel"))?;
                        give(cx, Some(player), ItemId::TROWEL.id(), 1)?;
                        give(cx, Some(player), ItemId::LEVEL_1_CERTIFICATE.id(), 1)?;
                        player.set_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE, 3)?;
                        /* Remove the caches from students, and begin stage 3 + caches. */
                        player.get_cache(cx)?.remove(cx, Some("student_orange_c"))?;
                        player.get_cache(cx)?.remove(cx, Some("student_green_c"))?;
                        player.get_cache(cx)?.remove(cx, Some("student_purple_c"))?;
                    } else {
                        if self.correct_answers.get() == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Oh deary me!",
                                    "This is appauling, none correct at all!",
                                    "I suggest you go and study properly...",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Oh dear..."]).await?;
                        } else if self.correct_answers.get() == 1 {
                            npcsay(cx, Some(player), Some(n), &["You got 1 question correct", "Better luck next time"])
                                .await?;
                            say(cx, Some(player), Some(n), &["Oh bother!"]).await?;
                        } else if self.correct_answers.get() == 2 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["You got 2 questions correct", "Not bad, just a little more revision needed"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Oh well..."]).await?;
                        }
                    }
                }
                ExaminerNPC::START_EXAM2_AND_MENU_ONE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Okay, this is the next part of the earth sciences exam",
                            "Earth sciences level 2- Intermediate",
                            "Question 1 - Sample transportation",
                            "Can you tell me how we transport samples ?",
                        ],
                    )
                    .await?;
                    self.correct_answers.set(0);
                    let mut exam2_menu1: i32 = 0;
                    if (player.get_cache(cx)?.has_key(cx, Some("student_orange_exam2"))?
                        && player.get_cache(cx)?.has_key(cx, Some("student_green_exam2"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("student_purple_exam2"))?
                    {
                        exam2_menu1 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Samples ground and suspended in an acid solution",
                                "Samples to be left at digsite for examination",
                                "Samples taken in rough form, kept only in sealed containers",
                            ],
                        )
                        .await?;
                    } else {
                        exam2_menu1 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Samples cut and cleaned before transportation",
                                "Samples ground and suspended in an acid solution",
                                "Samples to be left at digsite for examination",
                            ],
                        )
                        .await?;
                    }
                    if exam2_menu1 == 0 {
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM2_MENU_TWO))
                            .await?;
                    } else if exam2_menu1 == 1 {
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM2_MENU_TWO))
                            .await?;
                    } else if exam2_menu1 == 2 {
                        if (player.get_cache(cx)?.has_key(cx, Some("student_orange_exam2"))?
                            && player.get_cache(cx)?.has_key(cx, Some("student_green_exam2"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("student_purple_exam2"))?
                        {
                            self.correct_answers.set(self.correct_answers.get() + 1);
                        }
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM2_MENU_TWO))
                            .await?;
                    }
                }
                ExaminerNPC::START_EXAM2_MENU_TWO => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Okay, next question...",
                            "Earth sciences level 2",
                            "Question 2 - handling of finds",
                            "What is the proper way to handle finds ?",
                        ],
                    )
                    .await?;
                    let mut exam2_menu2: i32 = 0;
                    if (player.get_cache(cx)?.has_key(cx, Some("student_orange_exam2"))?
                        && player.get_cache(cx)?.has_key(cx, Some("student_green_exam2"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("student_purple_exam2"))?
                    {
                        exam2_menu2 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Finds must be carefully handled, and gloves worn",
                                "Finds to be given to the site workmen",
                                "Finds are kept together for safekeeping",
                            ],
                        )
                        .await?;
                    } else {
                        exam2_menu2 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Finds must not be handled by anyone",
                                "Finds to be given to the site workmen",
                                "Finds are kept together for safekeeping",
                            ],
                        )
                        .await?;
                    }
                    if exam2_menu2 == 0 {
                        if (player.get_cache(cx)?.has_key(cx, Some("student_orange_exam2"))?
                            && player.get_cache(cx)?.has_key(cx, Some("student_green_exam2"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("student_purple_exam2"))?
                        {
                            self.correct_answers.set(self.correct_answers.get() + 1);
                        }
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM2_MENU_THREE))
                            .await?;
                    } else if exam2_menu2 == 1 {
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM2_MENU_THREE))
                            .await?;
                    } else if exam2_menu2 == 2 {
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM2_MENU_THREE))
                            .await?;
                    }
                }
                ExaminerNPC::START_EXAM2_MENU_THREE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Okay, next question...",
                            "Earth sciences level 2",
                            "Question 3 - Rockpick usage",
                            "Can you tell me the proper usage for a rockpick ?",
                        ],
                    )
                    .await?;
                    let mut exam2_menu3: i32 = 0;
                    if (player.get_cache(cx)?.has_key(cx, Some("student_orange_exam2"))?
                        && player.get_cache(cx)?.has_key(cx, Some("student_green_exam2"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("student_purple_exam2"))?
                    {
                        exam2_menu3 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Rockpick must be used flat and with strong force",
                                "Always handle with care, strike the rock cleanly on it's cleaving point",
                                "Rockpicks to be used only in emergencies",
                            ],
                        )
                        .await?;
                    } else {
                        exam2_menu3 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Strike rock repeatedly until powdered",
                                "Rockpick must be used flat and with strong force",
                                "Rockpicks to be used only in emergencies",
                            ],
                        )
                        .await?;
                    }
                    if exam2_menu3 == 0 {
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM2_FINAL)).await?;
                    } else if exam2_menu3 == 1 {
                        if (player.get_cache(cx)?.has_key(cx, Some("student_orange_exam2"))?
                            && player.get_cache(cx)?.has_key(cx, Some("student_green_exam2"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("student_purple_exam2"))?
                        {
                            self.correct_answers.set(self.correct_answers.get() + 1);
                        }
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM2_FINAL)).await?;
                    } else if exam2_menu3 == 2 {
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM2_FINAL)).await?;
                    }
                }
                ExaminerNPC::START_EXAM2_FINAL => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Okay, that covers level 2 Earthsciences exam", "Let me add up your total..."],
                    )
                    .await?;
                    delay(cx, 3).await?;
                    if ((player.get_cache(cx)?.has_key(cx, Some("student_orange_exam2"))?
                        && player.get_cache(cx)?.has_key(cx, Some("student_green_exam2"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("student_purple_exam2"))?)
                        && (self.correct_answers.get() == 3)
                    {
                        npcsay(cx, Some(player), Some(n), &["You got all the questions correct, well done!"]).await?;
                        say(cx, Some(player), Some(n), &["Great, I'm getting good at this"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "You have now passed the Earth sciences level 2 intermediate exam",
                                "Here is your certificate",
                            ],
                        )
                        .await?;
                        give(cx, Some(player), ItemId::LEVEL_2_CERTIFICATE.id(), 1)?;
                        player.set_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE, 4)?;
                        /* Remove caches from exam 2 by students npcs */
                        player.get_cache(cx)?.remove(cx, Some("student_orange_exam2"))?;
                        player.get_cache(cx)?.remove(cx, Some("student_green_exam2"))?;
                        player.get_cache(cx)?.remove(cx, Some("student_purple_exam2"))?;
                    } else {
                        if self.correct_answers.get() == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["No no no!", "This will not do", "They are all wrong, start again!"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Oh no!"]).await?;
                        } else if self.correct_answers.get() == 1 {
                            npcsay(cx, Some(player), Some(n), &["You got 1 question correct", "At least it's a start"])
                                .await?;
                            say(cx, Some(player), Some(n), &["Oh well..."]).await?;
                        } else if self.correct_answers.get() == 2 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["You got 2 questions correct", "Not too bad, but you can do better..."],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Nearly got it"]).await?;
                        }
                    }
                }
                ExaminerNPC::START_EXAM3_AND_MENU_ONE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Attention, this is the final part of the earth sciences exam",
                            "Earth sciences level 3 - Advanced",
                            "Question 1 - Sample preparation",
                            "Can you tell me how we prepare samples ?",
                        ],
                    )
                    .await?;
                    self.correct_answers.set(0);
                    let mut exam3_menu1: i32 = 0;
                    if (player.get_cache(cx)?.has_key(cx, Some("student_orange_exam3"))?
                        && player.get_cache(cx)?.has_key(cx, Some("student_green_exam3"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("student_purple_exam3"))?
                    {
                        exam3_menu1 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Samples cleaned and carried only in specimen jars",
                                "Sample types catalogued and carried by hand only",
                                "Samples not to be prepared by any means",
                            ],
                        )
                        .await?;
                    } else {
                        exam3_menu1 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Samples may be mixed together safely",
                                "Sample types catalogued and carried by hand only",
                                "Samples not to be prepared by any means",
                            ],
                        )
                        .await?;
                    }
                    if exam3_menu1 == 0 {
                        if (player.get_cache(cx)?.has_key(cx, Some("student_orange_exam3"))?
                            && player.get_cache(cx)?.has_key(cx, Some("student_green_exam3"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("student_purple_exam3"))?
                        {
                            self.correct_answers.set(self.correct_answers.get() + 1);
                        }
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM3_MENU_TWO))
                            .await?;
                    } else if exam3_menu1 == 1 {
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM3_MENU_TWO))
                            .await?;
                    } else if exam3_menu1 == 2 {
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM3_MENU_TWO))
                            .await?;
                    }
                }
                ExaminerNPC::START_EXAM3_MENU_TWO => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Okay, next question...",
                            "Earth sciences level 3",
                            "Question 2 - Specimen brush use",
                            "What is the proper way to use the specimen brush ?",
                        ],
                    )
                    .await?;
                    let mut exam3_menu2: i32 = 0;
                    if (player.get_cache(cx)?.has_key(cx, Some("student_orange_exam3"))?
                        && player.get_cache(cx)?.has_key(cx, Some("student_green_exam3"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("student_purple_exam3"))?
                    {
                        exam3_menu2 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Brush carefully and slowly, using short strokes",
                                "Brush pre-cleaned samples only",
                                "Brush quickly and with force",
                            ],
                        )
                        .await?;
                    } else {
                        exam3_menu2 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Brush quickly using a wet brush",
                                "Brush pre-cleaned samples only",
                                "Brush quickly and with force",
                            ],
                        )
                        .await?;
                    }
                    if exam3_menu2 == 0 {
                        if (player.get_cache(cx)?.has_key(cx, Some("student_orange_exam3"))?
                            && player.get_cache(cx)?.has_key(cx, Some("student_green_exam3"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("student_purple_exam3"))?
                        {
                            self.correct_answers.set(self.correct_answers.get() + 1);
                        }
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM3_MENU_THREE))
                            .await?;
                    } else if exam3_menu2 == 1 {
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM3_MENU_THREE))
                            .await?;
                    } else if exam3_menu2 == 2 {
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM3_MENU_THREE))
                            .await?;
                    }
                }
                ExaminerNPC::START_EXAM3_MENU_THREE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Okay, next question...",
                            "Earth sciences level 3",
                            "Question 3 - Advanced techniques",
                            "Can you tell me the proper technique for dealing with bones ?",
                        ],
                    )
                    .await?;
                    let mut exam3_menu3: i32 = 0;
                    if (player.get_cache(cx)?.has_key(cx, Some("student_orange_exam3"))?
                        && player.get_cache(cx)?.has_key(cx, Some("student_green_exam3"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("student_purple_exam3"))?
                    {
                        exam3_menu3 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Bones must be suspended in a sterile solution",
                                "Bones to be ground and tested for mineral content",
                                "Handle bones very carefully, and keep away from other samples",
                            ],
                        )
                        .await?;
                    } else {
                        exam3_menu3 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Bones must not be taken from the digsite",
                                "Bones must be suspended in a sterile solution",
                                "Bones to be ground and tested for mineral content",
                            ],
                        )
                        .await?;
                    }
                    if exam3_menu3 == 0 {
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM3_FINAL)).await?;
                    } else if exam3_menu3 == 1 {
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM3_FINAL)).await?;
                    } else if exam3_menu3 == 2 {
                        if (player.get_cache(cx)?.has_key(cx, Some("student_orange_exam3"))?
                            && player.get_cache(cx)?.has_key(cx, Some("student_green_exam3"))?)
                            && player.get_cache(cx)?.has_key(cx, Some("student_purple_exam3"))?
                        {
                            self.correct_answers.set(self.correct_answers.get() + 1);
                        }
                        Box::pin(self.digsite_examiner_dialogue(cx, player, n, ExaminerNPC::START_EXAM3_FINAL)).await?;
                    }
                }
                ExaminerNPC::START_EXAM3_FINAL => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Okay, that concludes level 3 Earthsciences exam", "Let me add up the results...\""],
                    )
                    .await?;
                    delay(cx, 3).await?;
                    if ((player.get_cache(cx)?.has_key(cx, Some("student_orange_exam3"))?
                        && player.get_cache(cx)?.has_key(cx, Some("student_green_exam3"))?)
                        && player.get_cache(cx)?.has_key(cx, Some("student_purple_exam3"))?)
                        && (self.correct_answers.get() == 3)
                    {
                        npcsay(cx, Some(player), Some(n), &["You got all the questions correct, well done!"]).await?;
                        say(cx, Some(player), Some(n), &["Hooray!"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Congratulations, You have now passed the Earth sciences level 3 advanced exam",
                                "Here is your level 3 certificate",
                            ],
                        )
                        .await?;
                        give(cx, Some(player), ItemId::LEVEL_3_CERTIFICATE.id(), 1)?;
                        say(cx, Some(player), Some(n), &["I can dig wherever I want now..."]).await?;
                        /* Remove caches from exam 3 by students npcs */
                        player.get_cache(cx)?.remove(cx, Some("student_orange_exam3"))?;
                        player.get_cache(cx)?.remove(cx, Some("student_green_exam3"))?;
                        player.get_cache(cx)?.remove(cx, Some("student_purple_exam3"))?;
                        player.set_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE, 5)?;
                    } else {
                        if self.correct_answers.get() == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I cannot believe this!",
                                    "Absolutely none right at all",
                                    "I doubt you did any research before you took this exam...",
                                ],
                            )
                            .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["Ah...yes...erm....", "I think I had better go and revise first!"],
                            )
                            .await?;
                        } else if self.correct_answers.get() == 1 {
                            npcsay(cx, Some(player), Some(n), &["You got 1 question correct", "Try harder!"]).await?;
                            say(cx, Some(player), Some(n), &["Oh bother!"]).await?;
                        } else if self.correct_answers.get() == 2 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["You got 2 questions correct", "A little more study and you will pass it"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["I'm nearly there..."]).await?;
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}
impl TalkNpcTrigger for DigsiteExaminer {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::EXAMINER.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::EXAMINER.id() {
                self.digsite_examiner_dialogue(cx, player, n, -1).await?;
            }
            Ok(())
        })
    }
}
pub struct ExaminerNPC {
    me: Weak<ExaminerNPC>,
}
impl ExaminerNPC {
    pub const START_EXAM_AND_MENU_ONE: i32 = 0;
    pub const START_EXAM_MENU_TWO: i32 = 1;
    pub const START_EXAM_MENU_THREE: i32 = 2;
    pub const START_EXAM_FINAL: i32 = 3;
    pub const START_EXAM2_AND_MENU_ONE: i32 = 4;
    pub const START_EXAM2_MENU_TWO: i32 = 5;
    pub const START_EXAM2_MENU_THREE: i32 = 6;
    pub const START_EXAM2_FINAL: i32 = 7;
    pub const START_EXAM3_AND_MENU_ONE: i32 = 8;
    pub const START_EXAM3_MENU_TWO: i32 = 9;
    pub const START_EXAM3_MENU_THREE: i32 = 10;
    pub const START_EXAM3_FINAL: i32 = 11;
    pub fn new(cx: &Cx) -> Result<Rc<ExaminerNPC>> {
        Ok(Rc::new_cyclic(|me| ExaminerNPC { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ExaminerNPC> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
