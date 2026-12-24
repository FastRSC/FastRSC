// Translated from fastrsc/content/plugins/authentic/npcs/varrock/Reldo.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::custom::minigames::army_of_obscurity::ArmyOfObscurity;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld_player_i32;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::util::staff_rank;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Reldo {
    me: Weak<Reldo>,
}
impl Reldo {
    pub fn new(cx: &Cx) -> Result<Rc<Reldo>> {
        Ok(Rc::new_cyclic(|me| Reldo { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Reldo> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn superchisel_quest_dialogue(cx: &Cx, player: Player, npc: Npc, state: i32) -> Result<()> {
        match state {
            2 => {
                say(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        Some(format!("Hey Reldo, it's me, {},", player.get_username(cx)?)),
                        Some("the one talking to you through the superchisel earlier.".to_string()),
                    ],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "Right, the superchisel!",
                        "I'm definitely excited to examine that artifact",
                        "Could I please see it?",
                    ],
                )
                .await?;
                let choice: i32 = multi(
                    cx,
                    player,
                    Some(npc),
                    &["I think I'd rather hold onto it for now", "Sure, that's why I'm here"],
                )
                .await?;
                if choice == 0 {
                    say(cx, Some(player), Some(npc), &["I really just, feel the need to keep twiddling it..."]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Bizarre. It seems to have an entrancing effect", "on those who come in contact with it..."],
                    )
                    .await?;
                    delay(cx, 1).await?;
                    npcsay(cx, Some(player), Some(npc), &["I hope you'll reconsider. I need it for my research."])
                        .await?;
                } else if choice == 1 {
                    npcsay(cx, Some(player), Some(npc), &["Excellent!"]).await?;
                    if !(player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SUPERCHISEL.id())?))?
                        > ((-1) as i64))
                    {
                        npcsay(cx, Some(player), Some(npc), &["Erm. Actually do you not have it?"]).await?;
                        say(
                            cx,
                            Some(player),
                            Some(npc),
                            &["Uhhm... I'll try to find it again... one minute", "I'm sure it can't have gone far"],
                        )
                        .await?;
                        npcsay(cx, Some(player), Some(npc), &["That would be really irresponsible to have lost it."])
                            .await?;
                        say(cx, Some(player), Some(npc), &["No, I'm sure it's somewhere..."]).await?;
                        return Ok(());
                    }
                    npcsay(cx, Some(player), Some(npc), &["Hmmm..."]).await?;
                    delay(cx, 2).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "This is a real mystery.",
                            "and... I really feel the need to...",
                            "twiddle it",
                            "for some reason...",
                        ],
                    )
                    .await?;
                    delay(cx, 2).await?;
                    npcsay(cx, Some(player), Some(npc), &["Please give me some time to research this."]).await?;
                    player.get_cache(cx)?.set(cx, "superchiselquest", 3)?;
                }
            }
            3 => {
                say(cx, Some(player), Some(npc), &["Did you find anything out yet?"]).await?;
                mes(cx, &["Reldo is busy twiddling the superchisel"])?;
                player.get_cache(cx)?.set(cx, "superchiselquest", 4)?;
            }
            4 => {
                say(cx, Some(player), Some(npc), &["Reldo?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        Some(format!("Ah, {},", player.get_username(cx)?)),
                        Some("I've made some discoveries regarding the superchisel.".to_string()),
                    ],
                )
                .await?;
                say(cx, Some(player), Some(npc), &["Great!"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "It seems to date back to the First Age",
                        "Around the time that mankind was first learning",
                        "how to make jewelry out of gold.",
                    ],
                )
                .await?;
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "It's enchanted with some kind of Reality bending magicks",
                        "Which when combined with the Body Essence of Man",
                    ],
                )
                .await?;
                delay_none(cx).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(npc),
                    &[
                        "through a \"twiddling\" action,",
                        "lets the user access powers that until now",
                        "I did not know were possible.",
                    ],
                )
                .await?;
                let mut powerchoice: i32 = -2;
                while (powerchoice != (-1)) && (powerchoice != 2) {
                    powerchoice = multi(
                        cx,
                        player,
                        Some(npc),
                        &[
                            "What kind of powers?",
                            "Reality bending magicks?",
                            "Errr, wow!!! So can I have it back then?",
                        ],
                    )
                    .await?;
                    match powerchoice {
                        0 => {
                            npcsay(cx, Some(player), Some(npc), &["Well, truthfully,", "I'm not entirely sure."])
                                .await?;
                            mes(cx, &["Reldo looks sheepish"])?;
                            delay(cx, 4).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    Some("It seems that many of the powers I tried".to_string()),
                                    Some("whispered back a kind of,".to_string()),
                                    Some("ominous message in my ear".to_string()),
                                    Some(format!("\"{}", jstr(&nn(&config(cx)?)?.bad_syntax_prefix(cx)?))),
                                    Some("@whi@Only administrators can use this command@yel@\"".to_string()),
                                ],
                            )
                            .await?;
                            delay(cx, 2).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Which, I'm not exactly sure what that means",
                                    "Or how to become an \"administrator\"",
                                    "But from some of the thoughts",
                                    "panging in my head as I twiddled",
                                    "I felt that in the right hands,",
                                    "That of an \"administrator\",",
                                ],
                            )
                            .await?;
                            delay(cx, 2).await?;
                            npcsay(cx, Some(player), Some(npc), &["This could be a truly terrifying object of power."])
                                .await?;
                        }
                        1 => {
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Yes, Reality bending.",
                                    "In one of my many chats with Traiborn the wizard",
                                    "We were discussing old mythology from the First Age",
                                    "And the topic of \"Reality-runes\" arose.",
                                    "I believe this object bears the signature of that type of power.",
                                ],
                            )
                            .await?;
                            delay(cx, 3).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Until now, I had not been aware of any surviving evidence",
                                    "that Reality bending magicks ever really existed.",
                                    "It has only been observed in historical accounts, myths.",
                                ],
                            )
                            .await?;
                        }
                        2 => {
                            mes(cx, &["Reldo hesitates a moment"])?;
                            delay(cx, 4).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &["Yes, I suppose it is yours.", "Please take good care of this artifact."],
                            )
                            .await?;
                            // staff_item_superchisel off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
                            if player.has_elevated_priveledges(cx)? && staff_rank::item(cx, player, "superchisel")? {
                                give(cx, Some(player), ItemId::SUPERCHISEL.id(), 1)?;
                                // Its staff row, a deliberate deviation (design §2, D-staff-audit).
                                staff_rank::used(
                                    cx,
                                    player,
                                    "superchisel",
                                    None,
                                    &[
                                        Obj::from("given".to_string()),
                                        Obj::from("by".to_string()),
                                        Obj::from("reldo".to_string()),
                                    ],
                                )?;
                            }
                            say(cx, Some(player), Some(npc), &["And about that census information...?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &["Yes, about that.", "This is to be kept strictly between you and me"],
                            )
                            .await?;
                            say(cx, Some(player), Some(npc), &["Naturally."]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "For the past several decades now,",
                                    "the King has ordered a census to be conducted",
                                    "of all citizens living in Varrock.",
                                    "This is public knowledge.",
                                    "However recently, he has also asked that I conduct a census",
                                    "in kingdoms outside of Varrock",
                                    "To keep tabs on our neighbours.",
                                ],
                            )
                            .await?;
                            delay_none(cx).await?;
                            say(cx, Some(player), Some(npc), &["That sounds like an awful lot of work"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "Yes. It has been monumental task for me",
                                    "Requiring a lot of time and effort",
                                    "But actually, thanks to you,",
                                    "and with some help from Traiborn,",
                                    "We've been able to reverse-engineer",
                                    "some of the Reality bending magicks",
                                    "behind the Super chisel.",
                                ],
                            )
                            .await?;
                            let youdidwhat: i32 = multi(
                                cx,
                                player,
                                Some(npc),
                                &["You did what?!", "How does that help collect census information?"],
                            )
                            .await?;
                            if youdidwhat == 0 {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &[
                                        "You'll have to forgive me for taking it to him without asking...!",
                                        "Traiborn is an odd one,",
                                        "but a very knowledgable and close friend of mine",
                                        "Who we at the Royal Palace trust completely.",
                                    ],
                                )
                                .await?;
                                delay(cx, 2).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &[
                                        "Afterall, if he weren't trustworthy,",
                                        "would we really entrust him in the care of one of the keys",
                                        "to the chest containing the Legendary Silverlight?",
                                    ],
                                )
                                .await?;
                                say(
                                    cx,
                                    Some(player),
                                    Some(npc),
                                    &[
                                        "Right, okay,",
                                        "I suppose that's fine then.",
                                        "But how does reverse-engineering the superchisel",
                                        "help to collect census information?",
                                    ],
                                )
                                .await?;
                            }
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "As it turns out,",
                                    "though many of its powers seemed to be",
                                    "gated behind some mysterious",
                                    "\"administrator\" identity,",
                                    "There were many powers",
                                    "that were still accessible to us",
                                    "Including an @gre@::onlinelist@yel@ option",
                                    "Which lists the names of all players currently online.",
                                    "This invisible method of census collection",
                                    "and immediate real-time results",
                                    "are an amazing power",
                                    "that should not fall into the wrong hands.",
                                ],
                            )
                            .await?;
                            delay(cx, 2).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(npc),
                                &[
                                    "I was only going to be able provide",
                                    "what I've been able to collect slowly over years",
                                    "But now, if you do decide to contact me",
                                    "I'll pass along those real-time results",
                                    "at no inconvenience to you",
                                ],
                            )
                            .await?;
                            delay(cx, 2).await?;
                            player.get_cache(cx)?.set(cx, "superchiselquest", -1)?;
                            mes(cx, &["Well done.You have completed the superchisel quest"])?;
                            if nn(&config(cx)?)?.influence_instead_qp(cx)? {
                                player.message(cx, Some("@gre@You just advanced 0 influence level!"))?;
                            } else {
                                player.message(cx, Some("@gre@You haved gained 0 quest point!"))?;
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub async fn knights_sword_dialogue(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "The Imcando Dwarves, you say?",
                "They were the world's most skilled smiths about a hundred years ago",
                "They used secret knowledge",
                "Which they passed down from generation to generation",
                "Unfortunatly about a century ago the once thriving race",
                "Was wiped out during the barbarian invasions of that time",
            ],
        )
        .await?;
        say(cx, Some(player), Some(npc), &["So are there any Imcando left at all?"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "A few of them survived",
                "But with the bulk of their population destroyed",
                "Their numbers have dwindled even further",
                "Last I knew there were a couple living in Asgarnia",
                "Near the cliffs on the Asgarnian southern peninsula",
                "They tend to keep to themselves",
                "They don't tend to tell people that they're the descendants of the Imcando",
                "Which is why people think that the tribe has died out totally",
                "you may have more luck talking to them if you bring them some red berry pie",
                "They really like red berry pie",
            ],
        )
        .await?;
        player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_KNIGHTS_SWORD, 2)?;
        Ok(())
    }
    pub async fn shield_arrav_dialogue(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        say(cx, Some(player), Some(npc), &["OK I've read the book", "Do you know where I can find the Phoenix Gang"])
            .await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "No I don't",
                "I think I know someone who will though",
                "Talk to Baraek, the fur trader in the market place",
                "I've heard he has connections with the Phoenix Gang",
            ],
        )
        .await?;
        say(cx, Some(player), Some(npc), &["Thanks, I'll try that"]).await?;
        if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 1 {
            player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV, 2)?;
        }
        Ok(())
    }
    pub async fn shield_of_arrav_start_dialogue(&self, cx: &Cx, player: Player, npc: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(npc), &["I don't think there's any here"]).await?;
        delay_none(cx).await?;
        npcsay(
            cx,
            Some(player),
            Some(npc),
            &[
                "Let me think actually",
                "If you look in a book",
                "called the shield of Arrav",
                "You'll find a quest in there",
                "I'm not sure where the book is mind you",
                "I'm sure it's somewhere in here",
            ],
        )
        .await?;
        say(cx, Some(player), Some(npc), &["Thankyou"]).await?;
        player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV, 1)?;
        Ok(())
    }
}
impl TalkNpcTrigger for Reldo {
    fn block_talk_npc(&self, cx: &Cx, player: Player, npc: Npc) -> Result<bool> {
        return Ok(npc.get_id(cx)? == NpcId::RELDO.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_cache(cx)?.has_key(cx, Some("superchiselquest"))? {
                let chiselqueststate: i32 = player.get_cache(cx)?.get_int(cx, "superchiselquest")?;
                if chiselqueststate >= 2 {
                    Reldo::superchisel_quest_dialogue(cx, player, npc, chiselqueststate).await?;
                    return Ok(());
                }
            }
            let has_obtained_shield_of_arrav_book_but_not_yet_told_reldo_about_it: bool =
                (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? != 1)
                    && player.get_cache(cx)?.has_key(cx, Some("read_arrav"))?;
            if nn(&config(cx)?)?.army_of_obscurity(cx)?
                && has_obtained_shield_of_arrav_book_but_not_yet_told_reldo_about_it
            {
                let stage: i32 = ArmyOfObscurity::get_stage(cx, player)?;
                if (((stage == ArmyOfObscurity::STAGE_AGREED_TO_GET_BOOK)
                    || (stage == ArmyOfObscurity::STAGE_TALKED_TO_RELDO))
                    || (stage == ArmyOfObscurity::STAGE_GOT_NEW_WORD))
                    || ifheld_player_i32(cx, player, ItemId::NECRONOMICON.id())?
                {
                    ArmyOfObscurity::reldo_dialogue(cx, player, npc, stage).await?;
                    return Ok(());
                }
            }
            if (player.get_cache(cx)?.has_key(cx, Some("read_arrav"))?
                && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 1))
                || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 2)
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_KNIGHTS_SWORD)? != 1 {
                    // player doesn't need to know on the Imcando dwarves
                    self.shield_arrav_dialogue(cx, player, npc).await?;
                } else {
                    let menu_options: List<String> = List::new();
                    menu_options.add("Do you know where I can find the Phoenix Gang?".to_string());
                    menu_options.add("What do you know about the Imcando dwarves?".to_string());
                    let choice_options: Arr<Option<String>> = Arr::filled(menu_options.size(), None)?;
                    let option: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(npc),
                        false,
                        &menu_options.to_array_into(&choice_options).to_vec(),
                    )
                    .await?; //do not send over
                    if option == 0 {
                        self.shield_arrav_dialogue(cx, player, npc).await?;
                    } else if option == 1 {
                        say(cx, Some(player), Some(npc), &["What do you know about the Imcando Dwarves?"]).await?;
                        self.knights_sword_dialogue(cx, player, npc).await?;
                    }
                }
                return Ok(());
            }
            say(cx, Some(player), Some(npc), &["Hello"]).await?;
            npcsay(cx, Some(player), Some(npc), &["Hello stranger"]).await?;
            let options: List<String> = List::new();
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 0 {
                options.add("I'm in search of a quest".to_string());
            }
            options.add("Do you have anything to trade?".to_string());
            options.add("What do you do?".to_string());
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_KNIGHTS_SWORD)? == 1 {
                options.add("What do you know about the Imcando dwarves?".to_string());
            }
            let final_options: Arr<Option<String>> = Arr::filled(options.size(), None)?;
            let option: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(npc),
                false,
                &options.to_array_into(&final_options).to_vec(),
            )
            .await?; //do not send over
            if option == 3 {
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 0)
                    && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_KNIGHTS_SWORD)?
                        == 1)
                {
                    say(cx, Some(player), Some(npc), &["What do you know about the Imcando Dwarves?"]).await?;
                    self.knights_sword_dialogue(cx, player, npc).await?;
                }
            } else if option == 2 {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 0 {
                    say(cx, Some(player), Some(npc), &["What do you do?"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["I'm the palace librarian"]).await?;
                    say(cx, Some(player), Some(npc), &["Ah that's why you're in the library then"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Yes", "Though I might be in here even if I didn't work here", "I like reading"],
                    )
                    .await?;
                } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::THE_KNIGHTS_SWORD)?
                    == 1
                {
                    say(cx, Some(player), Some(npc), &["What do you know about the Imcando Dwarves?"]).await?;
                    self.knights_sword_dialogue(cx, player, npc).await?;
                }
            } else if option == 1 {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 0 {
                    say(cx, Some(player), Some(npc), &["Do you have anything to trade?"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["No, sorry. I'm not the trading type"]).await?;
                    say(cx, Some(player), Some(npc), &["ah well"]).await?;
                } else {
                    say(cx, Some(player), Some(npc), &["What do you do?"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["I'm the palace librarian"]).await?;
                    say(cx, Some(player), Some(npc), &["Ah that's why you're in the library then"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &["Yes", "Though I might be in here even if I didn't work here", "I like reading"],
                    )
                    .await?;
                }
            } else if option == 0 {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHIELD_OF_ARRAV)? == 0 {
                    say(cx, Some(player), Some(npc), &["I'm in search of a quest"]).await?;
                    self.shield_of_arrav_start_dialogue(cx, player, npc).await?;
                } else {
                    say(cx, Some(player), Some(npc), &["Do you have anything to trade?"]).await?;
                    npcsay(cx, Some(player), Some(npc), &["No, sorry. I'm not the trading type"]).await?;
                    say(cx, Some(player), Some(npc), &["ah well"]).await?;
                }
            }
            Ok(())
        })
    }
}
