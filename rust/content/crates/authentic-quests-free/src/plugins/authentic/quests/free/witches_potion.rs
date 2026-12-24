// Translated from fastrsc/content/plugins/authentic/quests/free/WitchesPotion.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::inc_qp;
use fastrsc_content_api::api::plugins::functions::inc_stat;
use fastrsc_content_api::api::plugins::quest_interface::QuestInterface;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::kill_npc_trigger::KillNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::custom::minigames::micetomeetyou::mice_quest_states::MiceQuestStates;
use fastrsc_content_common::plugins::shared::constants::quest::Quest;
use fastrsc_content_common::plugins::shared::constants::quest::QuestStatics;
use fastrsc_content_common::plugins::shared::model::quest_reward::QuestReward;

pub struct WitchesPotion {
    me: Weak<WitchesPotion>,
}
impl WitchesPotion {
    pub fn new(cx: &Cx) -> Result<Rc<WitchesPotion>> {
        Ok(Rc::new_cyclic(|me| WitchesPotion { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WitchesPotion> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn hetty_dialogue(&self, cx: &Cx, player: Player, npc: Npc, c_id: i32) -> Result<()> {
        if c_id == (-1) {
            match player.get_quest_stage_quest_interface(cx, self.rc())? {
                0 => {
                    rune_script::npcsay(cx, &["Greetings Traveller", "What could you want with an old woman like me?"])
                        .await?;
                    let choice: i32 =
                        rune_script::multi(cx, &["I am in search of a quest", "I've heard that you are a witch"])
                            .await?;
                    if choice == 0 {
                        rune_script::npcsay(
                            cx,
                            &[
                                "Hmm maybe I can think of something for you",
                                "Would you like to become more proficient in the dark arts?",
                            ],
                        )
                        .await?;
                        let choice2: i32 = rune_script::multi_bool_strs(
                            cx,
                            false,
                            &[
                                "Yes help me become one with my darker side",
                                "No I have my principles and honour",
                                "What you mean improve my magic?",
                            ],
                        )
                        .await?;
                        //do not send over
                        if choice2 == 0 {
                            rune_script::say(cx, &["Yes help me become one with my darker side"]).await?;
                            Box::pin(self.hetty_dialogue(cx, player, npc, Hetty::SOUNDOFIT_ALRIGHT)).await?;
                        } else if choice2 == 1 {
                            rune_script::say(cx, &["No, I have my principles and honour"]).await?;
                            rune_script::npcsay(cx, &["Suit yourself, but you're missing out"]).await?;
                        } else if choice2 == 2 {
                            rune_script::say(cx, &["What you mean improve my magic?"]).await?;
                            rune_script::npcsay(cx, &["Yes improve your magic", "Do you have no sense of drama?"])
                                .await?;
                            let choice4: i32 = rune_script::multi(
                                cx,
                                &[
                                    "Yes I'd like to improve my magic",
                                    "No I'm not interested",
                                    "Show me the mysteries of the dark arts",
                                ],
                            )
                            .await?;
                            if choice4 == 0 {
                                player.message(cx, Some("The witch sighs"))?;
                                Box::pin(self.hetty_dialogue(cx, player, npc, Hetty::SOUNDOFIT_ALRIGHT)).await?;
                            } else if choice4 == 1 {
                                rune_script::npcsay(
                                    cx,
                                    &[
                                        "Many aren't to start off with",
                                        "But I think you'll be drawn back to this place",
                                    ],
                                )
                                .await?;
                            } else if choice4 == 2 {
                                Box::pin(self.hetty_dialogue(cx, player, npc, Hetty::SOUNDOFIT_ALRIGHT)).await?;
                            }
                        }
                    } else if choice == 1 {
                        rune_script::npcsay(
                            cx,
                            &[
                                "Yes it does seem to be getting fairly common knowledge",
                                "I fear I may get a visit from the witch hunters of Falador before long",
                            ],
                        )
                        .await?;
                    }
                }
                1 => {
                    rune_script::npcsay(cx, &["So have you found the things for the potion"]).await?;
                    if ((player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RATS_TAIL.id())?
                        && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EYE_OF_NEWT.id())?)
                        && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BURNTMEAT.id())?)
                        && player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::ONION.id())?
                    {
                        rune_script::say(cx, &["Yes I have everthing"]).await?;
                        rune_script::npcsay(cx, &["Excellent, can I have them then?"]).await?;
                        player.message(cx, Some("You pass the ingredients to Hetty"))?;
                        // The ingredients may be gone by the end of the talk, a deliberate deviation (design §2, U182).
                        if (((!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::RATS_TAIL.id())?)
                            || (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::EYE_OF_NEWT.id())?))
                            || (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BURNTMEAT.id())?))
                            || (!player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::ONION.id())?)
                        {
                            return Ok(());
                        }
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::RATS_TAIL.id())?))?;
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::EYE_OF_NEWT.id())?))?;
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BURNTMEAT.id())?))?;
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ONION.id())?))?;
                        rune_script::mes(cx, &["Hetty put's all the ingredients in her cauldron"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::mes(cx, &["Hetty closes her eyes and begins to chant"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::npcsay(cx, &["Ok drink from the cauldron"]).await?;
                        rune_script::delay(cx, 3).await?;
                        player.update_quest_stage(cx, self.get_quest_id(cx)?, 2)?;
                    } else {
                        rune_script::say(cx, &["No not yet"]).await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "Well remember you need to get",
                                "An eye of newt, a rat's tail,some burnt meat and an onion",
                            ],
                        )
                        .await?;
                    }
                }
                2 => {
                    rune_script::npcsay(cx, &["Greetings Traveller", "Well are you going to drink the potion or not?"])
                        .await?;
                }
                -1 => {
                    rune_script::npcsay(cx, &["Greetings Traveller", "How's your magic coming along?"]).await?;
                    rune_script::say(cx, &["I'm practicing and slowly getting better"]).await?;
                    rune_script::npcsay(cx, &["good good"]).await?;
                }
                _ => {}
            }
        }
        match c_id {
            Hetty::SOUNDOFIT_ALRIGHT => {
                rune_script::npcsay(
                    cx,
                    &[
                        "Ok I'm going to make a potion to help bring out your darker self",
                        "So that you can perform acts of  dark magic with greater ease",
                        "You will need certain ingredients",
                    ],
                )
                .await?;
                rune_script::say(cx, &["What do I need"]).await?;
                rune_script::npcsay(cx, &["You need an eye of newt, a rat's tail, an onion and a piece of burnt meat"])
                    .await?;
                player.update_quest_stage(cx, self.get_quest_id(cx)?, 1)?;
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn mice_to_meet_you(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        if (!player.get_cache(cx)?.has_key(cx, Some("mice_to_meet_you"))?)
            || (player.get_cache(cx)?.has_key(cx, Some("mice_to_meet_you"))?
                && (player.get_cache(cx)?.get_int(cx, "mice_to_meet_you")? == MiceQuestStates::NOT_STARTED))
        {
            rune_script::npcsay(
                cx,
                &[
                    "Greetings Traveller",
                    "What could you want with an old woman like me?",
                    "I'm afraid that I don't have much to offer you at the moment",
                ],
            )
            .await?;
            if rune_script::multi(cx, &["What's the matter?", "Alright, goodbye then"]).await? != 0 {
                return Ok(());
            }
            // If the player has started Witch's Potion, they already know Hetty is a witch
            if (player.get_quest_stage_quest_interface(cx, self.rc())? == (-1))
                || (player.get_quest_stage_quest_interface(cx, self.rc())? > 0)
            {
                rune_script::npcsay(cx, &["As you know, I am a witch"]).await?;
            } else {
                rune_script::npcsay(cx, &["Believe it or not, I'm actually a witch"]).await?;
            }
            rune_script::npcsay(
                cx,
                &[
                    "But recently I haven't been able to do many witchy things",
                    "Us witches are having a very hard time finding rats!",
                ],
            )
            .await?;
            if rune_script::multi(cx, &["Why do you need rats?", "Eek! Rats!?"]).await? == (-1) {
                return Ok(());
            }
            rune_script::npcsay(
                cx,
                &[
                    "My sisters and I use rat tails in many of our potions",
                    "Without them, our potions might as well just be toad water!",
                    "Recently, our supply of rats has evaporated!",
                ],
            )
            .await?;
            let mut option: i32 =
                rune_script::multi(cx, &["What's happened to them?", "That's too bad. Hope you figure it out"]).await?;
            if (option == 1) || (option == (-1)) {
                return Ok(());
            }
            rune_script::npcsay(cx, &["Recently, Death has moved into Varrock"]).await?;
            option = rune_script::multi(cx, &["Death?!", "Ok"]).await?;
            if option == (-1) {
                return Ok(());
            } else if option == 0 {
                rune_script::npcsay(
                    cx,
                    &["Yes, Death", "Thanatos", "The Grim Reaper", "La Muerte", "whatever you want to call him"],
                )
                .await?;
            }
            rune_script::npcsay(
                cx,
                &[
                    "Ever since he moved to Varrock...",
                    "...all the rodents have been dying off",
                    "We're convinced that he's killing them all!",
                ],
            )
            .await?;
            // Set a big value to option (not important what
            option = 10;
            while option != 3 {
                option = rune_script::multi(
                    cx,
                    &[
                        "Why has Death moved to Varrock?",
                        "Why is Death killing all the rats?",
                        "Are you sure Death is killing all the rats?",
                        "Maybe I could help",
                        "Good, I don't like rats",
                    ],
                )
                .await?;
                if option == (-1) {
                    return Ok(());
                } else if option == 0 {
                    rune_script::npcsay(cx, &["I have no idea", "But it's been horrible ever since"]).await?;
                } else if option == 1 {
                    rune_script::npcsay(
                        cx,
                        &[
                            "I'm not sure",
                            "I wonder if its to mess with us witches",
                            "I don't think he's ever liked us very much",
                        ],
                    )
                    .await?;
                } else if option == 2 {
                    rune_script::npcsay(
                        cx,
                        &[
                            "Obviously we can't be completely sure yet",
                            "But ever since he moved in rats have been dying off",
                        ],
                    )
                    .await?;
                } else if option == 4 {
                    rune_script::npcsay(cx, &["Fine!"]).await?;
                    rune_script::mes(cx, &["Hetty looks very upset"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::npcsay(cx, &["Then a curse be upon you!"]).await?;
                    rune_script::mes(cx, &["Hetty waves her arms menacingly, seemingly casting a spell!"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["After a few seconds, nothing interesting happens"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::npcsay(cx, &["Bat warts! This is why we need rat tails!"]).await?;
                    return Ok(());
                }
            }
            rune_script::mes(cx, &["A grin spreads across Hetty's face"])?;
            rune_script::delay(cx, 3).await?;
            rune_script::npcsay(
                cx,
                &[
                    "Excellent",
                    "If you would, I think you should start by heading to Varrock",
                    "See if you can figure anything out there",
                    "For whatever reason, Death has moved into the slums",
                    "You should start there",
                ],
            )
            .await?;
            rune_script::setvar(cx, "mice_to_meet_you", MiceQuestStates::TALKED_TO_HETTY)?;
        } else {
            let miniquest_stage: i32 = player.get_cache(cx)?.get_int(cx, "mice_to_meet_you")?;
            // We need a way to give Eak back if the player loses him.
            // The player shouldn't be able to lose Eak until stage 3
            if (!self.has_eak(cx, player)?) && (miniquest_stage >= 3) {
                self.return_eak(cx, player).await?;
            }
            match miniquest_stage {
                1 => {
                    rune_script::npcsay(
                        cx,
                        &[
                            "Head on over to Varrock deary",
                            "See what you can find out",
                            "Come back if you find anything",
                        ],
                    )
                    .await?;
                }
                2 => {
                    rune_script::npcsay(cx, &["Hello", "Did you find anything?"]).await?;
                    let mut option: i32 = rune_script::multi(cx, &["No, not yet", "Yes I did!"]).await?;
                    if option == 0 {
                        rune_script::npcsay(
                            cx,
                            &[
                                "Then what are you doing back here?",
                                "Please go, and don't come back until you find something!",
                            ],
                        )
                        .await?;
                    } else if option == 1 {
                        rune_script::say(
                            cx,
                            &[
                                "I found Death's house",
                                "It seemed to have a very strange magic coming from it",
                                "I also found this little mouse",
                            ],
                        )
                        .await?;
                        // If the player isn't holding Eak, we need to give them back.
                        if !rune_script::ifheld(cx, ItemId::EAK_THE_MOUSE.id(), 1)? {
                            rune_script::say(cx, &["But I seem to have lost it on my way back"]).await?;
                            rune_script::mes(cx, &["Hetty looks quite exasperated"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::npcsay(
                                cx,
                                &["Luckily for you...", "...it seems to have followed you back here"],
                            )
                            .await?;
                            rune_script::mes(cx, &["Hetty picks up the mouse and hands it to you"])?;
                            rune_script::give(cx, ItemId::EAK_THE_MOUSE.id(), 1)?;
                            rune_script::delay(cx, 3).await?;
                        }
                        // Flavor dialog
                        loop {
                            option = rune_script::multi(
                                cx,
                                &[
                                    "Perhaps you could use its tail for your potion",
                                    "What do you think we should do with it?",
                                ],
                            )
                            .await?;
                            if option == (-1) {
                                return Ok(());
                            }
                            if option == 1 {
                                break;
                            }
                            rune_script::mes(cx, &["Hetty looks at the rodent"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::npcsay(
                                cx,
                                &[
                                    "Oh no!",
                                    "I couldn't use that!",
                                    "That's a mouse, not a rat",
                                    "Their tails are completely different!",
                                    "It would completely ruin my potion!",
                                ],
                            )
                            .await?;
                        }
                        rune_script::mes(cx, &["Hetty thinks for a moment"])?;
                        rune_script::delay(cx, 3).await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "Hmm...",
                                "I wonder...",
                                "You said you found him outside the house?",
                                "I wonder if there is something he could tell us about Death",
                                "Poor dear, it looks half-dead",
                            ],
                        )
                        .await?;
                        if rune_script::multi(cx, &["Too bad mice can't talk", "You're a witch, can't you talk to it?"])
                            .await?
                            == (-1)
                        {
                            return Ok(());
                        }
                        rune_script::npcsay(
                            cx,
                            &[
                                "I could enchant the mouse to talk",
                                "All I'll need is some ashes",
                                "If you could bring me some, we can ask this mouse what it knows",
                                "Just one small pile should do",
                            ],
                        )
                        .await?;
                        rune_script::setvar(cx, "mice_to_meet_you", MiceQuestStates::NEED_ASH_TO_ENCHANT)?;
                    }
                }
                3 => {
                    if !rune_script::ifheld(cx, ItemId::ASHES.id(), 1)? {
                        rune_script::npcsay(cx, &["Have you brought some ashes?"]).await?;
                        rune_script::say(cx, &["No, not yet"]).await?;
                        rune_script::npcsay(cx, &["Well please hurry"]).await?;
                        return Ok(());
                    }
                    rune_script::npcsay(
                        cx,
                        &[
                            "I see you have some ashes with you!",
                            "If you could please hand them over, I can get started",
                        ],
                    )
                    .await?;
                    rune_script::mes(cx, &["You hand the ashes over to Hetty"])?;
                    // The ashes may be gone by the end of the line, a deliberate deviation (design §2, U182).
                    if !player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::ASHES.id())? {
                        return Ok(());
                    }
                    rune_script::remove(cx, ItemId::ASHES.id(), 1)?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["She takes them and rubs them on the back of the mouse"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["The mouse sneezes"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::npcsay(cx, &["Jiggery pokery!", "Hocus pocus!", "Squiggly wiggly!"]).await?;
                    rune_script::mes(cx, &["There is a tiny puff of smoke"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["or perhaps ash"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::npcsay(cx, &["That should do it"]).await?;
                    rune_script::mes(cx, &["Hetty addresses the mouse"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::npcsay(cx, &["Hello, little mouse", "How do you do?"]).await?;
                    rune_script::mes(cx, &["The mouse looks at Hetty, and its whiskers twitch as it begins to talk"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["@yel@Little mouse: Hello!"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["@yel@Little mouse: My name is Eak!"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["Eak beams around at you and Hetty"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "Hello, Eak",
                            "We were wondering you could could help us",
                            "We need to find out about that house you were hanging around",
                        ],
                    )
                    .await?;
                    rune_script::mes(cx, &["Eak looks a little sad"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["@yel@Eak the Mouse: Unfortunately I don't know anything"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["@yel@Eak the Mouse: I'd be happy to help, but..."])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["@yel@Eak the Mouse: ...if I were to try to go inside the house..."])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["@yel@Eak the Mouse: ...I'd die"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["Hetty thinks for a moment"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "I have an idea",
                            "My sister, Betty might be able to help us",
                            "She's been researching a way to protect rodents from Death's magic",
                            "We just haven't found any left alive to test her magic on",
                        ],
                    )
                    .await?;
                    rune_script::mes(cx, &["Hetty addresses you"])?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "You should take Eak to my sister, Betty",
                            "She runs a store in Port Sarim",
                            "With her magical protection...",
                            "Eak should be able to sneak into Death's house",
                            "Maybe we can figure out why he's come and get rid of him",
                            "Or find a way to convince him to stop killing rats",
                            "Good luck",
                        ],
                    )
                    .await?;
                    rune_script::setvar(cx, "mice_to_meet_you", MiceQuestStates::EAK_CAN_TALK)?;
                }
                4 | 5 | 6 => {
                    rune_script::npcsay(
                        cx,
                        &[
                            "Have you been to see my sister yet?",
                            "She should be able to protect Eak from Death's magic",
                            "We need Eak to sneak into Death's house and find out what's going on",
                        ],
                    )
                    .await?;
                }
                -1 => {
                    rune_script::npcsay(
                        cx,
                        &[
                            "Thank you for handling the Death problem",
                            "I can see signs that rodents are starting to come back",
                            "Give it a couple weeks and they should be all over",
                            "By the way",
                            "If you ever happen to lose Eak, just come back to me",
                            "I should be able to find them for you",
                        ],
                    )
                    .await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "Ask Eak if you need help",
                            "They're pretty clever!",
                            "Also, if you ever lose them, come back to me",
                            "Eak will probably come back here",
                        ],
                    )
                    .await?;
                }
                _ => {
                    rune_script::npcsay(
                        cx,
                        &[
                            "Ask Eak if you need help",
                            "They're pretty clever!",
                            "Also, if you ever lose them, come back to me",
                            "Eak will probably come back here",
                        ],
                    )
                    .await?;
                }
            }
        }
        Ok(())
    }
    pub fn has_eak(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(rune_script::ifheld(cx, ItemId::EAK_THE_MOUSE.id(), 1)?
            || nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::EAK_THE_MOUSE.id())?);
    }
    pub async fn return_eak(&self, cx: &Cx, player: Player) -> Result<()> {
        rune_script::say(cx, &["I've lost Eak!"]).await?;
        rune_script::npcsay(
            cx,
            &["You fool", "Luckily they've come back here", "You need to keep a better eye on them"],
        )
        .await?;
        rune_script::mes(cx, &["Hetty hands you Eak"])?;
        rune_script::give(cx, ItemId::EAK_THE_MOUSE.id(), 1)?;
        Ok(())
    }
}
impl QuestInterface for WitchesPotion {
    fn get_quest_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::quests::WITCHS_POTION);
    }
    fn get_quest_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Witch's potion".to_string()));
    }
    fn get_quest_points(&self, cx: &Cx) -> Result<i32> {
        return Ok(nn(&cx.statics::<QuestStatics>()?.witchs_potion.get().reward(cx)?)?.get_quest_points(cx)?);
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("Well done you have completed the witches potion quest"))?;
            let reward: Option<Rc<QuestReward>> = cx.statics::<QuestStatics>()?.witchs_potion.get().reward(cx)?;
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
impl KillNpcTrigger for WitchesPotion {
    fn block_kill_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::RAT_WITCHES_POTION.id());
    }
    fn on_kill_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_quest_stage_quest_interface(cx, self.rc())? >= 1 {
                player.get_world(cx)?.register_item(
                    cx,
                    GroundItem::new(
                        cx,
                        player.get_world(cx)?,
                        ItemId::RATS_TAIL.id(),
                        n.get_x(cx)?,
                        n.get_y(cx)?,
                        1,
                        Some(player),
                    )?,
                )?;
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for WitchesPotion {
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (((command == "drink from") && (obj.get_id(cx)? == 147)) && (obj.get_x(cx)? == 316))
                && (obj.get_y(cx)? == 666)
            {
                if player.get_quest_stage_quest_interface(cx, self.rc())? != 2 {
                    rune_script::say(cx, &["I'd rather not", "It doesn't look very tasty"]).await?;
                } else {
                    rune_script::mes(cx, &["You drink from the cauldron"])?;
                    rune_script::delay(cx, 3).await?;
                    rune_script::mes(cx, &["You feel yourself imbued with power"])?;
                    rune_script::delay(cx, 3).await?;
                    player.send_quest_complete(cx, fastrsc_content_api::api::constants::quests::WITCHS_POTION).await?;
                }
            }
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 147) && (command == "drink from"));
    }
}
impl TalkNpcTrigger for WitchesPotion {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if npc.get_id(cx)? == NpcId::HETTY.id() {
                if nn(&config(cx)?)?.mice_to_meet_you_event(cx)? {
                    let witch_potion_stage: i32 = player.get_quest_stage_quest_interface(cx, self.rc())?;
                    let mice_to_meet_you_stage: i32 = if player.get_cache(cx)?.has_key(cx, Some("mice_to_meet_you"))? {
                        player.get_cache(cx)?.get_int(cx, "mice_to_meet_you")?
                    } else {
                        0
                    };
                    // If Witch's Potion is in progress, we want to skip this next bit and just go straight to the quest dialogue
                    if (witch_potion_stage == 0) || (witch_potion_stage == (-1)) {
                        // If Mice to Meet You is in progress, we'll go straight to that
                        if mice_to_meet_you_stage > 0 {
                            self.mice_to_meet_you(cx, player, npc).await?;
                            return Ok(());
                        } else {
                            // If neither are in progress (not started or completed), we'll ask
                            let choice: i32 =
                                rune_script::multi_bool_strs(cx, false, &["Witch's Potion", "Mice to Meet You"])
                                    .await?;
                            if choice == (-1) {
                                return Ok(());
                            } else if choice == 1 {
                                self.mice_to_meet_you(cx, player, npc).await?;
                                return Ok(());
                            }
                        }
                    }
                } else if player.get_cache(cx)?.has_key(cx, Some("mice_to_meet_you"))? && (!self.has_eak(cx, player)?) {
                    self.return_eak(cx, player).await?;
                    return Ok(());
                }
                self.hetty_dialogue(cx, player, npc, -1).await?;
            }
            Ok(())
            /*else if (n.getID() == NpcId.RAT_WITCHES_POTION.id()) { // This is not proven to be authentic, the earliest reference for this is Moparscape Classic Punkrocker's quest version from July 2009
                if (p.getQuestStage(this) >= -1) {
                    p.message("Rats can't talk!");
                }
            }*/
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::HETTY.id());
        /*|| n.getID() == NpcId.RAT_WITCHES_POTION.id()*/
    }
}
pub struct Hetty {
    me: Weak<Hetty>,
}
impl Hetty {
    pub const SOUNDOFIT_ALRIGHT: i32 = 0;
    pub fn new(cx: &Cx) -> Result<Rc<Hetty>> {
        Ok(Rc::new_cyclic(|me| Hetty { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Hetty> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
