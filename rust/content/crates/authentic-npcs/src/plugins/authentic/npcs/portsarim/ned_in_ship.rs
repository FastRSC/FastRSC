// Translated from fastrsc/content/plugins/authentic/npcs/portsarim/NedInShip.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi;
use fastrsc_content_api::api::plugins::functions::multi_player_npc_bool_strs;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::talk_npc_trigger::TalkNpcTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::authentic::quests::free::dragon_slayer::DragonSlayer;

pub struct NedInShip {
    me: Weak<NedInShip>,
}
impl NedInShip {
    pub fn new(cx: &Cx) -> Result<Rc<NedInShip>> {
        Ok(Rc::new_cyclic(|me| NedInShip { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<NedInShip> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl TalkNpcTrigger for NedInShip {
    fn on_talk_npc<'a>(&'a self, cx: &'a Cx, player: Player, n: Npc) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            //2 cases: ned in portsarim side
            //ned in crandor side
            if player.get_cache(cx)?.has_key(cx, Some("lumb_lady"))?
                && (player.get_cache(cx)?.get_int(cx, "lumb_lady")? == DragonSlayer::CRANDOR)
            {
                let menu: i32 = multi(
                    cx,
                    player,
                    Some(n),
                    &["Is the ship ready to sail back?", "So are you enjoying this exotic island vacation?"],
                )
                .await?;
                if menu == 0 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &["Well when we arrived the ship took a nasty jar from those rocks", "We may be stranded"],
                    )
                    .await?;
                } else if menu == 1 {
                    npcsay(
                        cx,
                        Some(player),
                        Some(n),
                        &[
                            "Well it would have been better if I'd bought my sun lotion",
                            "Oh and the skeletons which won't let me leave the ship",
                            "Probably aren't helping either",
                        ],
                    )
                    .await?;
                }
                return Ok(());
            } else {
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)? == 3)
                    || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DRAGON_SLAYER)? == (-1))
                {
                    npcsay(cx, Some(player), Some(n), &[Some(player.get_text(cx, "NedInShipHelloAgain")?)]).await?;
                    let menu: i32 = multi_player_npc_bool_strs(
                        cx,
                        player,
                        Some(n),
                        false,
                        &["Can you take me back to Crandor again", "How did you get back?"],
                    )
                    .await?;
                    //do not send over
                    if menu == 0 {
                        say(cx, Some(player), Some(n), &["Can you take me back to Crandor again?"]).await?;
                        if player.get_cache(cx)?.has_key(cx, Some("ship_fixed"))? {
                            npcsay(cx, Some(player), Some(n), &["Okie Dokie"]).await?;
                            mes(cx, &["You feel the ship begin to move"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["You are out at sea"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["The ship is sailing"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["The ship is sailing"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["You feel a crunch"])?;
                            delay(cx, 3).await?;
                            player.teleport_i32_i32_bool(cx, 281, 3472, false)?;
                            player.get_cache(cx)?.remove(cx, Some("ship_fixed"))?;
                            npcsay(cx, Some(player), Some(n), &["Aha we've arrived"]).await?;
                            player.get_cache(cx)?.set(cx, "lumb_lady", DragonSlayer::CRANDOR)?;
                        } else {
                            npcsay(
                                cx,
                                Some(player),
                                Some(n),
                                &[
                                    "Well I would, but the last adventure",
                                    "Hasn't left this tub in the best of shapes",
                                    "You'll have to fix it again",
                                ],
                            )
                            .await?;
                        }
                    } else if menu == 1 {
                        say(cx, Some(player), Some(n), &["How did you get back?"]).await?;
                        npcsay(cx, Some(player), Some(n), &["I got towed back by a passing friendly whale"]).await?;
                    }
                    return Ok(());
                } else {
                    npcsay(cx, Some(player), Some(n), &[Some(player.get_text(cx, "NedInShipHelloThere")?)]).await?;
                    let opt: i32 = multi(
                        cx,
                        player,
                        Some(n),
                        &[
                            "So are you going to take me to Crandor Island now then?",
                            "So are you still up to sailing this ship?",
                        ],
                    )
                    .await?;
                    if opt == 0 {
                        npcsay(cx, Some(player), Some(n), &["Ok show me the map and we'll set sail now"]).await?;
                        let mut gave_map: bool = false;
                        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::MAP.id(), Some(false))? {
                            mes(cx, &["You give the map to ned"])?;
                            delay(cx, 3).await?;
                            say(cx, Some(player), Some(n), &["Here it is"]).await?;
                            // The map may be gone by the end of the line, a deliberate deviation (design §2, U182).
                            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MAP.id())?))?
                                == ((-1) as i64)
                            {
                                return Ok(());
                            }
                            gave_map = true;
                        } else if (player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::MAP_PIECE_1.id(),
                            Some(false),
                        )? && player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::MAP_PIECE_2.id(),
                            Some(false),
                        )?) && player.get_carried_items(cx)?.has_catalog_id(
                            cx,
                            ItemId::MAP_PIECE_3.id(),
                            Some(false),
                        )? {
                            mes(cx, &["You give the parts of the map to ned"])?;
                            delay(cx, 3).await?;
                            say(cx, Some(player), Some(n), &["Here it is"]).await?;
                            // The map pieces may be gone by the end of the line, a deliberate deviation (design §2, U182).
                            if ((!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::MAP_PIECE_1.id(),
                                Some(false),
                            )?) || (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::MAP_PIECE_2.id(),
                                Some(false),
                            )?)) || (!player.get_carried_items(cx)?.has_catalog_id(
                                cx,
                                ItemId::MAP_PIECE_3.id(),
                                Some(false),
                            )?) {
                                return Ok(());
                            }
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::MAP_PIECE_1.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::MAP_PIECE_2.id())?))?;
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::MAP_PIECE_3.id())?))?;
                            gave_map = true;
                        }
                        if gave_map {
                            player.message(cx, Some("You feel the ship begin to move"))?;
                            delay(cx, 3).await?;
                            player.message(cx, Some("You are out at sea"))?;
                            delay(cx, 3).await?;
                            player.message(cx, Some("The ship is sailing"))?;
                            delay(cx, 3).await?;
                            player.message(cx, Some("The ship is sailing"))?;
                            delay(cx, 3).await?;
                            player.message(cx, Some("You feel a crunch"))?;
                            delay(cx, 3).await?;
                            player.teleport_i32_i32_bool(cx, 281, 3472, false)?;
                            player.get_cache(cx)?.remove(cx, Some("ship_fixed"))?;
                            npcsay(cx, Some(player), Some(n), &["Aha we've arrived"]).await?;
                            player.get_cache(cx)?.set(cx, "lumb_lady", DragonSlayer::CRANDOR)?;
                            player.update_quest_stage(
                                cx,
                                fastrsc_content_api::api::constants::quests::DRAGON_SLAYER,
                                3,
                            )?;
                            if player.get_cache(cx)?.has_key(cx, Some("dwarven_unlocked"))? {
                                player.get_cache(cx)?.remove(cx, Some("dwarven_unlocked"))?;
                            }
                            if player.get_cache(cx)?.has_key(cx, Some("melzar_unlocked"))? {
                                player.get_cache(cx)?.remove(cx, Some("melzar_unlocked"))?;
                            }
                        }
                    } else if opt == 1 {
                        npcsay(
                            cx,
                            Some(player),
                            Some(n),
                            &[
                                "Well I am a tad rusty",
                                "I'm sure it'll all come back to me, once I get into action",
                                "I hope...",
                            ],
                        )
                        .await?;
                    }
                }
            }
            Ok(())
        })
    }
    fn block_talk_npc(&self, cx: &Cx, player: Player, n: Npc) -> Result<bool> {
        return Ok(n.get_id(cx)? == NpcId::NED_BOAT.id());
    }
}
