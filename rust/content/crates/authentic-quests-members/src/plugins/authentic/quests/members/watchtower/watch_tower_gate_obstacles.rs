// Translated from fastrsc/content/plugins/authentic/quests/members/watchtower/WatchTowerGateObstacles.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::lowestnearvisnpc;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_npc_trigger::UseNpcTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct WatchTowerGateObstacles {
    me: Weak<WatchTowerGateObstacles>,
}
impl WatchTowerGateObstacles {
    pub const NORTH_WEST_GATE: i32 = 989;
    pub const EAST_SOUTH_GATE: i32 = 988;
    pub const OGRE_ELCLAVE_GATE: i32 = 1068;
    pub fn new(cx: &Cx) -> Result<Rc<WatchTowerGateObstacles>> {
        Ok(Rc::new_cyclic(|me| WatchTowerGateObstacles { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WatchTowerGateObstacles> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn relic_check_guard(&self, cx: &Cx, player: Player, ogre_guard: Option<Npc>) -> Result<()> {
        npcsay(cx, Some(player), ogre_guard, &["Well, what proof of friendship did you bring ?"]).await?;
        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::OGRE_RELIC.id(), Some(false))? {
            say(cx, Some(player), ogre_guard, &["I have a relic from a chieftan"]).await?;
            npcsay(
                cx,
                Some(player),
                ogre_guard,
                &["It's got the statue of Dalgroth", "Welcome to Gu'Tanoth", "Friend of the ogres"],
            )
            .await?;
            player.message(cx, Some("The ogre guard lets you pass"))?;
            player.teleport(cx, 667, 773)?;
            player.get_cache(cx)?.remove(cx, Some("get_ogre_companionship"))?;
            player.get_cache(cx)?.store(cx, Some("has_ogre_companionship"), true)?;
        } else {
            say(cx, Some(player), ogre_guard, &["I don't have anything"]).await?;
            npcsay(
                cx,
                Some(player),
                ogre_guard,
                &["Why have you returned with no proof of companionship ?", "Back to whence you came!"],
            )
            .await?;
            player.player_server_message(cx, MessageType::QUEST, Some("The guard pushes you back down the hill"))?;
            player.teleport(cx, 635, 774)?;
        }
        Ok(())
    }
    pub async fn gold_check_guard(&self, cx: &Cx, player: Player, ogre_guard: Option<Npc>) -> Result<()> {
        npcsay(cx, Some(player), ogre_guard, &["Creature, did you bring me the gold ?"]).await?;
        if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::GOLD_BAR.id(), Some(false))? {
            say(cx, Some(player), ogre_guard, &["Here it is"]).await?;
            // The gold bar may be gone by the end of the line, a deliberate deviation (design §2, U182).
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GOLD_BAR.id())?))? == ((-1) as i64) {
                return Ok(());
            }
            npcsay(cx, Some(player), ogre_guard, &["It's brought it!", "On your way"]).await?;
            player.get_cache(cx)?.remove(cx, Some("get_gold_ogre"))?;
            player.get_cache(cx)?.store(cx, Some("has_gold_ogre"), true)?;
            player.teleport(cx, 630, 795)?;
            player.message(cx, Some("The ogre guard lets you pass"))?;
        } else {
            say(cx, Some(player), ogre_guard, &["No I don't have it"]).await?;
            npcsay(cx, Some(player), ogre_guard, &["No gold, no passage", "get out of this city!"]).await?;
            player.player_server_message(cx, MessageType::QUEST, Some("The guard pushes you outside the city"))?;
            player.teleport(cx, 635, 774)?;
        }
        Ok(())
    }
}
impl OpLocTrigger for WatchTowerGateObstacles {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(((obj.get_id(cx)? == WatchTowerGateObstacles::NORTH_WEST_GATE)
            || (obj.get_id(cx)? == WatchTowerGateObstacles::EAST_SOUTH_GATE))
            || (obj.get_id(cx)? == WatchTowerGateObstacles::OGRE_ELCLAVE_GATE));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == WatchTowerGateObstacles::OGRE_ELCLAVE_GATE {
                player.player_server_message(cx, MessageType::QUEST, Some("The gate is locked tight"))?;
                player.message(cx, Some("I'll have to find another way out..."))?;
            } else if obj.get_id(cx)? == WatchTowerGateObstacles::EAST_SOUTH_GATE {
                let ogre_guard: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::OGRE_GUARD_EASTGATE.id(), 5)?;
                if player.get_y(cx)? >= 794 {
                    player.teleport(cx, 630, 792)?;
                } else {
                    if ogre_guard.is_some() {
                        if player.get_cache(cx)?.has_key(cx, Some("has_gold_ogre"))?
                            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                                == (-1))
                        {
                            if ogre_guard.is_some() {
                                npcsay(cx, Some(player), ogre_guard, &["I know you creature, you may pass"]).await?;
                                player.teleport(cx, 630, 795)?;
                            }
                        } else if player.get_cache(cx)?.has_key(cx, Some("get_gold_ogre"))? {
                            if ogre_guard.is_some() {
                                self.gold_check_guard(cx, player, ogre_guard).await?;
                            }
                        } else {
                            if ogre_guard.is_some() {
                                npcsay(cx, Some(player), ogre_guard, &["Halt!", "You cannot pass here"]).await?;
                                say(cx, Some(player), ogre_guard, &["I am a friend to ogres"]).await?;
                                npcsay(
                                    cx,
                                    Some(player),
                                    ogre_guard,
                                    &[
                                        "You will be my friend only with gold",
                                        "Bring me a bar of pure gold and i will let you pass",
                                        "For now - begone!",
                                    ],
                                )
                                .await?;
                                player.get_cache(cx)?.store(cx, Some("get_gold_ogre"), true)?;
                                player.player_server_message(
                                    cx,
                                    MessageType::QUEST,
                                    Some("The guard pushes you outside the city"),
                                )?;
                                player.teleport(cx, 635, 774)?;
                            }
                        }
                    } else {
                        player.message(cx, Some("The Ogre guard is currently busy"))?;
                    }
                }
            } else if obj.get_id(cx)? == WatchTowerGateObstacles::NORTH_WEST_GATE {
                // a deliberate deviation (design §2, U189): Jagex's pick here, the lowest index within 4 tiles, as the
                // recordings show.
                let ogre_guard: Option<Npc> = lowestnearvisnpc(cx, player, NpcId::OGRE_GUARD_WESTGATE.id(), 4)?;
                if player.get_x(cx)? >= 666 {
                    player.teleport(cx, 665, 773)?;
                } else {
                    if ogre_guard.is_some() {
                        if player.get_cache(cx)?.has_key(cx, Some("has_ogre_companionship"))?
                            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                                == (-1))
                        {
                            if ogre_guard.is_some() {
                                npcsay(cx, Some(player), ogre_guard, &["It's the small creature", "You may pass"])
                                    .await?;
                            }
                            player.teleport(cx, 667, 773)?;
                        } else if player.get_cache(cx)?.has_key(cx, Some("get_ogre_companionship"))? {
                            if ogre_guard.is_some() {
                                self.relic_check_guard(cx, player, ogre_guard).await?;
                            }
                        } else {
                            if ogre_guard.is_some() {
                                npcsay(
                                    cx,
                                    Some(player),
                                    ogre_guard,
                                    &[
                                        "Stop creature!",
                                        "Only ogres and their friends allowed in this city",
                                        "Show me a sign of companionship",
                                        "And you may pass...",
                                        "Until then, back to whence you came!",
                                    ],
                                )
                                .await?;
                                player.get_cache(cx)?.store(cx, Some("get_ogre_companionship"), true)?;
                                player.player_server_message(
                                    cx,
                                    MessageType::QUEST,
                                    Some("The guard pushes you back down the hill"),
                                )?;
                                player.teleport(cx, 635, 774)?;
                            }
                        }
                    } else {
                        player.message(cx, Some("The ogre guard is currently busy"))?;
                    }
                }
            }
            Ok(())
        })
    }
}
impl UseNpcTrigger for WatchTowerGateObstacles {
    fn block_use_npc(&self, cx: &Cx, player: Player, npc: Npc, item: Item) -> Result<bool> {
        return Ok((!item.get_noted(cx)?)
            && (((npc.get_id(cx)? == NpcId::OGRE_GUARD_EASTGATE.id())
                && (item.get_catalog_id(cx)? == ItemId::GOLD_BAR.id()))
                || ((npc.get_id(cx)? == NpcId::OGRE_GUARD_WESTGATE.id())
                    && data_conversions::in_array(
                        cx,
                        Some(arr![
                            ItemId::OGRE_RELIC.id(),
                            ItemId::OGRE_RELIC_PART_BASE.id(),
                            ItemId::OGRE_RELIC_PART_BODY.id(),
                            ItemId::OGRE_RELIC_PART_HEAD.id(),
                        ]),
                        item.get_catalog_id(cx)?,
                    )?)));
    }
    fn on_use_npc<'a>(&'a self, cx: &'a Cx, player: Player, npc: Npc, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut ogre_guard: Option<Npc> = None;
            if npc.get_id(cx)? == NpcId::OGRE_GUARD_EASTGATE.id() {
                if item.get_catalog_id(cx)? == ItemId::GOLD_BAR.id() {
                    ogre_guard = ifnearvisnpc(cx, Some(player), NpcId::OGRE_GUARD_WESTGATE.id(), 5)?;
                    if ogre_guard.is_some() {
                        if player.get_cache(cx)?.has_key(cx, Some("has_gold_ogre"))?
                            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                                == (-1))
                        {
                            // not known dialogue - guessed
                            npcsay(cx, Some(player), ogre_guard, &["Yes, yes I've seen it!"]).await?;
                            return Ok(());
                        }
                        self.gold_check_guard(cx, player, ogre_guard).await?;
                    }
                }
            } else if npc.get_id(cx)? == NpcId::OGRE_GUARD_WESTGATE.id() {
                if data_conversions::in_array(
                    cx,
                    Some(arr![
                        ItemId::OGRE_RELIC.id(),
                        ItemId::OGRE_RELIC_PART_BASE.id(),
                        ItemId::OGRE_RELIC_PART_BODY.id(),
                        ItemId::OGRE_RELIC_PART_HEAD.id(),
                    ]),
                    item.get_catalog_id(cx)?,
                )? {
                    ogre_guard = ifnearvisnpc(cx, Some(player), NpcId::OGRE_GUARD_WESTGATE.id(), 5)?;
                    if ogre_guard.is_some() && (item.get_catalog_id(cx)? == ItemId::OGRE_RELIC.id()) {
                        if player.get_cache(cx)?.has_key(cx, Some("has_ogre_companionship"))?
                            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)?
                                == (-1))
                        {
                            npcsay(cx, Some(player), ogre_guard, &["Yes, yes I've seen it!"]).await?;
                            return Ok(());
                        }
                        self.relic_check_guard(cx, player, ogre_guard).await?;
                    } else {
                        npcsay(
                            cx,
                            Some(player),
                            ogre_guard,
                            &[
                                "What's this thing ?",
                                "It looks a bit like our Dalgroth...",
                                "But it's in bits... go away!",
                            ],
                        )
                        .await?;
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("The guard pushes you back down the hill"),
                        )?;
                        player.teleport(cx, 635, 774)?;
                        // OG RSC with this reset the ogre companioship
                        player.get_cache(cx)?.remove(cx, Some("has_ogre_companionship"))?;
                        player.get_cache(cx)?.store(cx, Some("get_ogre_companionship"), true)?;
                    }
                }
            }
            Ok(())
        })
    }
}
