// Translated from fastrsc/content/plugins/authentic/quests/members/digsite/DigsiteWinch.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::npc_id::NpcId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::npc::npc::Npc;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addnpc;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::ifnearvisnpc;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::npcsay;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::message_type::MessageType;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct DigsiteWinch {
    me: Weak<DigsiteWinch>,
}
impl DigsiteWinch {
    pub const WINCH: &'static [i32] = &[1095, 1053];
    pub fn new(cx: &Cx) -> Result<Rc<DigsiteWinch>> {
        Ok(Rc::new_cyclic(|me| DigsiteWinch { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DigsiteWinch> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn handle_cant_use_winch(&self, cx: &Cx, player: Player, obj: GameObject) -> Result<()> {
        let mut workman_was_spawned: bool = false;
        let mut workman: Option<Npc> = ifnearvisnpc(cx, Some(player), NpcId::WORKMAN.id(), 5)?;
        if workman.is_none() {
            workman =
                addnpc(cx, player.get_world(cx)?, NpcId::WORKMAN.id(), player.get_x(cx)?, player.get_y(cx)?, 60000)?;
            workman_was_spawned = true;
        } else {
            workman_was_spawned = false;
            nn(&workman)?.reset_path(cx)?;
            nn(&workman)?.teleport(cx, player.get_x(cx)?, player.get_y(cx)?)?;
        }
        npcsay(cx, Some(player), workman, &["Sorry, this area is private"]).await?;
        nn(&workman)?.teleport(
            cx,
            player.get_x(cx)? + (if obj.get_id(cx)? == Arr::of(DigsiteWinch::WINCH).get(0)? { 1 } else { -1 }),
            player.get_y(cx)?,
        )?;
        npcsay(
            cx,
            Some(player),
            workman,
            &[
                "The only way you'll get to use these",
                "Is by impressing the expert",
                "Up at the centre",
                "Find something worthwhile...",
                "And he might let you use the winches",
                "Until then, get lost !",
            ],
        )
        .await?;
        if workman_was_spawned {
            nn(&workman)?.remove(cx)?;
        }
        Ok(())
    }
}
impl OpLocTrigger for DigsiteWinch {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteWinch::WINCH)))?);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteWinch::WINCH)))? {
                match player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)? {
                    -1 => {
                        player.player_server_message(
                            cx,
                            MessageType::QUEST,
                            Some("You find yourself in a cavern..."),
                        )?;
                        player.teleport(cx, 19, 3385)?;
                    }
                    0 | 1 | 2 | 3 | 4 | 5 | 6 => {
                        if obj.get_id(cx)? == Arr::of(DigsiteWinch::WINCH).get(0)? {
                            if !player.get_cache(cx)?.has_key(cx, Some("digsite_winshaft"))? {
                                self.handle_cant_use_winch(cx, player, obj).await?;
                            } else if !player.get_cache(cx)?.has_key(cx, Some("winch_rope_1"))? {
                                player.player_server_message(cx, MessageType::QUEST, Some("You operate the winch"))?;
                                player.message(cx, Some("The bucket descends, but does not reach the bottom"))?;
                                say(
                                    cx,
                                    Some(player),
                                    None,
                                    &[
                                        "Hey I think I could fit down here...",
                                        "I need something to help me get all the way down",
                                    ],
                                )
                                .await?;
                            } else {
                                if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 10 {
                                    player.message(cx, Some("You need an agility level of 10 to do this"))?;
                                    return Ok(());
                                }
                                mes(cx, &["You try to climb down the rope"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["You lower yourself into the shaft"])?;
                                delay(cx, 3).await?;
                                player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 20, true)?;
                                player.teleport(cx, 26, 3346)?;
                                player.player_server_message(
                                    cx,
                                    MessageType::QUEST,
                                    Some("You find yourself in a cavern..."),
                                )?;
                            }
                        } else if obj.get_id(cx)? == Arr::of(DigsiteWinch::WINCH).get(1)? {
                            if !player.get_cache(cx)?.has_key(cx, Some("digsite_winshaft"))? {
                                self.handle_cant_use_winch(cx, player, obj).await?;
                            } else if !player.get_cache(cx)?.has_key(cx, Some("winch_rope_2"))? {
                                player.player_server_message(cx, MessageType::QUEST, Some("You operate the winch"))?;
                                player.message(cx, Some("The bucket descends, but does not reach the bottom"))?;
                                say(
                                    cx,
                                    Some(player),
                                    None,
                                    &[
                                        "Hey I think I could fit down here...",
                                        "I need something to help me get all the way down",
                                    ],
                                )
                                .await?;
                            } else {
                                if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 10 {
                                    player.message(cx, Some("You need an agility level of 10 to do this"))?;
                                    return Ok(());
                                }
                                mes(cx, &["You try to climb down the rope"])?;
                                delay(cx, 3).await?;
                                mes(cx, &["You lower yourself into the shaft"])?;
                                delay(cx, 3).await?;
                                player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 20, true)?;
                                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DIGSITE)?
                                    >= 6
                                {
                                    player.teleport(cx, 19, 3385)?;
                                } else {
                                    player.teleport(cx, 19, 3337)?;
                                }
                                player.player_server_message(
                                    cx,
                                    MessageType::QUEST,
                                    Some("You find yourself in a cavern..."),
                                )?;
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for DigsiteWinch {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteWinch::WINCH)))?
            && (item.get_catalog_id(cx)? == ItemId::ROPE.id()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array(cx, obj.get_id(cx)?, Some(Arr::of(DigsiteWinch::WINCH)))?
                && (item.get_catalog_id(cx)? == ItemId::ROPE.id())
            {
                if obj.get_id(cx)? == Arr::of(DigsiteWinch::WINCH).get(0)? {
                    if player.get_cache(cx)?.has_key(cx, Some("digsite_winshaft"))? {
                        if !player.get_cache(cx)?.has_key(cx, Some("winch_rope_1"))? {
                            player.message(cx, Some("You tie the rope to the bucket"))?;
                            player.get_cache(cx)?.store(cx, Some("winch_rope_1"), true)?;
                            // The trigger's item is still carried at the plugin's first run (design §2, U178).
                            let _ =
                                player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ROPE.id())?))?;
                        } else {
                            player.message(cx, Some("There is already a rope tied to this bucket"))?;
                        }
                    } else {
                        say(cx, Some(player), None, &["Err... I have no idea why I am doing this !"]).await?;
                    }
                } else if obj.get_id(cx)? == Arr::of(DigsiteWinch::WINCH).get(1)? {
                    if player.get_cache(cx)?.has_key(cx, Some("digsite_winshaft"))? {
                        if !player.get_cache(cx)?.has_key(cx, Some("winch_rope_2"))? {
                            player.message(cx, Some("You tie the rope to the bucket"))?;
                            player.get_cache(cx)?.store(cx, Some("winch_rope_2"), true)?;
                            // The trigger's item is still carried at the plugin's first run (design §2, U178).
                            let _ =
                                player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ROPE.id())?))?;
                        } else {
                            player.message(cx, Some("There is already a rope tied to this bucket"))?;
                        }
                    } else {
                        say(cx, Some(player), None, &["Err... I have no idea why I am doing this !"]).await?;
                    }
                }
            }
            Ok(())
        })
    }
}
