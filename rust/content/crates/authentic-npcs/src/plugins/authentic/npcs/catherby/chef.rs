// Translated from fastrsc/content/plugins/authentic/npcs/catherby/Chef.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::external::gauntlets::Gauntlets;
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
use fastrsc_content_common::plugins::authentic::quests::members::family_crest::FamilyCrest;

pub struct Chef {
    me: Weak<Chef>,
}
impl Chef {
    pub fn new(cx: &Cx) -> Result<Rc<Chef>> {
        Ok(Rc::new_cyclic(|me| Chef { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Chef> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn initial_dialogue(&self, cx: &Cx, player: Player, n: Npc, mut option: i32) -> Result<()> {
        if option == 0 {
            say(cx, Some(player), Some(n), &["Are you Caleb Fitzharmon?"]).await?;
            npcsay(cx, Some(player), Some(n), &["I am he, and who might you be?"]).await?;
            say(
                cx,
                Some(player),
                Some(n),
                &["I have been sent by your father", "He wants me to retrieve the Fitzharmon family crest"],
            )
            .await?;
            npcsay(cx, Some(player), Some(n), &["Ah, yes hmm well I do have a bit of it yes"]).await?;
            option =
                multi(cx, player, Some(n), &["Err what happened to the rest of crest?", "So can I have your bit?"])
                    .await?;
            if option == 0 {
                npcsay(
                    cx,
                    Some(player),
                    Some(n),
                    &[
                        "Well we had a bit of a fight over it",
                        "We all wanted to be the heir of our fathers lands",
                        "we each ended up with a piece of the crest",
                        "none of us wanted to give their piece of the crest up to any of the others",
                        "And none of us wanted to face our father",
                        "coming home without a complete crest",
                    ],
                )
                .await?;
                say(cx, Some(player), Some(n), &["So can I have your bit?"]).await?;
                self.have_your_bit(cx, player, n).await?;
            } else if option == 1 {
                self.have_your_bit(cx, player, n).await?;
            }
        } else if option == 1 {
            say(cx, Some(player), Some(n), &["Nothing I will be on my way"]).await?;
        } else if option == 2 {
            say(cx, Some(player), Some(n), &["I see you are a chef", "Will you cook me anything?"]).await?;
            npcsay(
                cx,
                Some(player),
                Some(n),
                &[
                    "I would, but I am very busy",
                    "Trying to prepare my special fish salad",
                    "Which I hope will significantly increase my renown as a master chef",
                ],
            )
            .await?;
        }
        Ok(())
    }
    pub async fn have_your_bit(&self, cx: &Cx, player: Player, n: Npc) -> Result<()> {
        npcsay(cx, Some(player), Some(n), &["Well I am the oldest son, by rights it is mine"]).await?;
        say(cx, Some(player), Some(n), &["It's not a lot of use to you without the rest of it though"]).await?;
        npcsay(
            cx,
            Some(player),
            Some(n),
            &[
                "Well true",
                "So I'll tell you what I'll do",
                "I am struggling to complete my seafood salad",
                "I don't seem to be able to get hold of the ingredients I need",
                "Help me and I'll help you",
            ],
        )
        .await?;
        say(cx, Some(player), Some(n), &["What are you missing exactly?"]).await?;
        npcsay(cx, Some(player), Some(n), &["I need cooked swordfish,bass,tuna,salmon and shrimp"]).await?;
        let menu: i32 =
            multi(cx, player, Some(n), &["Ok I will get those", "Why don't you just give me the crest?"]).await?;
        if menu == 0 {
            player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST, 2)?;
        } else if menu == 1 {
            npcsay(cx, Some(player), Some(n), &["No I don't want to just give it away"]).await?;
        }
        Ok(())
    }
}
impl TalkNpcTrigger for Chef {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? {
                -1 => {
                    if player.get_cache(cx)?.has_key(cx, Some("famcrest_gauntlets"))?
                        && (player.get_cache(cx)?.get_int(cx, "famcrest_gauntlets")? != Gauntlets::STEEL.id())
                    {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["I hear you have bought the completed crest to my father", "Impressive work I must say"],
                        )
                        .await?;
                        return Ok(());
                    }
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["I hear you have brought the completed crest to my father", "Impressive work I must say"],
                    )
                    .await?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::STEEL_GAUNTLETS.id(), Some(false))?
                        && (FamilyCrest::get_gauntlet_enchantment(cx, player)? == Gauntlets::STEEL.id())
                    {
                        say(cx, Some(player), Some(n), &["My Father says you can improve these gauntlets for me"])
                            .await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Yes that is true",
                                "I can change them to gauntlets of cooking",
                                "Wearing them means you will burn your lobsters, swordish and shark less",
                            ],
                        )
                        .await?;
                        let menu: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["Yes please do that for me", "I'll see what your brothers have to offer first"],
                        )
                        .await?;
                        if menu == 0 {
                            mes(cx, &["Caleb holds the gauntlets and closes his eyes"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["Caleb concentrates"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["Caleb hands the gauntlets to you"])?;
                            delay(cx, 3).await?;
                            let mut item_to_remove: Option<Item> =
                                player.get_carried_items(cx)?.get_equipment(cx)?.get(
                                    cx,
                                    player
                                        .get_carried_items(cx)?
                                        .get_equipment(cx)?
                                        .search_equipment_for_item(cx, ItemId::STEEL_GAUNTLETS.id())?,
                                )?;
                            if item_to_remove.is_none() {
                                item_to_remove = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                                    cx,
                                    player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                                        cx,
                                        ItemId::STEEL_GAUNTLETS.id(),
                                        Some(false),
                                    )?,
                                )?;
                            }
                            if item_to_remove.is_none() {
                                return Ok(());
                            }
                            // A worn pair is not found while another pair is in the pack, a deliberate deviation (design §2, U179).
                            if player.get_carried_items(cx)?.remove(cx, item_to_remove)? == ((-1) as i64) {
                                return Ok(());
                            }
                            let _ = player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .add(cx, Some(Item::new(cx, ItemId::GAUNTLETS_OF_COOKING.id())?))?;
                            player.get_cache(cx)?.set(cx, "famcrest_gauntlets", Gauntlets::COOKING.id())?;
                        } else if menu == 1 {
                            npcsay(cx, Some(player), Some(n), &["Ok suit yourself"]).await?;
                        }
                    }
                    return Ok(());
                }
                0 | 1 => {
                    npcsay(cx, Some(player), Some(n), &["Who are you? What are you after?"]).await?;
                    let mut menu_ops: Arr<Option<String>> = arr![
                        Some("Are you Caleb Fitzharmon?".to_string()),
                        Some("Nothing, I will be on my way".to_string()),
                        Some("I see you are a chef, will you cook me anything?".to_string()),
                    ];
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST)? == 0 {
                        menu_ops = arr![
                            Some("Nothing, I will be on my way".to_string()),
                            Some("I see you are a chef, will you cook me anything?".to_string()),
                        ];
                        let choice: i32 =
                            multi_player_npc_bool_strs(cx, player, Some(n), false, &menu_ops.to_vec()).await?;
                        if choice >= 0 {
                            self.initial_dialogue(cx, player, n, choice + 1).await?;
                        }
                    } else {
                        let choice: i32 =
                            multi_player_npc_bool_strs(cx, player, Some(n), false, &menu_ops.to_vec()).await?;
                        self.initial_dialogue(cx, player, n, choice).await?;
                    }
                }
                2 => {
                    npcsay(cx, Some(player), Some(n), &["How is the fish collecting going?"]).await?;
                    if ((((!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SWORDFISH.id(), Some(false))?)
                        || (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::BASS.id(), Some(false))?))
                        || (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TUNA.id(), Some(false))?))
                        || (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SALMON.id(), Some(false))?))
                        || (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::SHRIMP.id(), Some(false))?)
                    {
                        say(cx, Some(player), Some(n), &["I haven't got all the fish yet"]).await?;
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Remember I want cooked swordfish, bass, tuna, salmon and shrimp"],
                        )
                        .await?;
                    } else {
                        say(cx, Some(player), Some(n), &["Yes i have all of that now"]).await?;
                        mes(cx, &["You give all of the fish to Caleb"])?;
                        delay(cx, 3).await?;
                        // The fish may be gone by the end of the wait, a deliberate deviation (design §2, U179).
                        if ((((!ifheld(cx, player, ItemId::SWORDFISH.id(), 1)?)
                            || (!ifheld(cx, player, ItemId::BASS.id(), 1)?))
                            || (!ifheld(cx, player, ItemId::TUNA.id(), 1)?))
                            || (!ifheld(cx, player, ItemId::SALMON.id(), 1)?))
                            || (!ifheld(cx, player, ItemId::SHRIMP.id(), 1)?)
                        {
                            return Ok(());
                        }
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SWORDFISH.id())?))?;
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BASS.id())?))?;
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::TUNA.id())?))?;
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SALMON.id())?))?;
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SHRIMP.id())?))?;
                        player.message(cx, Some("Caleb gives you his piece of the crest"))?;
                        give(cx, Some(player), ItemId::CREST_FRAGMENT_ONE.id(), 1)?;
                        player.get_cache(cx)?.store(cx, Some("skipped_menu"), true)?;
                        player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::FAMILY_CREST, 3)?;
                        let m: i32 =
                            multi(cx, player, Some(n), &["Err what happened to the rest of it?", "Thankyou very much"])
                                .await?;
                        if m == 0 {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well we had a bit of a fight over it",
                                    "We all wanted to be the heir of our fathers lands",
                                    "we each ended up with a piece of the crest",
                                    "none of us wanted to give their piece of the crest up to any of the others",
                                    "And none of us wanted to face our father",
                                    "coming home without a complete crest",
                                ],
                            )
                            .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["So do you know where I could find any of your brothers?"],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well we haven't really kept in touch",
                                    "What with all falling out over the crest",
                                    "I did hear from my brother Avan about a year ago though",
                                    "He said he was a living in a town in the desert",
                                    "Ask around the desert and you may find him",
                                    "My brother has very expensive tastes",
                                    "He may not give up the crest easily",
                                ],
                            )
                            .await?;
                            player.get_cache(cx)?.remove(cx, Some("skipped_menu"))?;
                        }
                    }
                    return Ok(());
                }
                3 => {
                    if player.get_cache(cx)?.has_key(cx, Some("skipped_menu"))? {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["Hello again, I'm just putting the finishing touches to my salad"],
                        )
                        .await?;
                        let menu: i32 = multi_player_npc_bool_strs(
                            cx,
                            player,
                            Some(n),
                            false,
                            &["Err what happened to the rest of the crest?", "Good luck with that then"],
                        )
                        .await?;
                        //do not send over
                        if menu == 0 {
                            say(cx, Some(player), Some(n), &["Err what happened to the rest of the crest?"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well we had a bit of a fight over it",
                                    "We all wanted to be the heir of our fathers lands",
                                    "we each ended up with a piece of the crest",
                                    "none of us wanted to give their piece of the crest up to any of the others",
                                    "And none of us wanted to face our father",
                                    "coming home without a complete crest",
                                ],
                            )
                            .await?;
                            say(
                                cx,
                                Some(player),
                                Some(n),
                                &["So do you know where I could find any of your brothers?"],
                            )
                            .await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well we haven't really kept in touch",
                                    "What with all falling out over the crest",
                                    "I did hear from my brother Avan about a year ago though",
                                    "He said he was a living in a town in the desert",
                                    "Ask around the desert and you may find him",
                                    "My brother has very expensive tastes",
                                    "He may not give up the crest easily",
                                ],
                            )
                            .await?;
                            player.get_cache(cx)?.remove(cx, Some("skipped_menu"))?;
                        } else if menu == 1 {
                            say(cx, Some(player), Some(n), &["Good look with that then"]).await?;
                        }
                        return Ok(());
                    }
                    say(cx, Some(player), Some(n), &["Where did you say I could find Avan?"]).await?;
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "He said he was a living in a town in the desert",
                            "Ask around the desert and you may find him",
                        ],
                    )
                    .await?;
                    return Ok(());
                }
                4 | 5 | 6 | 7 | 8 => {
                    npcsay(cx, Some(player), Some(n), &["How are you doing getting the rest of the crest?"]).await?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::FAMILY_CREST.id(), Some(false))? {
                        say(cx, Some(player), Some(n), &["I have found it"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Well done, take it to my father"]).await?;
                    } else if !player.get_carried_items(cx)?.has_catalog_id(
                        cx,
                        ItemId::CREST_FRAGMENT_ONE.id(),
                        Some(false),
                    )? {
                        let menu: i32 = multi(
                            cx,
                            player,
                            Some(n),
                            &["I am still working on it", "I have lost the piece you gave me"],
                        )
                        .await?;
                        if menu == 0 {
                            npcsay(cx, Some(player), Some(n), &["Well good luck in your quest"]).await?;
                        } else if menu == 1 {
                            npcsay(cx, Some(player), Some(n), &["Ah well here is another one"]).await?;
                            give(cx, Some(player), ItemId::CREST_FRAGMENT_ONE.id(), 1)?;
                        }
                    } else {
                        say(cx, Some(player), Some(n), &["I am still working on it"]).await?;
                        npcsay(cx, Some(player), Some(n), &["Well good luck in your quest"]).await?;
                    }
                    return Ok(());
                }
                _ => {}
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::CHEF.id());
    }
}
