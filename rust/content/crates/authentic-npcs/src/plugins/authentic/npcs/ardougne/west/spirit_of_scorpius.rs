// Translated from fastrsc/content/plugins/authentic/npcs/ardougne/west/SpiritOfScorpius.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct SpiritOfScorpius {
    me: Weak<SpiritOfScorpius>,
    pub grave_of_scorpius: Field<i32>,
}
impl SpiritOfScorpius {
    pub fn new(cx: &Cx) -> Result<Rc<SpiritOfScorpius>> {
        #[allow(unused_mut)]
        let mut this_grave_of_scorpius: i32 = 941;
        Ok(Rc::new_cyclic(|me| SpiritOfScorpius {
            me: me.clone(),
            grave_of_scorpius: Field::new(this_grave_of_scorpius),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SpiritOfScorpius> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for SpiritOfScorpius {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == self.grave_of_scorpius.get());
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == self.grave_of_scorpius.get() {
                player.message(cx, Some("Here lies Scorpius:"))?;
                player.message(cx, Some("Only those who have seen beyond the stars"))?;
                player.message(cx, Some("may seek his counsel"))?;
            }
            Ok(())
        })
    }
}
impl TalkNpcTrigger for SpiritOfScorpius {
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok((n.get_id(cx)? == NpcId::SPIRIT_OF_SCORPIUS.id()) || (n.get_id(cx)? == NpcId::GHOST_SCORPIUS.id()));
    }
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if n.get_id(cx)? == NpcId::SPIRIT_OF_SCORPIUS.id() {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::OBSERVATORY_QUEST)? != (-1) {
                    npcsay(cx, Some(player), Some(n), &["How dare you disturb me!"]).await?;
                } else {
                    if player.get_cache(cx)?.has_key(cx, Some("scorpius_mould"))? {
                        let mut option: i32 = 0;
                        if nn(&config(cx)?)?.want_custom_quests(cx)? {
                            option = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &[
                                    "I have come to seek a blessing",
                                    "I need another unholy symbol mould",
                                    "I have come to kill you",
                                    "About mould drops",
                                ],
                            )
                            .await?;
                        //do not send over
                        } else {
                            option = multi_player_npc_bool_strs(
                                cx,
                                player,
                                Some(n),
                                false,
                                &[
                                    "I have come to seek a blessing",
                                    "I need another unholy symbol mould",
                                    "I have come to kill you",
                                ],
                            )
                            .await?;
                            //do not send over
                        }
                        if option == 0 {
                            say(cx, Some(player), Some(n), &["I have come to seek a blessing"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::UNHOLY_SYMBOL_OF_ZAMORAK.id(),
                                Some(false),
                            )? {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "I see you have the unholy symbol of our Lord",
                                        "It is blessed with the Lord Zamorak's power",
                                        "Come to me when your faith weakens",
                                    ],
                                )
                                .await?;
                            } else if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::UNBLESSED_UNHOLY_SYMBOL_OF_ZAMORAK.id(),
                                Some(false),
                            )? {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["I see you have the unholy symbol of our Lord", "I will bless it for you"],
                                )
                                .await?;
                                player.message(cx, Some("The ghost mutters in a strange voice"))?;
                                // The symbol may be gone by the end of the ghost's line, a deliberate deviation (design §2, U179).
                                if player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::UNBLESSED_UNHOLY_SYMBOL_OF_ZAMORAK.id())?))?
                                    == ((-1) as i64)
                                {
                                    return Ok(());
                                }
                                let _ = player
                                    .get_carried_items(cx)?
                                    .get_inventory(cx)?
                                    .add(cx, Some(Item::new(cx, ItemId::UNHOLY_SYMBOL_OF_ZAMORAK.id())?))?;
                                mes(cx, &["The unholy symbol throbs with power"])?;
                                delay(cx, 3).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["The symbol of our lord has been blessed with power!", "My master calls..."],
                                )
                                .await?;
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["No blessings will be given to those", "Who have no symbol of our Lord's love!"],
                                )
                                .await?;
                            }
                        } else if option == 1 {
                            say(cx, Some(player), Some(n), &["I need another mould for the unholy symbol"]).await?;
                            if player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::UNHOLY_SYMBOL_MOULD.id(),
                                Some(false),
                            )? {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &["One you already have, another is not needed", "Leave me be!"],
                                )
                                .await?;
                            } else {
                                npcsay(
                                    cx,
                                    Some(player),
                                    Some(n),
                                    &[
                                        "To lose an object is easy to replace",
                                        "To lose the affections of our lord is impossible to forgive...",
                                    ],
                                )
                                .await?;
                                player.message(cx, Some("The ghost hands you another mould"))?;
                                give(cx, Some(player), ItemId::UNHOLY_SYMBOL_MOULD.id(), 1)?;
                            }
                        } else if option == 2 {
                            say(cx, Some(player), Some(n), &["I have come to kill you"]).await?;
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &["The might of mortals to me is as the dust is to the sea!"],
                            )
                            .await?;
                        } else if option == 3 {
                            say(cx, Some(player), Some(n), &["About mould drops"]).await?;
                            if !player.get_cache(cx)?.has_key(cx, Some("want_unholy_symbol_drops"))? {
                                player.get_cache(cx)?.store(cx, Some("want_unholy_symbol_drops"), true)?;
                            }
                            let want_drops: bool =
                                player.get_cache(cx)?.get_boolean(cx, Some("want_unholy_symbol_drops"))?;
                            let words: String = if want_drops { "are".to_string() } else { "are not".to_string() };
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    Some(format!("I see you {} seeking the unholy symbol.", words)),
                                    Some("Do you wish to change your mind?".to_string()),
                                ],
                            )
                            .await?;
                            let option2: i32 = multi(cx, player, Some(n), &["Yes", "No"]).await?;
                            if option2 == 0 {
                                player.get_cache(cx)?.store(cx, Some("want_unholy_symbol_drops"), !want_drops)?;
                                npcsay(cx, Some(player), Some(n), &["Very well"]).await?;
                            } else {
                                npcsay(cx, Some(player), Some(n), &["How dare you disturb me!"]).await?;
                            }
                        }
                        return Ok(());
                    }
                    let menu: i32 =
                        multi(cx, player, Some(n), &["I seek your wisdom", "I have come to kill you"]).await?;
                    if menu == 0 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Indeed, I feel you have beheld the far places in the heavens",
                                "My Lord instructs me to help you",
                                "Here is a mould to make a token for our Lord",
                                "A mould for the unholy symbol of Zamorak",
                            ],
                        )
                        .await?;
                        player.message(cx, Some("The ghost gives you a casting mould"))?;
                        give(cx, Some(player), ItemId::UNHOLY_SYMBOL_MOULD.id(), 1)?;
                        if !player.get_cache(cx)?.has_key(cx, Some("scorpius_mould"))? {
                            player.get_cache(cx)?.store(cx, Some("scorpius_mould"), true)?;
                        }
                    } else if menu == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &["The might of mortals to me is as the dust is to the sea!"],
                        )
                        .await?;
                    }
                }
            } else if n.get_id(cx)? == NpcId::GHOST_SCORPIUS.id() {
                npcsay(cx, Some(player), Some(n), &["We are waiting for you"]).await?;
                n.start_combat(cx, Some(player.into()))?;
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for SpiritOfScorpius {
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::CROWN_OF_THE_OCCULT.id() {
                if !player.get_cache(cx)?.has_key(cx, Some("occultcrown"))? {
                    npcsay(
                        cx,
                        Some(player),
                        Some(npc),
                        &[
                            "I see you have an uncharged crown",
                            "Capable of cremating bones to the underground",
                            "I will charge it for you",
                        ],
                    )
                    .await?;
                    player.get_cache(cx)?.set(cx, "occultcrown", 0)?;
                } else {
                    npcsay(cx, Some(player), Some(npc), &["Your crown already holds charges"]).await?;
                }
            }
            Ok(())
        })
    }
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((npc.get_id(cx)? == NpcId::SPIRIT_OF_SCORPIUS.id())
            && (item.get_catalog_id(cx)? == ItemId::CROWN_OF_THE_OCCULT.id()));
    }
}
