// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/npcs/UndergroundPassDwarfs.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassDwarfs {
    me: Weak<UndergroundPassDwarfs>,
}
impl UndergroundPassDwarfs {
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassDwarfs>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassDwarfs { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassDwarfs> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for UndergroundPassDwarfs {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(((n.get_id(cx)? == NpcId::KAMEN.id()) || (n.get_id(cx)? == NpcId::NILOOF.id()))
            || (n.get_id(cx)? == NpcId::KLANK.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::KAMEN.id() {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? {
                    5 | 6 | 7 | 8 | -1 => {
                        mes(cx, &["the dwarf is leaning on a barrel of home made brew"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("he looks a little drunk"))?;
                        say(cx, Some(player), Some(n), &["hi there, you ok?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["ooooh, my head ...im gone"]).await?;
                        say(cx, Some(player), Some(n), &["what's wrong?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "to much of this home brew my friend",
                                "we make from plant roots",
                                "but it blows your head off",
                                "you don't wanna put it near any naked flames",
                                "want some?",
                            ],
                        )
                        .await?;
                        let menu: i32 = multi(cx, player, Some(n), &["ok then", "no thanks"]).await?;
                        if menu == 0 {
                            npcsay(cx, Some(player), Some(n), &["here you go"]).await?;
                            player.message(cx, Some("you take a sip of brew from kamens glass"))?;
                            player.damage(cx, 5)?;
                            say(cx, Some(player), Some(n), &["aaarrgghh"]).await?;
                            player.message(cx, Some("it tastse horrific and burns your throat"))?;
                            npcsay(cx, Some(player), Some(n), &["ha ha", "i warned you that it's strong stuff"])
                                .await?;
                        } else if menu == 1 {
                            npcsay(cx, Some(player), Some(n), &["your losh"]).await?;
                        }
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::NILOOF.id() {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? {
                    5 => {
                        npcsay(cx, Some(player), Some(n), &["back away..back away..wait..", "..you're human!"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "that's right, i'm on a quest for king lathas",
                                "we need to find a way through these caverns",
                            ],
                        )
                        .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "ha ha, listen up, we came here as miners decades ago",
                                "completely unaware of the evil that lurked in the caverns",
                                "there's no way through, not while iban still rules",
                                "he controls the gateway,the only way to the other side",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["what gateway?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "it once stood as the the 'well of voyage'",
                                "a gateway to west runescape",
                                "now ibans moulded it into a pit of the damned",
                                "a portal to zamoraks darkest realms",
                                "he sends his followers there, never to return",
                                "only once iban is destroyed can the well be restored",
                            ],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["but how?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "if i knew, i would have slain him already",
                                "seek out the witch, his guide , his only confidante",
                                "only she knows how to rid us of iban",
                                "she lives on the platforms above, we dare not go there",
                                "here, take some food to aid your journey",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("Niloof give you some food"))?;
                        give(cx, Some(player), ItemId::MEAT_PIE.id(), 2)?;
                        give(cx, Some(player), ItemId::CHOCOLATE_BOMB.id(), 1)?;
                        give(cx, Some(player), ItemId::MEAT_PIZZA.id(), 1)?;
                        say(cx, Some(player), Some(n), &["thanks niloof, take care"]).await?;
                        npcsay(cx, Some(player), Some(n), &["you too"]).await?;
                        player.update_quest_stage(
                            cx,
                            fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS,
                            6,
                        )?;
                    }
                    6 => {
                        if player.get_cache(cx)?.has_key(cx, Some("doll_of_iban"))? {
                            say(cx, Some(player), Some(n), &["niloof, i found the witch's house"]).await?;
                            npcsay(cx, Some(player), Some(n), &["and...?"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::A_DOLL_OF_IBAN.id(),
                                Some(false),
                            )? && (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::OLD_JOURNAL.id(),
                                Some(false),
                            )?) {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["i found this old book", "i'm not sure if it's of any use to you traveller"],
                                )
                                .await?;
                                give(cx, Some(player), ItemId::OLD_JOURNAL.id(), 1)?;
                                return Ok(());
                            } else if !player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::A_DOLL_OF_IBAN.id(),
                                Some(false),
                            )? {
                                say(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["i found a strange doll and a book", "but i've lost the doll"],
                                )
                                .await?;
                                npcsay(cx, Some(player), Some(n), &["well it's a good job i found it"]).await?;
                                give(cx, Some(player), ItemId::A_DOLL_OF_IBAN.id(), 1)?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "the witches rag doll, this here be black magic traveller",
                                        "mixed with the right ingredients the doll can inflict serious harm",
                                        "these four elements of being are guarded somewhere in this cave",
                                        "his shadow, his flesh, his conscience and his blood",
                                        "if you can retrieve these,combined with the doll...",
                                        "you will be able destroy iban...",
                                        "and ressurect the 'well of voyage'",
                                    ],
                                )
                                .await?;
                                if !player.get_carried_items(cx)?.has_catalog_id(
                                    cx,
                                    ItemId::OLD_JOURNAL.id(),
                                    Some(false),
                                )? {
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["i found this old book", "i'm not sure if it's of any use to you traveller"],
                                    )
                                    .await?;
                                    give(cx, Some(player), ItemId::OLD_JOURNAL.id(), 1)?;
                                }
                                return Ok(());
                            }
                            say(cx, Some(player), Some(n), &["i found a strange book and this.."]).await?;
                            player.message(cx, Some("you show niloof the strange doll"))?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["the witches rag doll, this here be black magic traveller"],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(n), &["iban was magically conjured in that very item"])
                                .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["his four elements of bieng are guarded somewhere in this cave"],
                            )
                            .await?;
                            npcsay(cx, Some(player), Some(n), &["his shadow, his flesh, his conscience and his blood"])
                                .await?;
                            npcsay(cx, Some(player), Some(n), &["if you can retrieve these, with the flask..."])
                                .await?;
                            npcsay(cx, Some(player), Some(n), &["you will be able destroy iban..."]).await?;
                            npcsay(cx, Some(player), Some(n), &["and ressurect the 'well of voyage'"]).await?;
                        } else {
                            say(cx, Some(player), Some(n), &["hello niloof"]).await?;
                            npcsay(cx, Some(player), Some(n), &["so you still live, not many survive down here"])
                                .await?;
                            say(cx, Some(player), Some(n), &["as i can see"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "don't stay too long traveller",
                                    "ibans calls will soon penetrate your delicate human mind",
                                    "and you'll also become one of his minions",
                                    "you must go above and find the witch kardia",
                                    "she holds the secret to ibans destruction",
                                ],
                            )
                            .await?;
                        }
                    }
                    7 => {
                        say(cx, Some(player), Some(n), &["hi niloof"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["traveller, thank the stars you're still around", "i thought your time had come"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["i've still a few years in me yet"]).await?;
                        if !player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::A_DOLL_OF_IBAN.id(),
                            Some(false),
                        )? {
                            npcsay(cx, Some(player), Some(n), &["i found something i think you need traveller"])
                                .await?;
                            say(cx, Some(player), Some(n), &["the doll?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["i found it while slaying some of the souless, here"])
                                .await?;
                            player.message(cx, Some("niloof gives you the doll of iban"))?;
                            give(cx, Some(player), ItemId::A_DOLL_OF_IBAN.id(), 1)?;
                        }
                        say(cx, Some(player), Some(n), &["it's about time i delt with iban"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["good luck to you, you'll need it", "may the strength of the elders be with you"],
                        )
                        .await?;
                        say(cx, Some(player), Some(n), &["take care niloof"]).await?;
                    }
                    8 | -1 => {
                        player.message(cx, Some("the dwarf seems to be busy"))?;
                    }
                    _ => {}
                }
            } else if n.get_id(cx)? == NpcId::KLANK.id() {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? {
                    5 | 6 => {
                        if player.get_cache(cx)?.has_key(cx, Some("doll_of_iban"))? {
                            say(cx, Some(player), Some(n), &["hi klank"]).await?;
                            npcsay(cx, Some(player), Some(n), &["traveller,I hear you plan to destroy iban"]).await?;
                            say(cx, Some(player), Some(n), &["that's right"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "i have a gift for you, they may help",
                                    "i crafted these long ago to protect myself...",
                                    "from the teeth of the souless, their bite is vicous",
                                    "i haven't seen a another pair which can with stand their jaws",
                                ],
                            )
                            .await?;
                            player.message(cx, Some("klank gives you a pair of gaunlets"))?;
                            give(cx, Some(player), ItemId::KLANKS_GAUNTLETS.id(), 1)?;
                            player.message(cx, Some("and a tinderbox"))?;
                            give(cx, Some(player), ItemId::TINDERBOX.id(), 1)?;
                            say(cx, Some(player), Some(n), &["thanks klank"]).await?;
                            npcsay(cx, Some(player), Some(n), &["good luck traveller, give iban a slap for me"])
                                .await?;
                        } else {
                            say(cx, Some(player), Some(n), &["hello my good man"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Good day to you outsider",
                                    "i'm klank, i'm the only blacksmith still alive down here",
                                    "infact we're the only ones that haven't yet turned",
                                    "if you're not carefull you'll become one of them too",
                                ],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["who?.. ibans followers"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["they're not followers, they're slaves, they're the souless"],
                            )
                            .await?;
                            let menu: i32 = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &["what happened to them?", "no wonder their breath was soo bad"],
                            )
                            .await?;
                            //do not send over
                            if menu == 0 {
                                say(cx, Some(player), Some(n), &["what happened to them?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "they were normal once, adventurers, treasure hunters",
                                        "but men are weak, they couldn't ignore the vocies",
                                        "now they all seem to think with one conscience..",
                                        "as if they're being controlled by one being",
                                    ],
                                )
                                .await?;
                                say(cx, Some(player), Some(n), &["iban?"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "maybe?... maybe zamorak himself",
                                        "those who try and fight it...",
                                        "iban locks in cages, until their minds are too weak to resist",
                                        "eventually they all fall to his control",
                                        "here take this, i don't need it",
                                    ],
                                )
                                .await?;
                                player.message(cx, Some("klank gives you a tinderbox"))?;
                                give(cx, Some(player), ItemId::TINDERBOX.id(), 1)?;
                            } else if menu == 1 {
                                say(cx, Some(player), Some(n), &["no wonder they're breath was soo bad"]).await?;
                                npcsay(cx, Some(player), Some(n), &["you think this is funny.. eh"]).await?;
                                say(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["not really, just trying to lighten up the conversation"],
                                )
                                .await?;
                                npcsay(cx, Some(player), Some(n), &["here take this, i don't need it"]).await?;
                                player.message(cx, Some("klank gives you a tinderbox"))?;
                                give(cx, Some(player), ItemId::TINDERBOX.id(), 1)?;
                            }
                        }
                    }
                    7 | 8 | -1 => {
                        say(cx, Some(player), Some(n), &["hello klank"]).await?;
                        npcsay(cx, Some(player), Some(n), &["hello again adventurer, so you're still around"]).await?;
                        say(cx, Some(player), Some(n), &["still here!"]).await?;
                        let menu: i32 =
                            multi(cx, player, Some(n), &["have you anymore gauntlets?", "take care klank"]).await?;
                        if menu == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["well..yes, but they're not cheap to make", "i'll have to sell you a pair"],
                            )
                            .await?;
                            say(cx, Some(player), Some(n), &["how much?"]).await?;
                            npcsay(cx, Some(player), Some(n), &["5000 coins"]).await?;
                            let menu2: i32 =
                                multi(cx, player, Some(n), &["5000, you must be joking", "ok then, i'll take a pair"])
                                    .await?;
                            if menu2 == 0 {
                                npcsay(cx, Some(player), Some(n), &["we don't joke down here, friend"]).await?;
                            } else if menu2 == 1 {
                                if ifheld(cx, player, ItemId::COINS.id(), 5000)? {
                                    player.message(cx, Some("you give klank 5000 coins..."))?;
                                    let _ = player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new_i32_i32(cx, ItemId::COINS.id(), 5000)?))?;
                                    player.message(cx, Some("...and klank gives you a pair of guanletts"))?;
                                    give(cx, Some(player), ItemId::KLANKS_GAUNTLETS.id(), 1)?;
                                    npcsay(cx, Some(player), Some(n), &["there you go..i hope they help"]).await?;
                                    say(cx, Some(player), Some(n), &["i'll see you around klank"]).await?;
                                } else {
                                    say(cx, Some(player), Some(n), &["oh dear, i haven't enough money"]).await?;
                                    npcsay(
                                        cx,
                                        Some(player),
                                        Some(n),
                                        &["sorry, i can't sell them any cheaper than that"],
                                    )
                                    .await?;
                                }
                            }
                        } else if menu == 1 {
                            npcsay(cx, Some(player), Some(n), &["you too adventurer"]).await?;
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
