// Translated from fastrsc/content/plugins/authentic/quests/members/digsite/DigsiteStudents.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct DigsiteStudents {
    me: Weak<DigsiteStudents>,
}
impl DigsiteStudents {
    pub fn new(cx: &Cx) -> Result<Rc<DigsiteStudents>> {
        Ok(Rc::new_cyclic(|me| DigsiteStudents { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DigsiteStudents> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    // correct rock passed at correct time
    pub async fn give_rock(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        if npc.get_id(cx)? == NpcId::STUDENT_ORANGE.id() {
            say(cx, Some(player), Some(npc), &["Look what I found"]).await?;
            // The sample may be gone by the end of the line, a deliberate deviation (design §2, U182).
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ROCK_SAMPLE_ORANGE.id())?))?
                == ((-1) as i64)
            {
                return Ok(());
            }
            player.get_cache(cx)?.store(cx, Some("student_orange_c"), true)?;
            // store completed orange student help
            player.get_cache(cx)?.remove(cx, Some("student_orange_s"))?;
            // remove started orange student help
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &[
                    "Excellent!",
                    "I'm so happy",
                    "Let me now help you with your exams...",
                    "The elligible people to use the digsite are:",
                    "All that have passed the appropriate earth sciences exams",
                ],
            )
            .await?;
            say(cx, Some(player), Some(npc), &["Thanks for the information"]).await?;
        } else if npc.get_id(cx)? == NpcId::STUDENT_GREEN.id() {
            say(cx, Some(player), Some(npc), &["Hi, is this your rock sample ?"]).await?;
            // The sample may be gone by the end of the line, a deliberate deviation (design §2, U182).
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ROCK_SAMPLE_GREEN.id())?))?
                == ((-1) as i64)
            {
                return Ok(());
            }
            player.get_cache(cx)?.store(cx, Some("student_green_c"), true)?;
            // completed green student help
            player.get_cache(cx)?.remove(cx, Some("student_green_s"))?;
            // remove started green student help
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &[
                    "Oh wow! you've found it!",
                    "Thank you so much",
                    "I'll be glad to tell you what I know about the exam",
                    "The study of earthsciences is:",
                    "The study of the earth, It's contents and It's history",
                ],
            )
            .await?;
            say(cx, Some(player), Some(npc), &["Okay I'll remember that"]).await?;
        } else if npc.get_id(cx)? == NpcId::STUDENT_PURPLE.id() {
            say(cx, Some(player), Some(npc), &["Guess what I found ?"]).await?;
            // The sample may be gone by the end of the line, a deliberate deviation (design §2, U182).
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ROCK_SAMPLE_PURPLE.id())?))?
                == ((-1) as i64)
            {
                return Ok(());
            }
            player.get_cache(cx)?.store(cx, Some("student_purple_c"), true)?;
            // completed purple student help
            player.get_cache(cx)?.remove(cx, Some("student_purple_s"))?;
            // remove started purple student help
            npcsay(
                cx,
                Some(player),
                Some(npc),
                &[
                    "Hey! my sample!",
                    "Thanks ever so much",
                    "Let me help you with those questions now",
                    "The proper health and safety points are:",
                    "Gloves and boots to be worn at all times, proper tools must be used",
                ],
            )
            .await?;
            say(cx, Some(player), Some(npc), &["Great, thanks for your advice"]).await?;
        }
        Ok(())
    }
}
impl TalkNpcTrigger for DigsiteStudents {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == NpcId::STUDENT_ORANGE.id()) || (n.get_id(cx)? == NpcId::STUDENT_PURPLE.id()))
            || (n.get_id(cx)? == NpcId::STUDENT_GREEN.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::STUDENT_ORANGE.id() {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? {
                    0 | 1 => {
                        say(cx, Some(player), Some(n), &["Hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Hello there, as you can see I am a student"]).await?;
                        say(cx, Some(player), Some(n), &["What are you doing here ?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Oh I'm studying for the earth sciences exam"]).await?;
                        say(cx, Some(player), Some(n), &["Interesting....perhaps I should study it as well..."])
                            .await?;
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["Hello there"]).await?;
                        if player.get_cache(cx)?.has_key(cx, Some("student_orange_c"))? {
                            // completed orange student help
                            npcsay(cx, Some(player), Some(n), &["How's it going ?"]).await?;
                            say(cx, Some(player), Some(n), &["There are more exam questions I'm stuck on"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Hey, i'll tell you what I've learned, that may help",
                                    "The elligible people to use the digsite are:",
                                    "All that have passed the appropriate earth sciences exams",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Thanks for the information"]).await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("student_orange_s"))? {
                            // started orange student help
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::ROCK_SAMPLE_ORANGE.id(),
                                Some(false),
                            )? {
                                self.give_rock(cx, player, n).await?;
                            } else {
                                say(cx, Some(player), Some(n), &["How's the study going ?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["I'm getting there", "Have you found my rock sample yet ?"],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["No sorry, not yet"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Oh dear, I hope it didn't fall into the stream",
                                        "I might never find it again...",
                                    ],
                                )
                                .await?;
                            }
                        } else {
                            say(cx, Some(player), Some(n), &["Can you help me with the earth sciences exams at all?"])
                                .await?;
                            npcsay(cx, Some(player), Some(n), &["I can't do anything unless I find my rock sample"])
                                .await?;
                            say(cx, Some(player), Some(n), &["Hey this rings a bell"]).await?;
                            npcsay(cx, Some(player), Some(n), &["?"]).await?;
                            say(cx, Some(player), Some(n), &["So if I find it you'll help me ?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["I sure will"]).await?;
                            say(cx, Some(player), Some(n), &["Any ideas where it may be ?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["All I remember is that I was working near the tents when I lost it..."],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Okay I'll see what I can do "]).await?;
                            player.get_cache(cx)?.store(cx, Some("student_orange_s"), true)?;
                            // started orange student help
                        }
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["Hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["How's it going ?"]).await?;
                        say(cx, Some(player), Some(n), &["There are more exam questions I'm stuck on"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hey, i'll tell you what I've learned, that may help",
                                "Correct sample transportation:",
                                "Samples taken in rough form, kept only in sealed containers",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Thanks for the information"]).await?;
                        if !player.get_cache(cx)?.has_key(cx, Some("student_orange_exam2"))? {
                            player.get_cache(cx)?.store(cx, Some("student_orange_exam2"), true)?;
                        }
                    }
                    4 => {
                        say(cx, Some(player), Some(n), &["Hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["How's it going ?"]).await?;
                        say(cx, Some(player), Some(n), &["There are more exam questions I'm stuck on"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hey, i'll tell you what I've learned, that may help",
                                "The proper technique for handling bones is:",
                                "Handle bones very carefully, and keep away from other samples",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Thanks for the information"]).await?;
                        if !player.get_cache(cx)?.has_key(cx, Some("student_orange_exam3"))? {
                            player.get_cache(cx)?.store(cx, Some("student_orange_exam3"), true)?;
                        }
                    }
                    5 => {
                        say(cx, Some(player), Some(n), &["Hello there"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Thanks a lot for finding my rock sample", "See you again"],
                        )
                        .await?;
                    }
                    6 | -1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Hey it's the great explorer!", "Well done for finding the altar"],
                        )
                        .await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::STUDENT_GREEN.id() {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? {
                    0 | 1 => {
                        say(cx, Some(player), Some(n), &["Hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Oh hi, i'm studying hard for an exam"]).await?;
                        say(cx, Some(player), Some(n), &["What exam is that ?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["It's the earth sciences exam"]).await?;
                        say(cx, Some(player), Some(n), &["Interesting...."]).await?;
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["Hello there"]).await?;
                        if player.get_cache(cx)?.has_key(cx, Some("student_green_c"))? {
                            npcsay(cx, Some(player), Some(n), &["How's it going ?"]).await?;
                            say(cx, Some(player), Some(n), &["I need more help with the exam"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well okay, this is what I have learned since I last spoke to you...",
                                    "The study of earthsciences is:",
                                    "The study of the earth, It's contents and It's history",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Okay I'll remember that"]).await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("student_green_s"))? {
                            // started green student help
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::ROCK_SAMPLE_GREEN.id(),
                                Some(false),
                            )? {
                                self.give_rock(cx, player, n).await?;
                            } else {
                                say(cx, Some(player), Some(n), &["How's the study going ?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Very well thanks", "Have you found my rock sample yet ?"],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["No sorry, not yet"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Oh well...",
                                        "I am sure it's been picked up",
                                        "Couldn't you try looking through some pockets ?",
                                    ],
                                )
                                .await?;
                            }
                        } else {
                            say(cx, Some(player), Some(n), &["Can you help me with the earth sciences exams at all?"])
                                .await?;
                            npcsay(cx, Some(player), Some(n), &["Well...maybe I will if you help me with something"])
                                .await?;
                            say(cx, Some(player), Some(n), &["What's that ?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["I have lost my rock sample"]).await?;
                            say(cx, Some(player), Some(n), &["What does it look like ?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Err....like a rock!"]).await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["Well that's not too helpful", "Can you remember where you last had it ?"],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["It was around here for sure", "Maybe someone picked it up ?"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Okay I'll have a look for you"]).await?;
                            player.get_cache(cx)?.store(cx, Some("student_green_s"), true)?;
                            // started green student help
                        }
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["Hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["How's it going ?"]).await?;
                        say(cx, Some(player), Some(n), &["I need more help with the exam"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well okay, this is what I have learned since I last spoke to you...",
                                "Correct rockpick usage:",
                                "Always handle with care, strike the rock cleanly on it's cleaving point",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Okay I'll remember that"]).await?;
                        if !player.get_cache(cx)?.has_key(cx, Some("student_green_exam2"))? {
                            player.get_cache(cx)?.store(cx, Some("student_green_exam2"), true)?;
                        }
                    }
                    4 => {
                        say(cx, Some(player), Some(n), &["Hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["How's it going ?"]).await?;
                        say(cx, Some(player), Some(n), &["I need more help with the exam"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well okay, this is what I have learned since I last spoke to you...",
                                "Specimen brush use:",
                                "Brush carefully and slowly, using short strokes",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Okay I'll remember that"]).await?;
                        if !player.get_cache(cx)?.has_key(cx, Some("student_green_exam3"))? {
                            player.get_cache(cx)?.store(cx, Some("student_green_exam3"), true)?;
                        }
                    }
                    5 => {
                        say(cx, Some(player), Some(n), &["Hello there"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Thanks for your help, I'll pass these exams yet!", "See you later"],
                        )
                        .await?;
                    }
                    6 | -1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Oh hi again",
                                "News of your find has spread fast",
                                "You are quite famous around here now",
                            ],
                        )
                        .await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::STUDENT_PURPLE.id() {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? {
                    0 | 1 => {
                        say(cx, Some(player), Some(n), &["Hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Hi there, I'm studying for the earth sciences exam"])
                            .await?;
                        say(cx, Some(player), Some(n), &["Interesting....This exam seems to be a popular one!"])
                            .await?;
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["Hello there"]).await?;
                        if player.get_cache(cx)?.has_key(cx, Some("student_purple_c"))? {
                            // completed purple student help
                            npcsay(cx, Some(player), Some(n), &["How's it going ?"]).await?;
                            say(cx, Some(player), Some(n), &["I am stuck on some more exam questions"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Okay, I'll tell you my latest notes...",
                                    "The proper health and safety points are:",
                                    "Gloves and boots to be worn at all times, proper tools must be used",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Great, thanks for your advice"]).await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("student_purple_s"))? {
                            // started purple student help
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::ROCK_SAMPLE_PURPLE.id(),
                                Some(false),
                            )? {
                                self.give_rock(cx, player, n).await?;
                            } else {
                                say(cx, Some(player), Some(n), &["How's the study going ?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["Very well thanks", "Have you found my rock sample yet ?"],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["No sorry, not yet"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["I'm sure it's just outside the digsite somewhere..."],
                                )
                                .await?;
                            }
                        } else {
                            say(cx, Some(player), Some(n), &["Can you help me with the exams at all?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["I can if you help me..."]).await?;
                            say(cx, Some(player), Some(n), &["How can I do that"]).await?;
                            npcsay(cx, Some(player), Some(n), &["I have lost my rock sample"]).await?;
                            say(cx, Some(player), Some(n), &["What you as well ?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Err, yes it's gone somewhere"]).await?;
                            say(cx, Some(player), Some(n), &["Do you know where you dropped it ?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well, I was doing a lot of walking that day...",
                                    "Oh yes, that's right...",
                                    "We were studying ceramics in fact",
                                    "I found some pottery...",
                                    "And it seemed to match the design that is on those large urns...",
                                    "...I was in the process of checking this out",
                                    "And when we got back to the centre...",
                                    "My rock sample had gone",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Leave it to me, I'll find it"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Oh great!"]).await?;
                            player.get_cache(cx)?.store(cx, Some("student_purple_s"), true)?;
                            // started purple student help
                        }
                    }
                    3 => {
                        say(cx, Some(player), Some(n), &["Hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["How's it going ?"]).await?;
                        say(cx, Some(player), Some(n), &["I am stuck on some more exam questions"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Okay, I'll tell you my latest notes...",
                                "Finds handling:",
                                "Finds must be carefully handled, and gloves worn",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Great, thanks for your advice"]).await?;
                        if !player.get_cache(cx)?.has_key(cx, Some("student_purple_exam2"))? {
                            player.get_cache(cx)?.store(cx, Some("student_purple_exam2"), true)?;
                        }
                    }
                    4 => {
                        if player.get_cache(cx)?.has_key(cx, Some("student_purple_exam3"))? {
                            say(cx, Some(player), Some(n), &["Hello there"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Hi, the opal looks magnificent", "Thanks for everything you've done for me"],
                            )
                            .await?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("student_purple_opal"))? {
                            say(cx, Some(player), Some(n), &["Hello there"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Oh hi again", "Did you bring me the opal ?"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::UNCUT_OPAL.id(), Some(false))? {
                                // OPAL
                                say(cx, Some(player), Some(n), &["Would that opal look like this by any chance ?"])
                                    .await?;
                                // The opal may be gone by the end of the line, a deliberate deviation (design §2, U182).
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::UNCUT_OPAL.id())?))?
                                    == ((-1) as i64)
                                {
                                    return Ok(());
                                }
                                player.get_cache(cx)?.store(cx, Some("student_purple_exam3"), true)?;
                                // completed purple student help
                                player.get_cache(cx)?.remove(cx, Some("student_purple_opal"))?;
                                // remove started purple student help
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "Wow, great you've found one",
                                        "This will look beautiful set in my necklace",
                                        "Thanks for that, now I'll tell you what I know...",
                                        "Sample preparation:",
                                        "Samples cleaned and carried only in specimen jars",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["Great, thanks for your advice"]).await?;
                            } else {
                                say(cx, Some(player), Some(n), &["I haven't found one yet"]).await?;
                                npcsay(cx, Some(player), Some(n), &["Oh well, tell me when you do"]).await?;
                            }
                        } else {
                            say(cx, Some(player), Some(n), &["Hello there"]).await?;
                            npcsay(cx, Some(player), Some(n), &["What, you want more help ?"]).await?;
                            say(cx, Some(player), Some(n), &["Err... yes please!"]).await?;
                            npcsay(cx, Some(player), Some(n), &["Well.. it's going to cost you..."]).await?;
                            say(cx, Some(player), Some(n), &["Oh, well how much ?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "I'll tell you what I would like...",
                                    "A precious stone, I don't find many of these",
                                    "My favourite is an opal, they are beautiful",
                                    "...Just like me",
                                    "Tee hee hee !",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["Err... okay I'll see what I can do"]).await?;
                            if !player.get_cache(cx)?.has_key(cx, Some("student_purple_opal"))? {
                                player.get_cache(cx)?.store(cx, Some("student_purple_opal"), true)?;
                            }
                        }
                    }
                    5 => {
                        say(cx, Some(player), Some(n), &["Hello there"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Thanks for your help, I'll pass these exams yet!", "See you later"],
                        )
                        .await?;
                    }
                    6 | -1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hi there",
                                "Thanks again, hey maybe I'll be asking you",
                                "For help next time...",
                                "It seems you are something of an expert now !",
                            ],
                        )
                        .await?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for DigsiteStudents {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok(((((npc.get_id(cx)? == NpcId::STUDENT_ORANGE.id())
            || (npc.get_id(cx)? == NpcId::STUDENT_PURPLE.id()))
            || (npc.get_id(cx)? == NpcId::STUDENT_GREEN.id()))
            && ((((item.get_catalog_id(cx)? == ItemId::CRACKED_ROCK_SAMPLE.id())
                || (item.get_catalog_id(cx)? == ItemId::ROCK_SAMPLE_ORANGE.id()))
                || (item.get_catalog_id(cx)? == ItemId::ROCK_SAMPLE_PURPLE.id()))
                || (item.get_catalog_id(cx)? == ItemId::ROCK_SAMPLE_GREEN.id())))
            && (!item.get_noted(cx)?));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut c_id: i32 = 0;
            let mut d_id: i32 = RockDialogue::NONE;
            if item.get_catalog_id(cx)? == ItemId::CRACKED_ROCK_SAMPLE.id() {
                d_id = RockDialogue::CRACKED_ROCK;
            } else if npc.get_id(cx)? == NpcId::STUDENT_ORANGE.id() {
                c_id = if ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? >= 3)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? == (-1)))
                    || player.get_cache(cx)?.has_key(cx, Some("student_orange_c"))?
                {
                    Progress::GAVE_ROCK
                } else {
                    if player.get_cache(cx)?.has_key(cx, Some("student_orange_s"))? {
                        Progress::REQUESTED_ROCK
                    } else {
                        Progress::NOT_STARTED
                    }
                };
                if c_id == Progress::REQUESTED_ROCK {
                    if item.get_catalog_id(cx)? == ItemId::ROCK_SAMPLE_ORANGE.id() {
                        self.give_rock(cx, player, npc).await?;
                    } else {
                        d_id = RockDialogue::INCORRECT_ROCK;
                    }
                } else if c_id == Progress::NOT_STARTED {
                    if item.get_catalog_id(cx)? == ItemId::ROCK_SAMPLE_ORANGE.id() {
                        mes(cx, &["I am not sure why I am giving this rock to the student..."])?;
                        delay(cx, 3).await?;
                    } else {
                        mes(cx, &["Perhaps I should speak to him first"])?;
                        delay(cx, 3).await?;
                    }
                } else {
                    if item.get_catalog_id(cx)? == ItemId::ROCK_SAMPLE_ORANGE.id() {
                        d_id = RockDialogue::ALREADY_GAVE;
                    } else {
                        d_id = RockDialogue::INCORRECT_ROCK;
                    }
                }
            } else if npc.get_id(cx)? == NpcId::STUDENT_GREEN.id() {
                c_id = if ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? >= 3)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? == (-1)))
                    || player.get_cache(cx)?.has_key(cx, Some("student_green_c"))?
                {
                    Progress::GAVE_ROCK
                } else {
                    if player.get_cache(cx)?.has_key(cx, Some("student_green_s"))? {
                        Progress::REQUESTED_ROCK
                    } else {
                        Progress::NOT_STARTED
                    }
                };
                if c_id == Progress::REQUESTED_ROCK {
                    if item.get_catalog_id(cx)? == ItemId::ROCK_SAMPLE_GREEN.id() {
                        self.give_rock(cx, player, npc).await?;
                    } else {
                        d_id = RockDialogue::INCORRECT_ROCK;
                    }
                } else if c_id == Progress::NOT_STARTED {
                    if item.get_catalog_id(cx)? == ItemId::ROCK_SAMPLE_GREEN.id() {
                        mes(cx, &["I am not sure why I am giving this rock to the student..."])?;
                        delay(cx, 3).await?;
                    } else {
                        mes(cx, &["Perhaps I should speak to him first"])?;
                        delay(cx, 3).await?;
                    }
                } else {
                    if item.get_catalog_id(cx)? == ItemId::ROCK_SAMPLE_GREEN.id() {
                        d_id = RockDialogue::ALREADY_GAVE;
                    } else {
                        d_id = RockDialogue::INCORRECT_ROCK;
                    }
                }
            } else if npc.get_id(cx)? == NpcId::STUDENT_PURPLE.id() {
                c_id = if ((player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? >= 3)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? == (-1)))
                    || player.get_cache(cx)?.has_key(cx, Some("student_purple_c"))?
                {
                    Progress::GAVE_ROCK
                } else {
                    if player.get_cache(cx)?.has_key(cx, Some("student_purple_s"))? {
                        Progress::REQUESTED_ROCK
                    } else {
                        Progress::NOT_STARTED
                    }
                };
                if c_id == Progress::REQUESTED_ROCK {
                    if item.get_catalog_id(cx)? == ItemId::ROCK_SAMPLE_PURPLE.id() {
                        self.give_rock(cx, player, npc).await?;
                    } else {
                        d_id = RockDialogue::INCORRECT_ROCK;
                    }
                } else if c_id == Progress::NOT_STARTED {
                    if item.get_catalog_id(cx)? == ItemId::ROCK_SAMPLE_PURPLE.id() {
                        mes(cx, &["I am not sure why I am giving this rock to the student..."])?;
                        delay(cx, 3).await?;
                    } else {
                        mes(cx, &["Perhaps I should speak to her first"])?;
                        delay(cx, 3).await?;
                    }
                } else {
                    if item.get_catalog_id(cx)? == ItemId::ROCK_SAMPLE_PURPLE.id() {
                        d_id = RockDialogue::ALREADY_GAVE;
                    } else {
                        d_id = RockDialogue::INCORRECT_ROCK;
                    }
                }
            }
            if d_id == RockDialogue::ALREADY_GAVE {
                npcsay(cx, Some(player), Some(npc), &["Uh? you've already given me my rock sample back!"]).await?;
            } else if (d_id == RockDialogue::INCORRECT_ROCK) || (d_id == RockDialogue::CRACKED_ROCK) {
                player.player_server_message(
                    cx,
                    MessageType::QUEST,
                    Some("You give the rock sample to the student"),
                )?;
                say(cx, Some(player), Some(npc), &["Is this your sample ?"]).await?;
                if d_id == RockDialogue::INCORRECT_ROCK {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Oh dear, no it's not", "It looks a bit like this, but not the same..."],
                    )
                    .await?;
                } else if d_id == RockDialogue::CRACKED_ROCK {
                    if npc.get_id(cx)? == NpcId::STUDENT_GREEN.id() {
                        npcsay(cx, Some(player), Some(npc), &["This ? oh no...", "mine wasn't in two pieces"]).await?;
                    } else if npc.get_id(cx)? == NpcId::STUDENT_ORANGE.id() {
                        npcsay(cx, Some(player), Some(npc), &["This broken rock ?", "I hope not!"]).await?;
                    } else if npc.get_id(cx)? == NpcId::STUDENT_PURPLE.id() {
                        // no captured dialogue from any sources - recreated
                        npcsay(cx, Some(player), Some(npc), &["This one cracked ?", "don't think so."]).await?;
                    }
                }
            }
            Ok(())
        })
    }
}
/*
 * Rock sample: 1149 = PURPLE STUDENT
 */
pub struct Progress {
    me: Weak<Progress>,
}
impl Progress {
    pub const NOT_STARTED: i32 = 0;
    pub const REQUESTED_ROCK: i32 = 1;
    pub const GAVE_ROCK: i32 = 2;
    pub fn new(cx: &Cx) -> Result<Rc<Progress>> {
        Ok(Rc::new_cyclic(|me| Progress { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Progress> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct RockDialogue {
    me: Weak<RockDialogue>,
}
impl RockDialogue {
    pub const NONE: i32 = -1;
    pub const ALREADY_GAVE: i32 = 0;
    pub const INCORRECT_ROCK: i32 = 1;
    pub const CRACKED_ROCK: i32 = 2;
    pub fn new(cx: &Cx) -> Result<Rc<RockDialogue>> {
        Ok(Rc::new_cyclic(|me| RockDialogue { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<RockDialogue> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
