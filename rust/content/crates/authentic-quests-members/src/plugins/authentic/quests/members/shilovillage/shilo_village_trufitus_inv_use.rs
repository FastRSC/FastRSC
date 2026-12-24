// Translated from fastrsc/content/plugins/authentic/quests/members/shilovillage/ShiloVillageTrufitusInvUse.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ShiloVillageTrufitusInvUse {
    me: Weak<ShiloVillageTrufitusInvUse>,
}
impl ShiloVillageTrufitusInvUse {
    pub fn new(cx: &Cx) -> Result<Rc<ShiloVillageTrufitusInvUse>> {
        Ok(Rc::new_cyclic(|me| ShiloVillageTrufitusInvUse { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ShiloVillageTrufitusInvUse> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn bone_key_work(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(n), &["Does the key work?"]).await?;
        let menu: i32 = multi(
            cx,
            player,
            Some(n),
            &["Yes and I explored inside some sort of cavern.", "I don't know, I haven't tried it yet."],
        )
        .await?;
        if menu == 0 {
            npcsay(cx, Some(player), Some(n), &["How interesting Bwana, did you find anything?"]).await?;
            let submenu: i32 = multi(cx, player, Some(n), &["Not really.", "Yes, I found lots of things."]).await?;
            if submenu == 0 {
                // unsure if also other stages
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Maybe you should go back and try to find some more things.",
                            "Maybe there are more items to be found at Ah Za Rhoon?",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Maybe you should go back and try to find some more things.",
                        "Show me any other items that you may have.",
                        "We need any clue to locate Rashiliyia's resting place.",
                    ],
                )
                .await?;
            } else if submenu == 1 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["If you let me see them Bwana,", "perhaps I can offer you some extra information."],
                )
                .await?;
            }
        } else if menu == 1 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "It may be an idea to try it and then scout out the area.",
                    "If it relates to Rashiliyia, it might help us to defeat her.",
                ],
            )
            .await?;
        }
        Ok(())
    }
    pub async fn corpse_buried_chat(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &["Ah, interesting, so you think that Zadimus gave you the bone?", "What makes you say that?"],
        )
        .await?;
        let alt: i32 =
            multi(cx, player, Some(n), &["He said something after he gave it to me.", "I'm not sure."]).await?;
        if alt == 0 {
            npcsay(cx, Some(player), Some(n), &["What did he say?"]).await?;
            let opt: i32 = multi_player_npc_bool_strs(
                cx,
                player,
                Some(n),
                false,
                &["The spirit said something about keys and kin?", "The spirit rambled on about some nonsense."],
            )
            .await?;
            //do not send over
            if opt == 0 {
                say(cx, Some(player), Some(n), &[" \"The spirit said something about keys and kin?\""]).await?;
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
            } else if opt == 1 {
                say(cx, Some(player), Some(n), &["The spirit rambled on about some nonsense."]).await?;
                npcsay(cx, Some(player), Some(n), &["Oh, so it most likely was not very important then?"]).await?;
            }
        } else if alt == 1 {
            npcsay(cx, Some(player), Some(n), &["Oh, right.", "Come back and talk with me if you get an idea."])
                .await?;
        }
        Ok(())
    }
    pub async fn bronze_necklace_chat(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "Well, Bwana, I would guess that you would need",
                "to get some bronze metal and work it into something",
                "that could be turned into a necklace?",
            ],
        )
        .await?;
        let option3: i32 = multi(cx, player, Some(n), &["What should I put on the necklace?", "Thanks!"]).await?;
        if option3 == 0 {
            Box::pin(self.put_on_necklace_chat(cx, player, n)).await?;
        } else if option3 == 1 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["You're more than welcome Bwana!", "Good luck for the rest of your quest."],
            )
            .await?;
        }
        Ok(())
    }
    pub async fn put_on_necklace_chat(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "Perhaps Zadimus's clue has the answer?",
                "Now, what was it that he said again?",
                "Something about kin and keys?",
            ],
        )
        .await?;
        let option2: i32 = multi(cx, player, Some(n), &["How do I make a bronze necklace?", "Thanks!"]).await?;
        if option2 == 0 {
            Box::pin(self.bronze_necklace_chat(cx, player, n)).await?;
        } else if option2 == 1 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["You're more than welcome Bwana!", "Good luck for the rest of your quest."],
            )
            .await?;
        }
        Ok(())
    }
    pub async fn off_my_hands_chat(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &["I dare not take them, I may be taken", "over by the evil spirit of Rashiliyia!"],
        )
        .await?;
        let opt: i32 = multi(cx, player, Some(n), &["What should I do with them?", "Thanks!"]).await?;
        if opt == 0 {
            Box::pin(self.do_with_them_chat(cx, player, n)).await?;
        } else if opt == 1 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["You're more than welcome Bwana!", "Good luck for the rest of your quest."],
            )
            .await?;
        }
        Ok(())
    }
    pub async fn do_with_them_chat(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(
            cx,
            Some(player),
            Some(n),
            &["Hmm, I'm not exactly sure...", "perhaps there is a clue in one ", "of the artifacts you have found?"],
        )
        .await?;
        let opt2: i32 = multi(cx, player, Some(n), &["Can you take them off my hands?", "Thanks!"]).await?;
        if opt2 == 0 {
            Box::pin(self.off_my_hands_chat(cx, player, n)).await?;
        } else if opt2 == 1 {
            npcsay(
                cx,
                Some(player),
                Some(n),
                &["You're more than welcome Bwana!", "Good luck for the rest of your quest."],
            )
            .await?;
        }
        Ok(())
    }
}
impl UseNpcTrigger for ShiloVillageTrufitusInvUse {
    fn block_use_npc(&self, cx: &Cx, player: Player, n: Npc, item: Item) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::TRUFITUS.id())
            && (in_array_object_objects(
                cx,
                Obj::from(item.get_catalog_id(cx)?),
                &[
                    Obj::from(ItemId::STONE_PLAQUE.id()),
                    Obj::from(ItemId::CRUMPLED_SCROLL.id()),
                    Obj::from(ItemId::TATTERED_SCROLL.id()),
                    Obj::from(ItemId::ZADIMUS_CORPSE.id()),
                    Obj::from(ItemId::BONE_KEY.id()),
                    Obj::from(ItemId::BONE_SHARD.id()),
                    Obj::from(ItemId::LOCATING_CRYSTAL.id()),
                    Obj::from(ItemId::BERVIRIUS_TOMB_NOTES.id()),
                    Obj::from(ItemId::SWORD_POMMEL.id()),
                    Obj::from(ItemId::RASHILIYA_CORPSE.id()),
                ],
            )?));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (n.get_id(cx)? == NpcId::TRUFITUS.id()) && (item.get_catalog_id(cx)? == ItemId::RASHILIYA_CORPSE.id()) {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    say(cx, Some(player), Some(n), &["Have a look at this."]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hmmm, I'm not sure you will get much use out of this.",
                            "Why not see if you can sell it in Shilo Village.",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                player.message(cx, Some("You show Trufitus the remains..."))?;
                say(cx, Some(player), Some(n), &["Could you have a look at this.."]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["This is truly incredible bwana...", "so these are the remains of the dread queen Rashiliyia?"],
                )
                .await?;
                say(cx, Some(player), Some(n), &["Yes, I think so."]).await?;
                let menu: i32 =
                    multi(cx, player, Some(n), &["What should I do with them?", "Can you take them off my hands?"])
                        .await?;
                if menu == 0 {
                    self.do_with_them_chat(cx, player, n).await?;
                } else if menu == 1 {
                    self.off_my_hands_chat(cx, player, n).await?;
                }
            } else if (n.get_id(cx)? == NpcId::TRUFITUS.id()) && (item.get_catalog_id(cx)? == ItemId::SWORD_POMMEL.id())
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    say(cx, Some(player), Some(n), &["Have a look at this."]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hmmm, I'm not sure you will get much use out of this.",
                            "Why not see if you can sell it in Shilo Village.",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                player.message(cx, Some("You show Trufitus the sword pommel."))?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "It is a very nice item Bwana.",
                        "It may be just what we need to gain access to Rashiliyias tomb.",
                        "While you were away, I did some research",
                        "Rashiliyia would spare the lives of those who wore bronze necklaces.",
                        "This item may have some significance to Bervirius.",
                        "Perhaps you can craft something from it that can help?",
                        "My guess is that you will need some protection to enter her tomb!",
                    ],
                )
                .await?;
                let option: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["How do I make a bronze necklace?", "What should I put on the necklace?"],
                )
                .await?;
                if option == 0 {
                    self.bronze_necklace_chat(cx, player, n).await?;
                } else if option == 1 {
                    self.put_on_necklace_chat(cx, player, n).await?;
                }
            } else if (n.get_id(cx)? == NpcId::TRUFITUS.id())
                && (item.get_catalog_id(cx)? == ItemId::BERVIRIUS_TOMB_NOTES.id())
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    say(cx, Some(player), Some(n), &["Have a look at this."]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hmmm, I'm not sure you will get much use out of this.",
                            "Why not see if you can sell it in Shilo Village.",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                player.message(cx, Some("You hand the notes over to Trufitus."))?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Hmm, these notes are quite extraordinary Bwana.",
                        "They give location details of Rashiliyias tomb, ",
                        "and some information on how to use the crystal.",
                        "The information is quite specific, North of Ah Za Rhoon!",
                        "That's a great place to start looking!",
                    ],
                )
                .await?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == 6 {
                    player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE, 7)?;
                }
            } else if (n.get_id(cx)? == NpcId::TRUFITUS.id())
                && (item.get_catalog_id(cx)? == ItemId::LOCATING_CRYSTAL.id())
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    say(cx, Some(player), Some(n), &["Have a look at this."]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hmmm, I'm not sure you will get much use out of this.",
                            "Why not see if you can sell it in Shilo Village.",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                player.message(cx, Some("You show Trufitus the Locating Crystal"))?;
                npcsay(cx, Some(player), Some(n), &["This is incredible Bwana,"]).await?;
                say(cx, Some(player), Some(n), &["It is?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Absolutely!",
                        "This will help you to locate the entrance to Rashiliyia's tomb.",
                        "Simply activate it when you think you are near, and it should ",
                        "glow different colours to show how near you are.",
                    ],
                )
                .await?;
            } else if (n.get_id(cx)? == NpcId::TRUFITUS.id()) && (item.get_catalog_id(cx)? == ItemId::BONE_KEY.id()) {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    say(cx, Some(player), Some(n), &["Have a look at this."]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hmmm, I'm not sure you will get much use out of this.",
                            "Why not see if you can sell it in Shilo Village.",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                say(cx, Some(player), Some(n), &["Have a look at this!"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["This is amazing Bwana,the level of detail is incredible.", "Where did you find it?"],
                )
                .await?;
                let menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["I made it from the bone shard that Zadimus gave me.", "Do you know what it opens?"],
                )
                .await?;
                if menu == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["How very inventive Bwana.", "You must have seen the lock to have crafted it so well."],
                    )
                    .await?;
                    self.bone_key_work(cx, player, n).await?;
                } else if menu == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "You must already know what it opens to have carved it",
                            "so pefectly.",
                            "Perhaps in your travels you have come ",
                            "across some unique doors with a unique lock",
                            "I hope this helps with your quest.",
                        ],
                    )
                    .await?;
                }
            } else if (n.get_id(cx)? == NpcId::TRUFITUS.id()) && (item.get_catalog_id(cx)? == ItemId::BONE_SHARD.id()) {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    say(cx, Some(player), Some(n), &["Have a look at this."]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hmmm, I'm not sure you will get much use out of this.",
                            "Why not see if you can sell it in Shilo Village.",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                player.message(cx, Some("You show Trufitus the Bone Shard."))?;
                say(cx, Some(player), Some(n), &["Could you have a look at this please ?"]).await?;
                mes(cx, &["Trufitus looks at the object for a moment."])?;
                delay(cx, 3).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["It looks like a simple shard of bone.", "Why do you think it is significant ?"],
                )
                .await?;
                let menu: i32 =
                    multi(cx, player, Some(n), &["It appeared when I buried Zadimus's Corpse.", "No reason really."])
                        .await?;
                if menu == 0 {
                    self.corpse_buried_chat(cx, player, n).await?;
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["Well why are you showing it to me then?"]).await?;
                    let sub_menu: i32 =
                        multi(cx, player, Some(n), &["It appeared when I buried Zadimus's Corpse.", "I'm not sure."])
                            .await?;
                    if sub_menu == 0 {
                        self.corpse_buried_chat(cx, player, n).await?;
                    } else if sub_menu == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Oh, right.", "Come back and talk with me if you get an idea."],
                        )
                        .await?;
                    }
                }
            } else if (n.get_id(cx)? == NpcId::TRUFITUS.id())
                && (item.get_catalog_id(cx)? == ItemId::CRUMPLED_SCROLL.id())
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    say(cx, Some(player), Some(n), &["Have a look at this."]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hmmm, I'm not sure you will get much use out of this.",
                            "Why not see if you can sell it in Shilo Village.",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                player.message(cx, Some("You hand the crumpled scroll to Trufitus."))?;
                say(cx, Some(player), Some(n), &["Have a look at this, tell me what you think."]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["I am speechless Bwana, this is truly ancient.", "Where did you find it?"],
                )
                .await?;
                say(cx, Some(player), Some(n), &["In an underground building of some sort."]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "You must truly have found the temple of Ah Za Rhoon!",
                        "The scroll gives some interesting details about ",
                        "Rashiliyia, some things I didn't know before.",
                    ],
                )
                .await?;
                player.message(cx, Some("Trufitus gives back the scroll."))?;
                let menu: i32 = multi(cx, player, Some(n), &["Anything that can help?", "Ok, thanks!"]).await?;
                if menu == 0 {
                    npcsay(cx, Some(player), Some(n), &["Hmmm, well just that part about the wards.."]).await?;
                    mes(cx, &["Trufitus seems to drift off in thought."])?;
                    delay(cx, 3).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "It may be possible to make a ward like that?",
                            "But what is the best thing to make it from?",
                        ],
                    )
                    .await?;
                    // having zadimus corpse prolly
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ZADIMUS_CORPSE.id(), Some(false))? {
                        npcsay(cx, Some(player), Some(n), &["Now...what was it that Zadimus said..."]).await?;
                    } else {
                        npcsay(cx, Some(player), Some(n), &["Perhaps you'll get some clues from other items?"]).await?;
                    }
                } else if menu == 1 {
                    npcsay(cx, Some(player), Some(n), &["You're quite welcome Bwana."]).await?;
                }
            } else if (n.get_id(cx)? == NpcId::TRUFITUS.id())
                && (item.get_catalog_id(cx)? == ItemId::TATTERED_SCROLL.id())
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    say(cx, Some(player), Some(n), &["Have a look at this."]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hmmm, I'm not sure you will get much use out of this.",
                            "Why not see if you can sell it in Shilo Village.",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                player.message(cx, Some("You hand the Tattered Scroll to Trufitus"))?;
                say(cx, Some(player), Some(n), &["What do you make of this?"]).await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Truly amazing Bwana, this scroll must be ancient.",
                        "I am unsure if I get any more meaning from it than you though.",
                        "Perhaps Bervirius' tomb is still accessible?",
                    ],
                )
                .await?;
                player.message(cx, Some("Trufitus hands the Tattered scroll back to you."))?;
            } else if (n.get_id(cx)? == NpcId::TRUFITUS.id())
                && (item.get_catalog_id(cx)? == ItemId::ZADIMUS_CORPSE.id())
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    say(cx, Some(player), Some(n), &["Have a look at this."]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hmmm, I'm not sure you will get much use out of this.",
                            "Why not see if you can sell it in Shilo Village.",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                player.message(cx, Some("You show Trufitus the corpse."))?;
                say(cx, Some(player), Some(n), &["What do you make of this?"]).await?;
                npcsay(cx, Some(player), Some(n), &["! GASP !", "That's incredible, where did you find it?"]).await?;
                say(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I found the corpse in a decomposing gallows",
                        "I get a very strange feeling every time I try to bury the body",
                    ],
                )
                .await?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Hmmm, that sounds very strange",
                        "I sense a spirit in torment, you should try to bury the remains.",
                    ],
                )
                .await?;
                let menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["Is there any sacred ground around here?", "Can you dispose of this for me?"],
                )
                .await?;
                if menu == 0 {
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
                } else if menu == 1 {
                    player.message(cx, Some("Trufitus pulls away"))?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "I dare not touch it. I am a spiritual man and",
                            "the spirit of this being may possess me and ",
                            "turn me into a minion of Rashiliyia.",
                        ],
                    )
                    .await?;
                }
            } else if (n.get_id(cx)? == NpcId::TRUFITUS.id()) && (item.get_catalog_id(cx)? == ItemId::STONE_PLAQUE.id())
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    say(cx, Some(player), Some(n), &["Have a look at this."]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Hmmm, I'm not sure you will get much use out of this.",
                            "Why not see if you can sell it in Shilo Village.",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                player.message(cx, Some("You hand over the Stone Plaque to Trufitus."))?;
                say(cx, Some(player), Some(n), &["Can you decipher this please?"]).await?;
                npcsay(cx, Some(player), Some(n), &["This is an ancient artifact!"]).await?;
                player.message(cx, Some("Trufitus looks at the item in awe."))?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "I can certainly try!",
                        "Hmm, incredible, it seems very ancient,",
                        "and mentions something about Zadimus and Ah Za Rhoon.",
                        "It says,'Here lies the traitor Zadimus, let his spirit",
                        "be forever tormented'",
                    ],
                )
                .await?;
                player.message(cx, Some("Trufitus hands the Stone Plaque back"))?;
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &["If you have found anything else that you need help with", "please just let me know."],
                )
                .await?;
            }
            Ok(())
        })
    }
}
