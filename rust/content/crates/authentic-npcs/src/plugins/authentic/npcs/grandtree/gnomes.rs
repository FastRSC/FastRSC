// Translated from fastrsc/content/plugins/authentic/npcs/grandtree/Gnomes.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Gnomes {
    me: Weak<Gnomes>,
}
impl Gnomes {
    pub fn new(cx: &Cx) -> Result<Rc<Gnomes>> {
        Ok(Rc::new_cyclic(|me| Gnomes { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Gnomes> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for Gnomes {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(n.get_id(cx)?),
            &[
                Obj::from(NpcId::GNOME_LOCAL_RED.id()),
                Obj::from(NpcId::GNOME_LOCAL_PURPLE.id()),
                Obj::from(NpcId::GNOME_CHILD_GREEN_PURPLE.id()),
                Obj::from(NpcId::GNOME_CHILD_PURPLE_PINK.id()),
                Obj::from(NpcId::GNOME_CHILD_PINK_GREEN.id()),
                Obj::from(NpcId::GNOME_CHILD_CREAM_PURPLE.id()),
            ],
        )?);
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::GNOME_LOCAL_RED.id() {
                say(cx, Some(player), Some(n), &["hello"]).await?;
                let chat_random: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 4)?;
                match chat_random {
                    0 => {
                        npcsay(cx, Some(player), Some(n), &["can't stop sorry, busy, busy, busy"]).await?;
                        player.message(cx, Some("the gnome is too busy to talk"))?;
                    }
                    1 => {
                        npcsay(cx, Some(player), Some(n), &["hello traveller", "are you enjoying your stay?"]).await?;
                        say(cx, Some(player), Some(n), &["it's a nice place"]).await?;
                        npcsay(cx, Some(player), Some(n), &["yes, we try to keep it that way"]).await?;
                    }
                    2 => {
                        npcsay(cx, Some(player), Some(n), &["i don't think i can take much more"]).await?;
                        say(cx, Some(player), Some(n), &["what's wrong?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["it's just the wife, she won't stop moaning"]).await?;
                        say(cx, Some(player), Some(n), &["maybe you should give her less to moan about"]).await?;
                        npcsay(cx, Some(player), Some(n), &["she'll always find something"]).await?;
                    }
                    3 => {
                        npcsay(cx, Some(player), Some(n), &["how's life treating you"]).await?;
                        say(cx, Some(player), Some(n), &["not bad, not bad at all"]).await?;
                        npcsay(cx, Some(player), Some(n), &["it's good to see a human with a positive attitude"])
                            .await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::GNOME_LOCAL_PURPLE.id() {
                say(cx, Some(player), Some(n), &["hello"]).await?;
                let chat_random: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 5)?;
                match chat_random {
                    0 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["hello traveller", "are you eating properly?, you look tired"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["i think so"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["here get this worm down you", "it'll do you the world of good"],
                        )
                        .await?;
                        player.message(cx, Some("the gnome gives you a worm"))?;
                        give(cx, Some(player), ItemId::KING_WORM.id(), 1)?;
                        say(cx, Some(player), Some(n), &["thanks!"]).await?;
                    }
                    1 => {
                        say(cx, Some(player), Some(n), &["how are you?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["not bad, a little worn out"]).await?;
                        say(cx, Some(player), Some(n), &["maybe you should have a lie down"]).await?;
                        npcsay(cx, Some(player), Some(n), &["with three kids to feed i've no time for naps"]).await?;
                        say(cx, Some(player), Some(n), &["sounds like hard work"]).await?;
                        npcsay(cx, Some(player), Some(n), &["it is but they're worth it"]).await?;
                    }
                    2 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Some people grumble because roses have thorns", "I'm thankful that thorns have roses"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["good attitude"]).await?;
                    }
                    // case 3 nothing but hello.
                    4 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["well good day to you kind sir", "are you new to these parts?"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["kind of"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["well if your looking for a good night out", "blurberrys cocktail bar's great"],
                        )
                        .await?;
                    }
                    _ => {}
                }
            } else if (n.get_id(cx)? == NpcId::GNOME_CHILD_GREEN_PURPLE.id())
                || (n.get_id(cx)? == NpcId::GNOME_CHILD_CREAM_PURPLE.id())
            {
                say(cx, Some(player), Some(n), &["hi there"]).await?;
                let chat_random: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 6)?;
                match chat_random {
                    0 => {
                        npcsay(cx, Some(player), Some(n), &["hello, why aren't you green?"]).await?;
                        say(cx, Some(player), Some(n), &["i don't know"]).await?;
                        npcsay(cx, Some(player), Some(n), &["maybe you should eat more vegtables"]).await?;
                    }
                    1 => {
                        npcsay(cx, Some(player), Some(n), &["she loves me"]).await?;
                        say(cx, Some(player), Some(n), &["really"]).await?;
                        npcsay(cx, Some(player), Some(n), &["she does i tell you", "she really loves me"]).await?;
                    }
                    // case 2 nothing by hi there.
                    3 => {
                        player.message(cx, Some("the gnome appears to be singing"))?;
                        npcsay(cx, Some(player), Some(n), &["oh baby, oh my sweet"]).await?;
                        say(cx, Some(player), Some(n), &["are you talking to me?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["no, i'm just singing", "i'm gonna sweep you of your feet"],
                        )
                        .await?;
                    }
                    4 => {
                        npcsay(cx, Some(player), Some(n), &["hello, would you like a worm?"]).await?;
                        say(cx, Some(player), Some(n), &["erm ok"]).await?;
                        player.message(cx, Some("the gnome gives you a worm"))?;
                        give(cx, Some(player), ItemId::KING_WORM.id(), 1)?;
                        say(cx, Some(player), Some(n), &["thanks"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "in the gnome village those who are needy..",
                                "recieve what they need, and those who are able..",
                                "... give what they can",
                            ],
                        )
                        .await?;
                    }
                    5 => {
                        npcsay(cx, Some(player), Some(n), &["low"]).await?;
                        say(cx, Some(player), Some(n), &["what?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["when?"]).await?;
                        say(cx, Some(player), Some(n), &["cheeky"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hee hee"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::GNOME_CHILD_PURPLE_PINK.id() {
                say(cx, Some(player), Some(n), &["hello little man"]).await?;
                let chat_random: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 9)?;
                match chat_random {
                    0 => {
                        say(cx, Some(player), Some(n), &["how are you"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["a warning traveller, the new world..", "..will rise from the underground"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["what do you mean underground?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["just a warning"]).await?;
                    }
                    1 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["a little inaccuracy sometimes...", "..saves tons of explanation"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["true"]).await?;
                    }
                    2 => {
                        say(cx, Some(player), Some(n), &["you look happy"]).await?;
                        npcsay(cx, Some(player), Some(n), &["i'm always at peace with myself"]).await?;
                        say(cx, Some(player), Some(n), &["how do you manage that?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["i know, therefore i am"]).await?;
                    }
                    3 => {
                        npcsay(cx, Some(player), Some(n), &["hello, would you like a worm?"]).await?;
                        say(cx, Some(player), Some(n), &["erm ok"]).await?;
                        player.message(cx, Some("the gnome gives you a worm"))?;
                        give(cx, Some(player), ItemId::KING_WORM.id(), 1)?;
                        say(cx, Some(player), Some(n), &["thanks"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "in the gnome village those who are needy..",
                                "recieve what they need, and those who are able..",
                                "... give what they can",
                            ],
                        )
                        .await?;
                    }
                    4 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "some advice traveller",
                                "we can walk, run, row or fly",
                                "but never lose sight of the reason for the journey",
                                "or miss the chance to see a rainbow on the way",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["i like that"]).await?;
                    }
                    5 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "my mum says...",
                                "A friendly look, a kindly smile",
                                "one good act, and life's worthwhile!",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["sweet"]).await?;
                    }
                    6 => {
                        npcsay(cx, Some(player), Some(n), &["hello"]).await?;
                        say(cx, Some(player), Some(n), &["are you alright?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["i just want something to happen"]).await?;
                        say(cx, Some(player), Some(n), &["what?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["something, anything i don't know what"]).await?;
                    }
                    // case 7 hello little man
                    8 => {
                        mes(cx, &["the gnome is preying"])?;
                        delay(cx, 3).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "guthix's angels fly so high as to be beyond our sight",
                                "but they are always looking down upon us",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["maybe"]).await?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::GNOME_CHILD_PINK_GREEN.id() {
                say(cx, Some(player), Some(n), &["hello"]).await?;
                let chat_random: i32 = nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 9)?;
                match chat_random {
                    0 => {
                        npcsay(cx, Some(player), Some(n), &["To be or not to be"]).await?;
                        say(cx, Some(player), Some(n), &["Hey I know that. Where's it from?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Existentialism for insects"]).await?;
                    }
                    1 => {
                        npcsay(cx, Some(player), Some(n), &["The human mind is a tremendous thing"]).await?;
                    }
                    2 => {
                        npcsay(cx, Some(player), Some(n), &["i have a riddle for you"]).await?;
                        say(cx, Some(player), Some(n), &["ok"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "I am the beginning of eternity and the end of time and space...",
                                "I am the beginning of every end and the end of every place. What am i?",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["?", "erm..not sure...annoying"]).await?;
                        npcsay(cx, Some(player), Some(n), &["i'm E, hee hee, do you get it"]).await?;
                    }
                    3 => {
                        npcsay(cx, Some(player), Some(n), &["hardy ha ha", "hee hee hee"]).await?;
                        say(cx, Some(player), Some(n), &["are you ok?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["i'm a little tree gnome", "that is me"]).await?;
                        say(cx, Some(player), Some(n), &["i've heard better"]).await?;
                    }
                    4 => {
                        say(cx, Some(player), Some(n), &["hello there"]).await?;
                        npcsay(cx, Some(player), Some(n), &["bla bla bla"]).await?;
                        say(cx, Some(player), Some(n), &["what?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["bla bla bla"]).await?;
                        player.message(cx, Some("rude little gnome"))?;
                    }
                    5 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Nice weather we're having today", "But then it doesn't tend to rain much round here"],
                        )
                        .await?;
                    }
                    // case 6 hello
                    7 => {
                        npcsay(cx, Some(player), Some(n), &["i have a riddle for you"]).await?;
                        say(cx, Some(player), Some(n), &["ok"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "A tree which is planted on Monday and doubles in size each day...",
                                "...is fully grown on the following sunday",
                                "On what day is it half grown?",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["Erm..i'm not sure"]).await?;
                        npcsay(cx, Some(player), Some(n), &["saturday", "you big folk really aren't the quickest"])
                            .await?;
                    }
                    8 => {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I worship Guthix, the god of balance", "He really does have exceptional co-ordination"],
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
