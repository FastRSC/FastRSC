// Translated from fastrsc/content/plugins/custom/minigames/estersbunnies/Ester.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::mini_game_interface::MiniGameInterface;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Ester {
    me: Weak<Ester>,
}
impl Ester {
    pub fn new(cx: &Cx) -> Result<Rc<Ester>> {
        Ok(Rc::new_cyclic(|me| Ester { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Ester> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn magic_duck(&self, cx: &Cx, player: Player) -> Result<()> {
        let option: i32 =
            rune_script::multi(cx, &["You have a magic duck?", "No, I'm done helping you", "Of course I'll help you"])
                .await?;
        if option == 0 {
            rune_script::npcsay(
                cx,
                &[
                    "Yes he's the last piece of the puzzle",
                    "I need one of his magic eggs to finish my enchantment",
                    "I promise this is the last thing I need",
                ],
            )
            .await?;
            Box::pin(self.magic_duck(cx, player)).await?;
        } else if option == 1 {
            rune_script::npcsay(cx, &["Alright I understand", "But if you change your mind, I'll be here"]).await?;
        } else if option == 2 {
            rune_script::say(cx, &["Do you have any idea where he went?", "Did he leave a riddle too?"]).await?;
            rune_script::npcsay(
                cx,
                &[
                    "No",
                    "But I do remember that he talked about a place he liked",
                    "I think he had a friend there?",
                    "He talked about a jolly boar",
                ],
            )
            .await?;
            player.get_cache(cx)?.set(cx, "esters_bunnies", 5)?;
        }
        Ok(())
    }
    pub async fn riddles(&self, cx: &Cx, player: Player) -> Result<()> {
        loop {
            let mut option: i32 = rune_script::multi_bool_strs(
                cx,
                false,
                &[
                    "What is the first riddle?",
                    "What is the second riddle?",
                    "What is the third riddle?",
                    "What is the fourth riddle?",
                    "More",
                ],
            )
            .await?;
            match option {
                0 => {
                    rune_script::say(cx, &["What is the first riddle?"]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "Let's see...",
                            "\"I'm a bunny that likes the ocean",
                            "My neighbor has a redberry pie addiction\"",
                            "What do you suppose that means?",
                        ],
                    )
                    .await?;
                }
                1 => {
                    rune_script::say(cx, &["What is the second riddle?"]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "Let's see...",
                            "\"I'm a bunny that likes the forest",
                            "Those that are behind castles are the best\"",
                            "That could be anywhere",
                        ],
                    )
                    .await?;
                }
                2 => {
                    rune_script::say(cx, &["What is the third riddle?"]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "Let's see...",
                            "\"I'm a bunny that likes it hot",
                            "Find me south of a mining plot\"",
                            "These are making my head hurt",
                        ],
                    )
                    .await?;
                }
                3 => {
                    rune_script::say(cx, &["What is the fourth riddle?"]).await?;
                    rune_script::npcsay(
                        cx,
                        &[
                            "Let's see...",
                            "\"I'm a bunny that likes things scary",
                            "Witches, ghosts, and spiders, hairy\"",
                            "Where in the world could that be?",
                        ],
                    )
                    .await?;
                }
                4 => {
                    // More options
                    option = rune_script::multi_bool_strs(
                        cx,
                        false,
                        &["What is the fifth riddle?", "I'll go find your bunnies now"],
                    )
                    .await?;
                    if option == 0 {
                        rune_script::say(cx, &["What is the fifth riddle?"]).await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "Let's see...",
                                "\"I'm a bunny that likes ice",
                                "Too bad none of my neighbors are very nice.\"",
                                "I can't even begin to imagine...",
                            ],
                        )
                        .await?;
                    } else if option == 1 {
                        rune_script::say(cx, &["I'll go find your bunnies now"]).await?;
                        return Ok(());
                    } else {
                        return Ok(());
                    }
                }
                _ => {
                    return Ok(());
                }
            }
        }
        Ok(())
    }
    pub async fn begin_quest(&self, cx: &Cx, player: Player) -> Result<()> {
        rune_script::npcsay(cx, &["Oh no, oh no. Where did they run off to?"]).await?;
        rune_script::npcsay(cx, &["They can't have gotten far, but I can't figure this out"]).await?;
        if rune_script::multi_bool_strs(cx, false, &["What's the matter?", "Say nothing"]).await? != 0 {
            return Ok(());
        }
        rune_script::say(cx, &["err... What's the matter?"]).await?;
        rune_script::npcsay(
            cx,
            &[
                "My bunnies!",
                "I had five bunnies but they've ran off",
                "I don't know where they went",
                "They've left me riddles that I assume will lead to their locations",
                "But I'm hopeless when it comes to this stuff!",
            ],
        )
        .await?;
        let mut option: i32 = 0;
        while option != 3 {
            option = rune_script::multi(
                cx,
                &[
                    "Wait, how did your bunnies leave you riddles?",
                    "Why would they leave you riddles if they ran off?",
                    "Why can't you just buy new bunnies?",
                    "I'll help you find your bunnies",
                ],
            )
            .await?;
            match option {
                0 => {
                    rune_script::npcsay(
                        cx,
                        &[
                            "They're magic bunnies",
                            "They're a lot smarter than your average bunny",
                            "They pull tricks on me all the time",
                        ],
                    )
                    .await?;
                }
                1 => {
                    rune_script::npcsay(cx, &["I don't know", "I'll have to ask them when I find them"]).await?;
                }
                2 => {
                    rune_script::npcsay(
                        cx,
                        &[
                            "They're magic bunnies",
                            "Their feet are extra lucky",
                            "I need them for a magic enchantment that I'm working on",
                            "I'm trying to make the best Easter present ever!",
                        ],
                    )
                    .await?;
                }
                3 => {}
                // Fall out off the loop
                _ => {
                    return Ok(());
                }
            }
        }
        // The player has just said "I'll help you find your bunnies"
        rune_script::npcsay(cx, &["Oh you will?", "Thank you so much!"]).await?;
        rune_script::setvar(cx, "esters_bunnies", 1)?;
        self.riddles(cx, player).await?;
        Ok(())
    }
}
impl MiniGameInterface for Ester {
    fn get_mini_game_id(&self, cx: &Cx) -> Result<i32> {
        return Ok(fastrsc_content_api::api::constants::minigames::ESTERS_BUNNIES);
    }
    fn get_mini_game_name(&self, cx: &Cx) -> Result<Option<String>> {
        return Ok(Some("Ester's Bunnies".to_string()));
    }
    fn is_members(&self, cx: &Cx) -> Result<bool> {
        return Ok(false);
    }
    fn handle_reward(&self, cx: &Cx, player: Player) -> Result<()> {
        player.get_cache(cx)?.set(cx, "esters_bunnies", -1)?;
        player.get_cache(cx)?.set(cx, "ester_rings", 1)?;
        Ok(())
    }
}
impl TalkNpcTrigger for Ester {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if self.block_talk_npc(cx, player, npc)? {
                rune_script::nodefault(cx)?;
                let mut stage: i32 = 0;
                if player.get_cache(cx)?.has_key(cx, Some("esters_bunnies"))? {
                    stage = player.get_cache(cx)?.get_int(cx, "esters_bunnies")?;
                }
                // If the event is not enabled and the player hasn't finished the quest
                if (!nn(&config(cx)?)?.esters_bunnies_event(cx)?) && (stage != (-1)) {
                    rune_script::npcsay(
                        cx,
                        &[
                            "Hello there!",
                            "Welcome to my home",
                            "I'm a bit busy at the moment, but feel free to talk to my husband upstairs",
                            "Don't mind the rabbits",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                match stage {
                    0 => {
                        self.begin_quest(cx, player).await?;
                    }
                    1 | 2 => {
                        rune_script::npcsay(
                            cx,
                            &["Oh my this is so stressful", "How's it coming along? Have you found my bunnies?"],
                        )
                        .await?;
                        let options: List<String> = List::new();
                        options.add("About those riddles".to_string());
                        options.add("Who is that man upstairs?".to_string());
                        if (((rune_script::ifheld(cx, ItemId::RABBITS_FOOT_ONE.id(), 1)?
                            || rune_script::ifheld(cx, ItemId::RABBITS_FOOT_TWO.id(), 2)?)
                            || rune_script::ifheld(cx, ItemId::RABBITS_FOOT_THREE.id(), 2)?)
                            || rune_script::ifheld(cx, ItemId::RABBITS_FOOT_FOUR.id(), 2)?)
                            || rune_script::ifheld(cx, ItemId::RABBITS_FOOT_FIVE.id(), 2)?
                        {
                            options.add("I have some of their feet".to_string());
                        }
                        let option: i32 = rune_script::multi(cx, &options.to_array().to_vec()).await?;
                        if option == 0 {
                            self.riddles(cx, player).await?;
                        } else if option == 1 {
                            rune_script::npcsay(
                                cx,
                                &[
                                    "Oh, that's my husband",
                                    "I know what you're thinking",
                                    "Why don't I ask him to go get my bunnies?",
                                    "He used to be an adventurer, quite like yourself",
                                    "But there was an accident at an archery range",
                                    "He can't really do much with a shattered kneecap",
                                    "So now he just stays inside all day",
                                    "And his sword just sits on the ground, collecting dust",
                                    "I'm sure he wouldn't even mind if you just took it",
                                ],
                            )
                            .await?;
                        } else if option == 2 {
                            rune_script::npcsay(
                                cx,
                                &[
                                    "That's great!",
                                    "But please hold onto them until you have all 5",
                                    "I'm afraid I'll lose them if I take them now",
                                ],
                            )
                            .await?;
                        }
                    }
                    3 => {
                        rune_script::npcsay(cx, &["Hello", "Did you manage to find my bunnies?"]).await?;
                        if (((rune_script::ifheld(cx, ItemId::RABBITS_FOOT_ONE.id(), 1)?
                            && rune_script::ifheld(cx, ItemId::RABBITS_FOOT_TWO.id(), 1)?)
                            && rune_script::ifheld(cx, ItemId::RABBITS_FOOT_THREE.id(), 1)?)
                            && rune_script::ifheld(cx, ItemId::RABBITS_FOOT_FOUR.id(), 1)?)
                            && rune_script::ifheld(cx, ItemId::RABBITS_FOOT_FIVE.id(), 1)?
                        {
                            rune_script::say(cx, &["Yes! I have all of their feet right here"]).await?;
                            rune_script::npcsay(cx, &["Excellent!", "Hand them over please"]).await?;
                            rune_script::mes(cx, &["You hand the rabbit feet over to Ester"])?;
                            rune_script::delay(cx, 3).await?;
                            // The feet may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                            if ((((!rune_script::ifheld(cx, ItemId::RABBITS_FOOT_ONE.id(), 1)?)
                                || (!rune_script::ifheld(cx, ItemId::RABBITS_FOOT_TWO.id(), 1)?))
                                || (!rune_script::ifheld(cx, ItemId::RABBITS_FOOT_THREE.id(), 1)?))
                                || (!rune_script::ifheld(cx, ItemId::RABBITS_FOOT_FOUR.id(), 1)?))
                                || (!rune_script::ifheld(cx, ItemId::RABBITS_FOOT_FIVE.id(), 1)?)
                            {
                                return Ok(());
                            }
                            rune_script::remove(cx, ItemId::RABBITS_FOOT_ONE.id(), 1)?;
                            rune_script::remove(cx, ItemId::RABBITS_FOOT_TWO.id(), 1)?;
                            rune_script::remove(cx, ItemId::RABBITS_FOOT_THREE.id(), 1)?;
                            rune_script::remove(cx, ItemId::RABBITS_FOOT_FOUR.id(), 1)?;
                            rune_script::remove(cx, ItemId::RABBITS_FOOT_FIVE.id(), 1)?;
                            player.get_cache(cx)?.set(cx, "esters_bunnies", 4)?;
                            rune_script::npcsay(
                                cx,
                                &[
                                    "Now I can get started-",
                                    "Oh wait...",
                                    "Oh no!",
                                    "It seems while I was occupied with the bunnies",
                                    "My magical duck has also gotten away!",
                                    "Can you please help me find it?",
                                ],
                            )
                            .await?;
                            self.magic_duck(cx, player).await?;
                        } else {
                            rune_script::say(cx, &["No not yet"]).await?;
                            rune_script::npcsay(
                                cx,
                                &["Well, bring me their feet when you have them please", "Easter doesn't last forever"],
                            )
                            .await?;
                        }
                    }
                    4 => {
                        rune_script::npcsay(cx, &["Please can you help me find my magic duck?"]).await?;
                        self.magic_duck(cx, player).await?;
                    }
                    5 => {
                        rune_script::npcsay(cx, &["Have you found my duck yet?", "I need one of his eggs"]).await?;
                        rune_script::say(cx, &["No, not yet"]).await?;
                        rune_script::npcsay(
                            cx,
                            &[
                                "Okay",
                                "Just remember that I think he is with his friend",
                                "And I think his friend is a jolly boar",
                            ],
                        )
                        .await?;
                    }
                    6 => {
                        rune_script::say(cx, &["I got the egg!"]).await?;
                        rune_script::npcsay(cx, &["Oh wonderful", "Give it here and I can finally get started!"])
                            .await?;
                        if rune_script::ifheld(cx, ItemId::EASTER_EGG.id(), 1)? {
                            rune_script::remove(cx, ItemId::EASTER_EGG.id(), 1)?;
                            rune_script::mes(cx, &["You hand Ester the egg"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::mes(cx, &["She gathers the lucky rabbit feet and the egg"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::npcsay(cx, &["eggius bunnius maximus!"]).await?;
                            rune_script::mes(cx, &["With a crack, Ester is now holding two rings"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::npcsay(cx, &["It worked!", "I guess you could say that makes me pretty..."])
                                .await?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::npcsay(cx, &["egg-static"]).await?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::npcsay(
                                cx,
                                &[
                                    "Anyways, I want you to have these",
                                    "The best Easter gifts ever",
                                    "Try them on and see what happens",
                                ],
                            )
                            .await?;
                            rune_script::give(cx, ItemId::RING_OF_BUNNY.id(), 1)?;
                            rune_script::give(cx, ItemId::RING_OF_EGG.id(), 1)?;
                            rune_script::mes(cx, &["Ester hands you the two rings"])?;
                            rune_script::delay(cx, 3).await?;
                            rune_script::npcsay(cx, &["Thank you again for all your help!"]).await?;
                            rune_script::say(cx, &["Your welcome"]).await?;
                            rune_script::mes(cx, &["You have completed the Ester's Bunnies Miniquest!"])?;
                            player.send_mini_game_complete(cx, self.get_mini_game_id(cx)?, None)?;
                        } else {
                            rune_script::say(cx, &["Oh wait", "I seem to have lost it"]).await?;
                            rune_script::npcsay(
                                cx,
                                &[
                                    "Oh no!",
                                    "Well, you'll have to go get another one",
                                    "Otherwise I can't preform the enchantment",
                                ],
                            )
                            .await?;
                        }
                    }
                    -1 => {
                        rune_script::npcsay(cx, &["Thank you again for helping me"]).await?;
                        let choice: i32 = rune_script::multi(
                            cx,
                            &["What should I do if I lose my rings?", "Who is that man upstairs?", "Your welcome"],
                        )
                        .await?;
                        if choice == 0 {
                            rune_script::npcsay(
                                cx,
                                &["You can talk to my friend Thessalia", "She'll be able to give you new ones"],
                            )
                            .await?;
                        } else if choice == 1 {
                            rune_script::npcsay(
                                cx,
                                &[
                                    "Oh, that's my husband",
                                    "He used to be an adventurer, quite like yourself",
                                    "But there was an accident at an archery range",
                                    "He can't really do much with a shattered kneecap",
                                    "So now he just stays inside all day",
                                    "And his sword just sits on the ground, collecting dust",
                                    "I'm sure he wouldn't even mind if you just took it",
                                ],
                            )
                            .await?;
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::ESTER.id());
    }
}
