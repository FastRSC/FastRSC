// Translated from fastrsc/content/plugins/authentic/npcs/shilo/JungleForester.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct JungleForester {
    me: Weak<JungleForester>,
}
impl JungleForester {
    pub fn new(cx: &Cx) -> Result<Rc<JungleForester>> {
        Ok(Rc::new_cyclic(|me| JungleForester { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<JungleForester> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn legends_quest_jungle_forester_dialogue(
        &self,
        cx: &Cx,
        player: Player,
        n: Npc,
        c_id: i32,
    ) -> Result<()> {
        if n.get_id(cx)? == NpcId::JUNGLE_FORESTER.id() {
            if c_id == (-1) {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? {
                    1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | -1 => {
                        npcsay(cx, Some(player), Some(n), &["Hello friend, you're a long way from civilisation!"])
                            .await?;
                        let opt: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "How do I get into the Kharazi jungle?",
                                "What do you do here?",
                                "Have you seen any natives in the jungle?",
                            ],
                        )
                        .await?;
                        if opt == 0 {
                            Box::pin(self.legends_quest_jungle_forester_dialogue(
                                cx,
                                player,
                                n,
                                JungleForesterNPC_LegendsQuest::KHARAZI_JUNGLE,
                            ))
                            .await?;
                        } else if opt == 1 {
                            Box::pin(self.legends_quest_jungle_forester_dialogue(
                                cx,
                                player,
                                n,
                                JungleForesterNPC_LegendsQuest::WHAT_DO_YOU_DO_HERE,
                            ))
                            .await?;
                        } else if opt == 2 {
                            Box::pin(self.legends_quest_jungle_forester_dialogue(
                                cx,
                                player,
                                n,
                                JungleForesterNPC_LegendsQuest::NATIVES_IN_THE_JUNGLE,
                            ))
                            .await?;
                        }
                    }
                    _ => {}
                }
            }
            match c_id {
                JungleForesterNPC_LegendsQuest::WHAT_DO_YOU_DO_HERE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I'm a forester, and I specialise in exotic woods. ",
                            "I've not managed to penetrate the Kharazi jungle very far,",
                            "but I have found some interesting specimens of trees.",
                            "If you do happen to get into the Kharazi jungle, do come and let me know.",
                            "I'd love to be able to safely navigate my own way in and out.",
                        ],
                    )
                    .await?;
                    let menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "How do I get into the Kharazi jungle?",
                            "Have you seen any natives in the jungle?",
                            "Ok thanks",
                        ],
                    )
                    .await?;
                    if menu == 0 {
                        Box::pin(self.legends_quest_jungle_forester_dialogue(
                            cx,
                            player,
                            n,
                            JungleForesterNPC_LegendsQuest::KHARAZI_JUNGLE,
                        ))
                        .await?;
                    } else if menu == 1 {
                        Box::pin(self.legends_quest_jungle_forester_dialogue(
                            cx,
                            player,
                            n,
                            JungleForesterNPC_LegendsQuest::NATIVES_IN_THE_JUNGLE,
                        ))
                        .await?;
                    } else if menu == 2 {
                        Box::pin(self.legends_quest_jungle_forester_dialogue(
                            cx,
                            player,
                            n,
                            JungleForesterNPC_LegendsQuest::OK_THANKS,
                        ))
                        .await?;
                    }
                }
                JungleForesterNPC_LegendsQuest::NATIVES_IN_THE_JUNGLE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well, I've heard some funny sounds...",
                            "And I think I've seen a native...but I'm not sure",
                            "They generally don't like to be seen I guess...",
                            "But I found an item that you might be interested in.",
                            "You swing it above your head and it makes a strange sound,",
                            "it seems to attract their attention.",
                        ],
                    )
                    .await?;
                    let opt: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Can I have the item please?", "How do I get into the jungle?", "Ok thanks"],
                    )
                    .await?;
                    if opt == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well, I wish I could give it to you.",
                                "However, I have grown fond of it.",
                                "And it may help me incase I get lost in the jungle.",
                            ],
                        )
                        .await?;
                        let opt3: i32 =
                            multi(cx, player, Some(n), &["Will you trade something for it?", "Ok thanks"]).await?;
                        if opt3 == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well, if you have something interesting, let me have a look at it",
                                    "and I'll offer you something in return...",
                                    "OK, I have to go now, but it's been nice talking with you.",
                                ],
                            )
                            .await?;
                        } else if opt3 == 1 {
                            Box::pin(self.legends_quest_jungle_forester_dialogue(
                                cx,
                                player,
                                n,
                                JungleForesterNPC_LegendsQuest::OK_THANKS,
                            ))
                            .await?;
                        }
                    } else if opt == 1 {
                        Box::pin(self.legends_quest_jungle_forester_dialogue(
                            cx,
                            player,
                            n,
                            JungleForesterNPC_LegendsQuest::KHARAZI_JUNGLE,
                        ))
                        .await?;
                    } else if opt == 2 {
                        Box::pin(self.legends_quest_jungle_forester_dialogue(
                            cx,
                            player,
                            n,
                            JungleForesterNPC_LegendsQuest::OK_THANKS,
                        ))
                        .await?;
                    }
                }
                JungleForesterNPC_LegendsQuest::KHARAZI_JUNGLE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well, I've not managed it yet, ",
                            "But I heard that someone managed to find a way in..",
                            "But they only just managed to to escape the jungle with their lives.",
                            "Apparently he was on a mission to map the area.",
                            "How foolish is that?",
                        ],
                    )
                    .await?;
                    let option: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "Well, in fact I plan to map that area myself.",
                            "Are you calling me foolish?",
                            "What do you do here?",
                            "Have you seen any natives in the jungle?",
                            "Ok thanks",
                        ],
                    )
                    .await?;
                    if option == 0 {
                        mes(cx, &["The forester looks very interested.."])?;
                        delay(cx, 2).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Oh, well, that sounds quite good actually...",
                                "Sorry if I sounded rude before, it just didn't seem like a good idea to me.",
                                "I guess I just wouldn't want to do it myself.",
                                "But a map of that area would certainly be a big task.",
                                "And it would certainly be very useful...",
                            ],
                        )
                        .await?;
                        mes(cx, &["The forester looks very thoughtfull"])?;
                        delay_none(cx).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Hey, if you manage to complete it, be sure to let me take a look!",
                                "Well, best of luck with it, I'm sure you're going to need it.",
                            ],
                        )
                        .await?;
                        let opt2: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &[
                                "Do you have any other tips about the Kharazi jungle?",
                                "Have you seen any natives in the jungle?",
                                "Ok thanks",
                            ],
                        )
                        .await?;
                        if opt2 == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["Not really, but I would say be careful, it's a dangerous place.", "And good luck."],
                            )
                            .await?;
                        } else if opt2 == 1 {
                            Box::pin(self.legends_quest_jungle_forester_dialogue(
                                cx,
                                player,
                                n,
                                JungleForesterNPC_LegendsQuest::NATIVES_IN_THE_JUNGLE,
                            ))
                            .await?;
                        } else if opt2 == 2 {
                            Box::pin(self.legends_quest_jungle_forester_dialogue(
                                cx,
                                player,
                                n,
                                JungleForesterNPC_LegendsQuest::OK_THANKS,
                            ))
                            .await?;
                        }
                    } else if option == 1 {
                        npcsay(cx, Some(player), Some(n), &["No, of course not...", "Sorry, I have to be on myway..."])
                            .await?;
                    } else if option == 2 {
                        Box::pin(self.legends_quest_jungle_forester_dialogue(
                            cx,
                            player,
                            n,
                            JungleForesterNPC_LegendsQuest::WHAT_DO_YOU_DO_HERE,
                        ))
                        .await?;
                    } else if option == 3 {
                        Box::pin(self.legends_quest_jungle_forester_dialogue(
                            cx,
                            player,
                            n,
                            JungleForesterNPC_LegendsQuest::NATIVES_IN_THE_JUNGLE,
                        ))
                        .await?;
                    } else if option == 4 {
                        Box::pin(self.legends_quest_jungle_forester_dialogue(
                            cx,
                            player,
                            n,
                            JungleForesterNPC_LegendsQuest::OK_THANKS,
                        ))
                        .await?;
                    }
                }
                JungleForesterNPC_LegendsQuest::MAKE_A_COPY => {
                    npcsay(cx, Some(player), Some(n), &["Many thanks friend."]).await?;
                    mes(cx, &["The Jungle Forester takes out some parchment and some charcoal."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["He studiously renders another copy of your map."])?;
                    delay(cx, 2).await?;
                    npcsay(cx, Some(player), Some(n), &["Many thanks friend."]).await?;
                    mes(cx, &["He takes out a strange looking object and hands it to you."])?;
                    delay(cx, 2).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Here, I won't be needing this any longer, and it may help you.",
                            "Whenever I've used it before, it attracted the attention of jungle natives.",
                        ],
                    )
                    .await?;
                    give(cx, Some(player), ItemId::BULL_ROARER.id(), 1)?;
                }
                JungleForesterNPC_LegendsQuest::OK_THANKS => {
                    npcsay(cx, Some(player), Some(n), &["You're welcome!", "See you around..."]).await?;
                }
                _ => {}
            }
        }
        Ok(())
    }
    pub async fn default_jungle_forester_dialogue(&self, cx: &Cx, player: Player, n: Npc, c_id: i32) -> Result<()> {
        if n.get_id(cx)? == NpcId::JUNGLE_FORESTER.id() {
            if c_id == (-1) {
                npcsay(cx, Some(player), Some(n), &["Hello friend, you're a long way from civilisation!"]).await?;
                let menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["What do you do here?", "How do I get into the jungle?", "Who are you?"],
                )
                .await?;
                if menu == 0 {
                    Box::pin(self.default_jungle_forester_dialogue(
                        cx,
                        player,
                        n,
                        JungleForesterNPC::WHAT_DO_YOU_DO_HERE,
                    ))
                    .await?;
                } else if menu == 1 {
                    Box::pin(self.default_jungle_forester_dialogue(cx, player, n, JungleForesterNPC::KHARAZI_JUNGLE))
                        .await?;
                } else if menu == 2 {
                    Box::pin(self.default_jungle_forester_dialogue(cx, player, n, JungleForesterNPC::WHO_ARE_YOU))
                        .await?;
                }
            }
            match c_id {
                JungleForesterNPC::WHAT_DO_YOU_DO_HERE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I'm a forester, and I specialise in exotic woods. ",
                            "I've not managed to penetrate the Kharazi jungle very far,",
                            "but I have found some interesting specimens of trees.",
                            "If you do happen to get into the Kharazi jungle, do come and let me know.",
                            "I'd love to be able to safely navigate my own way in and out.",
                        ],
                    )
                    .await?;
                    let menu: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &["Who are you?", "How do I get into the Kharazi jungle?", "Ok thanks"],
                    )
                    .await?;
                    if menu == 0 {
                        Box::pin(self.default_jungle_forester_dialogue(cx, player, n, JungleForesterNPC::WHO_ARE_YOU))
                            .await?;
                    } else if menu == 1 {
                        Box::pin(self.default_jungle_forester_dialogue(
                            cx,
                            player,
                            n,
                            JungleForesterNPC::KHARAZI_JUNGLE,
                        ))
                        .await?;
                    } else if menu == 2 {
                        Box::pin(self.default_jungle_forester_dialogue(cx, player, n, JungleForesterNPC::OK_THANKS))
                            .await?;
                    }
                }
                JungleForesterNPC::WHO_ARE_YOU => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["I'm a jungle forester,", "Names mean little in this part of the world."],
                    )
                    .await?;
                    let sub_menu: i32 =
                        multi(cx, player, Some(n), &["What do you do here?", "How do I get into the Kharazi jungle?"])
                            .await?;
                    if sub_menu == 0 {
                        Box::pin(self.default_jungle_forester_dialogue(
                            cx,
                            player,
                            n,
                            JungleForesterNPC::WHAT_DO_YOU_DO_HERE,
                        ))
                        .await?;
                    } else if sub_menu == 1 {
                        Box::pin(self.default_jungle_forester_dialogue(
                            cx,
                            player,
                            n,
                            JungleForesterNPC::KHARAZI_JUNGLE,
                        ))
                        .await?;
                    }
                }
                JungleForesterNPC::KHARAZI_JUNGLE => {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well, I've not managed it yet, ",
                            "But I heard that someone managed to find a way in..",
                            "But they only just managed to to escape the jungle with their lives.",
                            "Apparently he was on a mission to map the area.",
                            "How foolish is that?",
                        ],
                    )
                    .await?;
                    let sub_menu2: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["So someone managed to get into the Kharazi Jungle?", "What do you do here?", "Ok thanks"],
                    )
                    .await?;
                    //do not send over
                    if sub_menu2 == 0 {
                        say(cx, Some(player), Some(n), &["So someone managed to get into the Jungle?"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Yes, he said he was from some place...near the Barbarian outpost.",
                                "Mentioned something about a legend ?",
                                "It meant nothing to me though.",
                            ],
                        )
                        .await?;
                        let sub_menu3: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["How do I get into the jungle?", "What do you do here?", "Ok thanks"],
                        )
                        .await?;
                        //do not send over
                        if sub_menu3 == 0 {
                            say(cx, Some(player), Some(n), &["How do I get into the Kharazi jungle?"]).await?;
                            Box::pin(self.default_jungle_forester_dialogue(
                                cx,
                                player,
                                n,
                                JungleForesterNPC::KHARAZI_JUNGLE,
                            ))
                            .await?;
                        } else if sub_menu3 == 1 {
                            say(cx, Some(player), Some(n), &["What do you do here?"]).await?;
                            Box::pin(self.default_jungle_forester_dialogue(
                                cx,
                                player,
                                n,
                                JungleForesterNPC::WHAT_DO_YOU_DO_HERE,
                            ))
                            .await?;
                        } else if sub_menu3 == 2 {
                            say(cx, Some(player), Some(n), &["Ok thanks"]).await?;
                            Box::pin(self.default_jungle_forester_dialogue(
                                cx,
                                player,
                                n,
                                JungleForesterNPC::OK_THANKS,
                            ))
                            .await?;
                        }
                    } else if sub_menu2 == 1 {
                        say(cx, Some(player), Some(n), &["What do you do here?"]).await?;
                        Box::pin(self.default_jungle_forester_dialogue(
                            cx,
                            player,
                            n,
                            JungleForesterNPC::WHAT_DO_YOU_DO_HERE,
                        ))
                        .await?;
                    } else if sub_menu2 == 2 {
                        say(cx, Some(player), Some(n), &["Ok thanks"]).await?;
                        Box::pin(self.default_jungle_forester_dialogue(cx, player, n, JungleForesterNPC::OK_THANKS))
                            .await?;
                    }
                }
                JungleForesterNPC::OK_THANKS => {
                    npcsay(cx, Some(player), Some(n), &["You're welcome!", "See you around..."]).await?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}
impl TalkNpcTrigger for JungleForester {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::JUNGLE_FORESTER.id());
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::JUNGLE_FORESTER.id() {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::LEGENDS_QUEST)? {
                    0 => {
                        self.default_jungle_forester_dialogue(cx, player, n, -1).await?;
                    }
                    1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | -1 => {
                        self.legends_quest_jungle_forester_dialogue(cx, player, n, -1).await?;
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for JungleForester {
    fn block_use_npc(&self, cx: &Cx, player: Player, n: Npc, item: Item) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::JUNGLE_FORESTER.id())
            && (item.get_catalog_id(cx)? == ItemId::RADIMUS_SCROLLS_COMPLETE.id())); // the complete map.
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (n.get_id(cx)? == NpcId::JUNGLE_FORESTER.id())
                && (item.get_catalog_id(cx)? == ItemId::RADIMUS_SCROLLS_COMPLETE.id())
            {
                // the complete map.
                player.message(cx, Some("You show the completed map of Kharazi Jungle to the Forester."))?;
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BULL_ROARER.id(), None)? {
                    // if already have the bull roarer
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "It's a great map, thanks for letting me take a copy!",
                            "It has helped me out a number of times now.",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                npcsay(cx, Some(player), Some(n), &["*Gasp*"]).await?;
                player.message(cx, Some("The jungle forester looks speechless."))?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "This is very impressive!",
                        "I'm amazed, it's just great!",
                        "Do you mind if I make a copy of it, and I'll give you an item in return.",
                    ],
                )
                .await?;
                let menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &[
                        "Yes, go ahead make a copy!",
                        "What will you give me in return?",
                        "Sorry, I must complete my quest.",
                    ],
                )
                .await?;
                if menu == 0 {
                    self.legends_quest_jungle_forester_dialogue(
                        cx,
                        player,
                        n,
                        JungleForesterNPC_LegendsQuest::MAKE_A_COPY,
                    )
                    .await?;
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["Well, I can offer you this?"]).await?;
                    mes(cx, &["The Jungle Forester takes out a strange looking object."])?;
                    delay(cx, 2).await?;
                    mes(cx, &["It looks like a wooden pole, with string attached to one end."])?;
                    delay(cx, 2).await?;
                    player.message(cx, Some("And at the other end of the string is shaped piece of wood."))?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "If you swing this above your head, it makes a strange sound.",
                            "I noticed that it attracts the attention of the natives.",
                            "Is it a deal? Can I make a copy of your map?",
                        ],
                    )
                    .await?;
                    let opt: i32 =
                        multi(cx, player, Some(n), &["Yes, go ahead make a copy!", "Sorry, I must complete my quest."])
                            .await?;
                    if opt == 0 {
                        self.legends_quest_jungle_forester_dialogue(
                            cx,
                            player,
                            n,
                            JungleForesterNPC_LegendsQuest::MAKE_A_COPY,
                        )
                        .await?;
                    } else if opt == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Very well friend, I understand, I must be on my way as well."],
                        )
                        .await?;
                        player.message(cx, Some("The Jungle Forester seems a bit annoyed...and wanders off."))?;
                    }
                } else if menu == 2 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Very well friend, I understand, I must be on my way as well."],
                    )
                    .await?;
                    player.message(cx, Some("The Jungle Forester seems a bit annoyed...and wanders off."))?;
                }
            }
            Ok(())
        })
    }
}
/*
 * JungleForesterNPC class is for not started Legends quest.
 */
pub struct JungleForesterNPC {
    me: Weak<JungleForesterNPC>,
}
impl JungleForesterNPC {
    pub const WHAT_DO_YOU_DO_HERE: i32 = 0;
    pub const WHO_ARE_YOU: i32 = 1;
    pub const KHARAZI_JUNGLE: i32 = 2;
    pub const OK_THANKS: i32 = 3;
    pub fn new(cx: &Cx) -> Result<Rc<JungleForesterNPC>> {
        Ok(Rc::new_cyclic(|me| JungleForesterNPC { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<JungleForesterNPC> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
pub struct JungleForesterNPC_LegendsQuest {
    me: Weak<JungleForesterNPC_LegendsQuest>,
}
impl JungleForesterNPC_LegendsQuest {
    pub const WHAT_DO_YOU_DO_HERE: i32 = 0;
    pub const WHO_ARE_YOU: i32 = 1;
    pub const KHARAZI_JUNGLE: i32 = 2;
    pub const NATIVES_IN_THE_JUNGLE: i32 = 3;
    pub const MAKE_A_COPY: i32 = 4;
    pub const OK_THANKS: i32 = 5;
    pub fn new(cx: &Cx) -> Result<Rc<JungleForesterNPC_LegendsQuest>> {
        Ok(Rc::new_cyclic(|me| JungleForesterNPC_LegendsQuest { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<JungleForesterNPC_LegendsQuest> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
