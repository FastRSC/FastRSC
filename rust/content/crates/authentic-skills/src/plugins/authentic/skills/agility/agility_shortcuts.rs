// Translated from fastrsc/content/plugins/authentic/skills/agility/AgilityShortcuts.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::resumable_crossings;
use fastrsc_content_api::api::content::resumable_crossings::Crossing;
use fastrsc_content_api::api::content::resumable_crossings::Resumer;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::get_max_level;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::teleport;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
use fastrsc_content_api::api::util::rsc::formulae;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct AgilityShortcuts {
    me: Weak<AgilityShortcuts>,
}
impl AgilityShortcuts {
    pub const SHORTCUT_FALADOR_HANDHOLD: i32 = 693;
    pub const SHORTCUT_BRIMHAVEN_SWING: i32 = 694;
    pub const SHORTCUT_BRIMHAVEN_BACK_SWING: i32 = 695;
    pub const SHORTCUT_EDGE_DUNGEON_SWING: i32 = 684;
    pub const SHORTCUT_EDGE_DUNGEON_BACK_SWING: i32 = 685;
    pub const SHORTCUT_WEST_COALTRUCKS_LOG: i32 = 681;
    pub const SHORTCUT_EAST_COALTRUCKS_LOG: i32 = 680;
    pub const SHILO_VILLAGE_ROCKS_TO_BRIDGE: i32 = 710;
    pub const SHILO_VILLAGE_BRIDGE_BLOCKADE_JUMP: i32 = 691;
    pub const SHORTCUT_YANILLE_AGILITY_ROPESWING: i32 = 628;
    pub const SHORTCUT_YANILLE_AGILITY_ROPESWING_BACK: i32 = 627;
    pub const SHORTCUT_YANILLE_AGILITY_LEDGE: i32 = 614;
    pub const SHORTCUT_YANILLE_AGILITY_LEDGE_BACK: i32 = 615;
    pub const SHORTCUT_YANILLE_PILE_OF_RUBBLE: i32 = 636;
    pub const SHORTCUT_YANILLE_PILE_OF_RUBBLE_UP: i32 = 633;
    pub const SHORTCUT_YANILLE_PIPE: i32 = 656;
    pub const SHORTCUT_YANILLE_PIPE_BACK: i32 = 657;
    pub const GREW_ISLAND_ROPE_ATTACH: i32 = 662;
    pub const GREW_ISLAND_ROPE_ATTACHED: i32 = 663;
    pub const GREW_ISLAND_SWING_BACK: i32 = 664;
    pub const EAST_KARAMJA_LOG: i32 = 692;
    pub const EAST_KARAMJA_STONES: i32 = 701;
    pub const YANILLE_CLIMBING_ROCKS: i32 = 1029;
    pub const YANILLE_WATCHTOWER_HANDHOLDS: i32 = 658;
    pub const TAVERLY_PIPE: i32 = 1236;
    pub const TAVERLY_PIPE_RETURN: i32 = 1237;
    pub const ENTRANA_RUBBLE: i32 = 1286;
    pub const TAVERLY_STEPPING_STONE: i32 = 1287;
    pub const CATHERBY_STEPPING_STONE: i32 = 1288;
    pub const FALADOR_MEMBERS_EXIT_HANDHOLDS: i32 = 1290;
    pub const KBD_TO_LAVADUNG_STEPPING_STONE: i32 = 1291;
    pub const LAVADUNG_TO_KBD_STEPPING_STONE: i32 = 1292;
    pub const SHILO_TO_NATURE_STEPPING_STONE: i32 = 1295;
    pub fn new(cx: &Cx) -> Result<Rc<AgilityShortcuts>> {
        Ok(Rc::new_cyclic(|me| AgilityShortcuts { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<AgilityShortcuts> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    /// The Shilo Village bridge fence's failed jump from {@code from} (AgilityShortcuts.java:122-139). Each step's waits come
    /// last, and before them the record names the next step; the record is cleared once nothing but a wait is left.
    pub async fn bridge_fall(cx: &Cx, player: Option<Player>, from: i32) -> Result<()> {
        match from {
            0 => {
                nn(&player)?.message(cx, Some("...slip and fall incompetently into the river below!"))?;
                nn(&player)?.teleport(cx, 458, 832)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 1)?;
                say(cx, player, None, &["* Ahhhhhhhhhh! *"]).await?;
                nn(&player)?.damage(cx, (get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 2)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 458, 836)?;
                nn(&player)?.damage(cx, (get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 3)?;
                delay(cx, 2).await?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 4)?;
                say(cx, player, None, &["* Gulp! *"]).await?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 459, 841)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 5)?;
                say(cx, player, None, &["* Gulp! *"]).await?;
                delay(cx, 2).await?;
                nn(&player)?.message(cx, Some("You just manage to drag your pitiful frame onto the river bank."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 6)?;
                say(cx, player, None, &["* Gasp! *"]).await?;
                nn(&player)?.damage(cx, (get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 7)?;
                delay(cx, 2).await?;
                nn(&player)?.message(cx, Some("Though you nearly drowned in the river!"))?;
                resumable_crossings::crossed(cx, player)?;
            }
            1 => {
                nn(&player)?.damage(cx, (get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 2)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 458, 836)?;
                nn(&player)?.damage(cx, (get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 3)?;
                delay(cx, 2).await?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 4)?;
                say(cx, player, None, &["* Gulp! *"]).await?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 459, 841)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 5)?;
                say(cx, player, None, &["* Gulp! *"]).await?;
                delay(cx, 2).await?;
                nn(&player)?.message(cx, Some("You just manage to drag your pitiful frame onto the river bank."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 6)?;
                say(cx, player, None, &["* Gasp! *"]).await?;
                nn(&player)?.damage(cx, (get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 7)?;
                delay(cx, 2).await?;
                nn(&player)?.message(cx, Some("Though you nearly drowned in the river!"))?;
                resumable_crossings::crossed(cx, player)?;
            }
            2 => {
                nn(&player)?.teleport(cx, 458, 836)?;
                nn(&player)?.damage(cx, (get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 3)?;
                delay(cx, 2).await?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 4)?;
                say(cx, player, None, &["* Gulp! *"]).await?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 459, 841)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 5)?;
                say(cx, player, None, &["* Gulp! *"]).await?;
                delay(cx, 2).await?;
                nn(&player)?.message(cx, Some("You just manage to drag your pitiful frame onto the river bank."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 6)?;
                say(cx, player, None, &["* Gasp! *"]).await?;
                nn(&player)?.damage(cx, (get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 7)?;
                delay(cx, 2).await?;
                nn(&player)?.message(cx, Some("Though you nearly drowned in the river!"))?;
                resumable_crossings::crossed(cx, player)?;
            }
            3 => {
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 4)?;
                say(cx, player, None, &["* Gulp! *"]).await?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 459, 841)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 5)?;
                say(cx, player, None, &["* Gulp! *"]).await?;
                delay(cx, 2).await?;
                nn(&player)?.message(cx, Some("You just manage to drag your pitiful frame onto the river bank."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 6)?;
                say(cx, player, None, &["* Gasp! *"]).await?;
                nn(&player)?.damage(cx, (get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 7)?;
                delay(cx, 2).await?;
                nn(&player)?.message(cx, Some("Though you nearly drowned in the river!"))?;
                resumable_crossings::crossed(cx, player)?;
            }
            4 => {
                nn(&player)?.teleport(cx, 459, 841)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 5)?;
                say(cx, player, None, &["* Gulp! *"]).await?;
                delay(cx, 2).await?;
                nn(&player)?.message(cx, Some("You just manage to drag your pitiful frame onto the river bank."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 6)?;
                say(cx, player, None, &["* Gasp! *"]).await?;
                nn(&player)?.damage(cx, (get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 7)?;
                delay(cx, 2).await?;
                nn(&player)?.message(cx, Some("Though you nearly drowned in the river!"))?;
                resumable_crossings::crossed(cx, player)?;
            }
            5 => {
                nn(&player)?.message(cx, Some("You just manage to drag your pitiful frame onto the river bank."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 6)?;
                say(cx, player, None, &["* Gasp! *"]).await?;
                nn(&player)?.damage(cx, (get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 7)?;
                delay(cx, 2).await?;
                nn(&player)?.message(cx, Some("Though you nearly drowned in the river!"))?;
                resumable_crossings::crossed(cx, player)?;
            }
            6 => {
                nn(&player)?.damage(cx, (get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_BRIDGE_FALL, 7)?;
                delay(cx, 2).await?;
                nn(&player)?.message(cx, Some("Though you nearly drowned in the river!"))?;
                resumable_crossings::crossed(cx, player)?;
            }
            7 => {
                nn(&player)?.message(cx, Some("Though you nearly drowned in the river!"))?;
                resumable_crossings::crossed(cx, player)?;
            }
            _ => {
                return Err(Fault::with(Throwable::IllegalArgumentException, format!("step {}", from)));
            }
        }
        Ok(())
    }
    /// The lava stones toward the dungeon past the roll, from {@code from} (AgilityShortcuts.java:689-700), as {@link #bridgeFall}.
    pub async fn lava_to_dungeon(cx: &Cx, player: Option<Player>, from: i32) -> Result<()> {
        match from {
            0 => {
                nn(&player)?.teleport(cx, 278, 3015)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_DUNGEON, 1)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 276, 3015)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_DUNGEON, 2)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 274, 3015)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_DUNGEON, 3)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 272, 3015)?;
                nn(&player)?.face_i32_i32(cx, 272, 3013)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_DUNGEON, 4)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 272, 3012)?;
                nn(&player)?.message(cx, Some("and skillfully cross the lava"))?;
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 160, true)?;
                resumable_crossings::crossed(cx, player)?;
            }
            1 => {
                nn(&player)?.teleport(cx, 276, 3015)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_DUNGEON, 2)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 274, 3015)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_DUNGEON, 3)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 272, 3015)?;
                nn(&player)?.face_i32_i32(cx, 272, 3013)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_DUNGEON, 4)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 272, 3012)?;
                nn(&player)?.message(cx, Some("and skillfully cross the lava"))?;
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 160, true)?;
                resumable_crossings::crossed(cx, player)?;
            }
            2 => {
                nn(&player)?.teleport(cx, 274, 3015)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_DUNGEON, 3)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 272, 3015)?;
                nn(&player)?.face_i32_i32(cx, 272, 3013)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_DUNGEON, 4)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 272, 3012)?;
                nn(&player)?.message(cx, Some("and skillfully cross the lava"))?;
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 160, true)?;
                resumable_crossings::crossed(cx, player)?;
            }
            3 => {
                nn(&player)?.teleport(cx, 272, 3015)?;
                nn(&player)?.face_i32_i32(cx, 272, 3013)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_DUNGEON, 4)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 272, 3012)?;
                nn(&player)?.message(cx, Some("and skillfully cross the lava"))?;
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 160, true)?;
                resumable_crossings::crossed(cx, player)?;
            }
            4 => {
                nn(&player)?.teleport(cx, 272, 3012)?;
                nn(&player)?.message(cx, Some("and skillfully cross the lava"))?;
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 160, true)?;
                resumable_crossings::crossed(cx, player)?;
            }
            _ => {
                return Err(Fault::with(Throwable::IllegalArgumentException, format!("step {}", from)));
            }
        }
        Ok(())
    }
    /// The lava stones toward the King Black Dragon past the roll, from {@code from} (AgilityShortcuts.java:726-738), as {@link #bridgeFall}.
    pub async fn lava_to_king_black_dragon(cx: &Cx, player: Option<Player>, from: i32) -> Result<()> {
        match from {
            0 => {
                nn(&player)?.teleport(cx, 272, 3015)?;
                nn(&player)?.face_i32_i32(cx, 280, 3015)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_KING_BLACK_DRAGON, 1)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 274, 3015)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_KING_BLACK_DRAGON, 2)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 276, 3015)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_KING_BLACK_DRAGON, 3)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 278, 3015)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_KING_BLACK_DRAGON, 4)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 281, 3015)?;
                nn(&player)?.message(cx, Some("and skillfully cross the lava"))?;
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 160, true)?;
                resumable_crossings::crossed(cx, player)?;
            }
            1 => {
                nn(&player)?.teleport(cx, 274, 3015)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_KING_BLACK_DRAGON, 2)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 276, 3015)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_KING_BLACK_DRAGON, 3)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 278, 3015)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_KING_BLACK_DRAGON, 4)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 281, 3015)?;
                nn(&player)?.message(cx, Some("and skillfully cross the lava"))?;
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 160, true)?;
                resumable_crossings::crossed(cx, player)?;
            }
            2 => {
                nn(&player)?.teleport(cx, 276, 3015)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_KING_BLACK_DRAGON, 3)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 278, 3015)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_KING_BLACK_DRAGON, 4)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 281, 3015)?;
                nn(&player)?.message(cx, Some("and skillfully cross the lava"))?;
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 160, true)?;
                resumable_crossings::crossed(cx, player)?;
            }
            3 => {
                nn(&player)?.teleport(cx, 278, 3015)?;
                resumable_crossings::reached(cx, player, Crossing::LAVA_TO_KING_BLACK_DRAGON, 4)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 281, 3015)?;
                nn(&player)?.message(cx, Some("and skillfully cross the lava"))?;
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 160, true)?;
                resumable_crossings::crossed(cx, player)?;
            }
            4 => {
                nn(&player)?.teleport(cx, 281, 3015)?;
                nn(&player)?.message(cx, Some("and skillfully cross the lava"))?;
                nn(&player)?.inc_exp(cx, skill::agility(cx)?.id(cx)?, 160, true)?;
                resumable_crossings::crossed(cx, player)?;
            }
            _ => {
                return Err(Fault::with(Throwable::IllegalArgumentException, format!("step {}", from)));
            }
        }
        Ok(())
    }
    pub fn wearing_skillcape(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::AGILITY_CAPE.id())?);
    }
    pub fn succeed(&self, cx: &Cx, player: Player, req: i32) -> Result<bool> {
        if self.wearing_skillcape(cx, player)? {
            return Ok(true);
        }
        return Ok(formulae::calc_production_successful_legacy(
            cx,
            req,
            get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)?,
            false,
            req + 30,
        )?);
    }
    pub fn succeed_player_i32_i32(&self, cx: &Cx, player: Player, req: i32, lvl_stop_fail: i32) -> Result<bool> {
        if self.wearing_skillcape(cx, player)? {
            return Ok(true);
        }
        return Ok(formulae::calc_production_successful_legacy(
            cx,
            req,
            get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)?,
            true,
            lvl_stop_fail,
        )?);
    }
}
impl Resumer for AgilityShortcuts {
    fn crossings(&self, cx: &Cx) -> Result<Arr<Crossing>> {
        return Ok(arr![Crossing::SHILO_BRIDGE_FALL, Crossing::LAVA_TO_DUNGEON, Crossing::LAVA_TO_KING_BLACK_DRAGON,]);
    }
    /// The bridge fall and the lava crossings run on from a step a save caught them at, a deliberate deviation (design §2, D-resumable-crossings).
    fn resume<'a>(
        &'a self,
        cx: &'a Cx,
        player: Option<Player>,
        crossing: Crossing,
        step: i32,
        place: Point,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            match crossing {
                Crossing::SHILO_BRIDGE_FALL => {
                    AgilityShortcuts::bridge_fall(cx, player, step).await?;
                }
                Crossing::LAVA_TO_DUNGEON => {
                    AgilityShortcuts::lava_to_dungeon(cx, player, step).await?;
                }
                Crossing::LAVA_TO_KING_BLACK_DRAGON => {
                    AgilityShortcuts::lava_to_king_black_dragon(cx, player, step).await?;
                }
                _ => {
                    return Err(Fault::with(Throwable::IllegalArgumentException, crossing.name().to_string()));
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for AgilityShortcuts {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(obj.get_id(cx)?),
            &[
                Obj::from(AgilityShortcuts::SHORTCUT_YANILLE_PIPE),
                Obj::from(AgilityShortcuts::SHORTCUT_YANILLE_PIPE_BACK),
                Obj::from(AgilityShortcuts::SHORTCUT_YANILLE_PILE_OF_RUBBLE),
                Obj::from(AgilityShortcuts::SHORTCUT_YANILLE_PILE_OF_RUBBLE_UP),
                Obj::from(AgilityShortcuts::SHORTCUT_YANILLE_AGILITY_LEDGE),
                Obj::from(AgilityShortcuts::SHORTCUT_YANILLE_AGILITY_LEDGE_BACK),
                Obj::from(AgilityShortcuts::SHORTCUT_FALADOR_HANDHOLD),
                Obj::from(AgilityShortcuts::SHORTCUT_BRIMHAVEN_SWING),
                Obj::from(AgilityShortcuts::SHORTCUT_BRIMHAVEN_BACK_SWING),
                Obj::from(AgilityShortcuts::SHORTCUT_EDGE_DUNGEON_SWING),
                Obj::from(AgilityShortcuts::SHORTCUT_EDGE_DUNGEON_BACK_SWING),
                Obj::from(AgilityShortcuts::SHORTCUT_WEST_COALTRUCKS_LOG),
                Obj::from(AgilityShortcuts::SHORTCUT_EAST_COALTRUCKS_LOG),
                Obj::from(AgilityShortcuts::SHORTCUT_YANILLE_AGILITY_ROPESWING),
                Obj::from(AgilityShortcuts::SHORTCUT_YANILLE_AGILITY_ROPESWING_BACK),
                Obj::from(AgilityShortcuts::GREW_ISLAND_ROPE_ATTACHED),
                Obj::from(AgilityShortcuts::GREW_ISLAND_SWING_BACK),
                Obj::from(AgilityShortcuts::EAST_KARAMJA_LOG),
                Obj::from(AgilityShortcuts::EAST_KARAMJA_STONES),
                Obj::from(AgilityShortcuts::YANILLE_CLIMBING_ROCKS),
                Obj::from(AgilityShortcuts::YANILLE_WATCHTOWER_HANDHOLDS),
                Obj::from(AgilityShortcuts::SHILO_VILLAGE_ROCKS_TO_BRIDGE),
                Obj::from(AgilityShortcuts::SHILO_VILLAGE_BRIDGE_BLOCKADE_JUMP),
                Obj::from(AgilityShortcuts::TAVERLY_PIPE),
                Obj::from(AgilityShortcuts::TAVERLY_PIPE_RETURN),
                Obj::from(AgilityShortcuts::ENTRANA_RUBBLE),
                Obj::from(AgilityShortcuts::TAVERLY_STEPPING_STONE),
                Obj::from(AgilityShortcuts::CATHERBY_STEPPING_STONE),
                Obj::from(AgilityShortcuts::FALADOR_MEMBERS_EXIT_HANDHOLDS),
                Obj::from(AgilityShortcuts::KBD_TO_LAVADUNG_STEPPING_STONE),
                Obj::from(AgilityShortcuts::LAVADUNG_TO_KBD_STEPPING_STONE),
                Obj::from(AgilityShortcuts::SHILO_TO_NATURE_STEPPING_STONE),
            ],
        )?);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let mut success: i32 = 0;
            let mut damage: i32 = 0;
            match obj.get_id(cx)? {
                AgilityShortcuts::SHILO_VILLAGE_BRIDGE_BLOCKADE_JUMP => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 32 {
                        player.message(cx, Some("You need an agility level of 32 to climb the rocks"))?;
                        return Ok(());
                    }
                    mes(cx, &["The bridge beyond this fence looks very unsafe."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["However, you could try to negotiate it if you're feeling very agile."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("Would you like to try?"))?;
                    let jump_menu: i32 = multi_player_strs(
                        cx,
                        player,
                        &["No thanks! It looks far too dangerous!", "Yes, I'm totally brave and quite agile!"],
                    )
                    .await?;
                    if jump_menu == 0 {
                        mes(cx, &["You decide that common sense is the better part of valour."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["And stop yourself from being hurled to what must be an "])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("inevitable death."))?;
                    } else if jump_menu == 1 {
                        mes(cx, &["You prepare to negotiate the bridge fence..."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You run and jump..."])?;
                        delay(cx, 3).await?;
                        if self.succeed(cx, player, 32)? {
                            player.message(cx, Some("...and land perfectly on the other side!"))?;
                            if player.get_x(cx)? >= 460 {
                                // back
                                player.teleport(cx, 458, 828)?;
                            } else {
                                player.teleport(cx, 460, 828)?;
                            }
                        } else {
                            AgilityShortcuts::bridge_fall(cx, Some(player), 0).await?;
                        }
                    }
                }
                AgilityShortcuts::SHILO_VILLAGE_ROCKS_TO_BRIDGE => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 32 {
                        player.message(cx, Some("You need an agility level of 32 to climb the rocks"))?;
                        return Ok(());
                    }
                    mes(cx, &["These rocks look quite dangerous to climb."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["But you may be able to scale them."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("Would you like to try?"))?;
                    let menu: i32 = multi_player_strs(
                        cx,
                        player,
                        &["Yes, I can easily climb this!", "Nope, I'm sure I'll probably fall!"],
                    )
                    .await?;
                    if menu == 0 {
                        if self.succeed(cx, player, 32)? {
                            mes(cx, &["You manage to climb the rocks succesfully and pick"])?;
                            delay(cx, 3).await?;
                            if obj.get_x(cx)? == 450 {
                                player.message(cx, Some("a route though the trecherous embankment to the top."))?;
                                player.teleport(cx, 452, 829)?;
                            } else {
                                player.message(cx, Some("a route though the trecherous embankment to the bottom."))?;
                                player.teleport(cx, 449, 828)?;
                            }
                        } else {
                            player.teleport(cx, 450, 828)?;
                            mes(cx, &["You fall and hurt yourself."])?;
                            delay(cx, 3).await?;
                            player.damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 10))?;
                            delay_none(cx).await?;
                            player.teleport(cx, 449, 828)?;
                        }
                    } else if menu == 1 {
                        player.message(cx, Some("You decide not to climb the rocks."))?;
                    }
                }
                AgilityShortcuts::SHORTCUT_FALADOR_HANDHOLD => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 5 {
                        player.message(cx, Some("You need an agility level of 5 to climb the wall"))?;
                        return Ok(());
                    }
                    player.message(cx, Some("You climb over the wall"))?;
                    teleport(cx, player, 338, 555)?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 50, true)?;
                }
                AgilityShortcuts::SHORTCUT_BRIMHAVEN_SWING => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 10 {
                        player.message(cx, Some("You need an agility level of 10 to attempt to swing on this vine"))?;
                        return Ok(());
                    }
                    player.message(cx, Some("You grab the vine and try and swing across"))?;
                    delay(cx, 2).await?;
                    teleport(cx, player, 511, 669)?;
                    player.message(cx, Some("You skillfully swing across the stream"))?;
                    say(cx, Some(player), None, &["Aaaaahahah"]).await?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 20, true)?;
                }
                AgilityShortcuts::SHORTCUT_BRIMHAVEN_BACK_SWING => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 10 {
                        player.message(cx, Some("You need an agility level of 10 to attempt to swing on this vine"))?;
                        return Ok(());
                    }
                    player.message(cx, Some("You grab the vine and try and swing across"))?;
                    delay(cx, 2).await?;
                    teleport(cx, player, 508, 668)?;
                    player.message(cx, Some("You skillfully swing across the stream"))?;
                    say(cx, Some(player), None, &["Aaaaahahah"]).await?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 20, true)?;
                }
                AgilityShortcuts::SHORTCUT_EDGE_DUNGEON_SWING => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 15 {
                        player.message(cx, Some("You need an agility level of 15 to attempt to swing on this rope"))?;
                        return Ok(());
                    }
                    delay(cx, 2).await?;
                    teleport(cx, player, 207, 3221)?;
                    player.message(cx, Some("You skillfully swing across the hole"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 40, true)?;
                }
                AgilityShortcuts::SHORTCUT_EDGE_DUNGEON_BACK_SWING => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 15 {
                        player.message(cx, Some("You need an agility level of 15 to attempt to swing on this rope"))?;
                        return Ok(());
                    }
                    delay(cx, 2).await?;
                    teleport(cx, player, 206, 3225)?;
                    player.message(cx, Some("You skillfully swing across the hole"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 40, true)?;
                }
                AgilityShortcuts::SHORTCUT_WEST_COALTRUCKS_LOG => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 20 {
                        player
                            .message(cx, Some("You need an agility level of 20 to attempt balancing along this log"))?;
                        return Ok(());
                    }
                    player.message(cx, Some("You stand on the slippery log"))?;
                    {
                        let mut x: i32 = 595;
                        while x >= 592 {
                            teleport(cx, player, x, 458)?;
                            delay_none(cx).await?;
                            x -= 1;
                        }
                    }
                    player.message(cx, Some("and you walk across"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 34, true)?;
                }
                AgilityShortcuts::SHORTCUT_EAST_COALTRUCKS_LOG => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 20 {
                        player
                            .message(cx, Some("You need an agility level of 20 to attempt balancing along this log"))?;
                        return Ok(());
                    }
                    player.message(cx, Some("You stand on the slippery log"))?;
                    for x in 595..=598 {
                        teleport(cx, player, x, 458)?;
                        delay_none(cx).await?;
                    }
                    player.message(cx, Some("and you walk across"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 34, true)?;
                }
                // CONTINUE SHORTCUTS.
                AgilityShortcuts::SHORTCUT_YANILLE_AGILITY_ROPESWING => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 57 {
                        player.message(cx, Some("You need an agility level of 57 to attempt to swing on this rope"))?;
                        return Ok(());
                    }
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to swing on the rope"))?;
                            return Ok(());
                        }
                    }
                    player.message(cx, Some("You grab the rope and try and swing across"))?;
                    delay(cx, 2).await?;
                    if !self.succeed_player_i32_i32(cx, player, 57, 77)? {
                        mes(cx, &["You miss the opposite side and fall to the level below"])?;
                        teleport(cx, player, 596, 3534)?;
                        return Ok(());
                    }
                    teleport(cx, player, 596, 3581)?;
                    player.message(cx, Some("You skillfully swing across the hole"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 110, true)?;
                }
                AgilityShortcuts::SHORTCUT_YANILLE_AGILITY_ROPESWING_BACK => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 57 {
                        player.message(cx, Some("You need an agility level of 57 to attempt to swing on this rope"))?;
                        return Ok(());
                    }
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to swing on the rope"))?;
                            return Ok(());
                        }
                    }
                    player.message(cx, Some("You grab the rope and try and swing across"))?;
                    delay(cx, 2).await?;
                    if !self.succeed_player_i32_i32(cx, player, 57, 77)? {
                        mes(cx, &["You miss the opposite side and fall to the level below"])?;
                        teleport(cx, player, 598, 3536)?;
                        return Ok(());
                    }
                    teleport(cx, player, 598, 3585)?;
                    player.message(cx, Some("You skillfully swing across the hole"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 110, true)?;
                }
                AgilityShortcuts::SHORTCUT_YANILLE_AGILITY_LEDGE => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 40 {
                        player
                            .message(cx, Some("You need an agility level of 40 to attempt balancing along this log"))?;
                        return Ok(());
                    }
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to balance on the ledge"))?;
                            return Ok(());
                        }
                    }
                    player.message(cx, Some("You put your foot on the ledge and try to edge across"))?;
                    delay(cx, 3).await?;
                    if !self.succeed_player_i32_i32(cx, player, 40, 65)? {
                        mes(cx, &["you lose your footing and fall to the level below"])?;
                        teleport(cx, player, 603, 3520)?;
                        player.damage(
                            cx,
                            ((get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? as f64) * 0.2) as i32,
                        )?; // unknown if should depend on current hits (very likely) was taken at 47 hits
                        return Ok(());
                    }
                    teleport(cx, player, 601, 3563)?;
                    player.message(cx, Some("You skillfully balance across the hole"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 90, true)?;
                }
                AgilityShortcuts::SHORTCUT_YANILLE_AGILITY_LEDGE_BACK => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 40 {
                        player
                            .message(cx, Some("You need an agility level of 40 to attempt balancing along this log"))?;
                        return Ok(());
                    }
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to balance on the ledge"))?;
                            return Ok(());
                        }
                    }
                    player.message(cx, Some("You put your foot on the ledge and try to edge across"))?;
                    delay(cx, 3).await?;
                    if !self.succeed_player_i32_i32(cx, player, 40, 65)? {
                        mes(cx, &["you lose your footing and fall to the level below"])?;
                        teleport(cx, player, 603, 3520)?;
                        player.damage(
                            cx,
                            ((get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? as f64) * 0.2) as i32,
                        )?; // unknown if should depend on current hits (very likely) was taken at 47 hits
                        return Ok(());
                    }
                    teleport(cx, player, 601, 3557)?;
                    player.message(cx, Some("You skillfully balance across the hole"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 90, true)?;
                }
                AgilityShortcuts::SHORTCUT_YANILLE_PILE_OF_RUBBLE => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 67 {
                        player
                            .message(cx, Some("You need an agility level of 67 to attempt to climb down the rubble"))?;
                        return Ok(());
                    }
                    teleport(cx, player, 580, 3525)?;
                    player.message(cx, Some("You climb down the pile of rubble"))?;
                }
                AgilityShortcuts::SHORTCUT_YANILLE_PILE_OF_RUBBLE_UP => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 67 {
                        player
                            .message(cx, Some("You need an agility level of 67 to attempt to climb up the rubble"))?;
                        return Ok(());
                    }
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to climb up the rubble"))?;
                            return Ok(());
                        }
                    }
                    teleport(cx, player, 582, 3573)?;
                    player.message(cx, Some("You climb up the pile of rubble"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 54, true)?;
                }
                AgilityShortcuts::SHORTCUT_YANILLE_PIPE => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 49 {
                        player.message(
                            cx,
                            Some("You need an agility level of 49 to attempt to squeeze through the pipe"),
                        )?;
                        return Ok(());
                    }
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to squeeze through the pipe"))?;
                            return Ok(());
                        }
                    }
                    player.message(cx, Some("You squeeze through the pipe"))?;
                    delay(cx, 2).await?;
                    teleport(cx, player, 608, 3568)?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 30, true)?;
                }
                AgilityShortcuts::SHORTCUT_YANILLE_PIPE_BACK => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 49 {
                        player.message(
                            cx,
                            Some("You need an agility level of 49 to attempt to squeeze through the pipe"),
                        )?;
                        return Ok(());
                    }
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to squeeze through the pipe"))?;
                            return Ok(());
                        }
                    }
                    player.message(cx, Some("You squeeze through the pipe"))?;
                    delay(cx, 2).await?;
                    teleport(cx, player, 605, 3568)?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 30, true)?;
                }
                AgilityShortcuts::GREW_ISLAND_ROPE_ATTACHED => {
                    if (player.get_x(cx)? == 664) && (player.get_y(cx)? == 755) {
                        player.message(cx, Some("You can't reach the tree from here"))?;
                        // not known authentic message
                        return Ok(());
                    }
                    if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                        player.message(cx, Some("You are too tired to swing on the rope"))?;
                        return Ok(());
                    }
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 30 {
                        player.message(
                            cx,
                            Some("You need an agility level of 30 to attempt to swing across the stream"),
                        )?;
                        return Ok(());
                    }
                    player.message(cx, Some("You grab the rope and try and swing across"))?;
                    delay(cx, 2).await?;
                    teleport(cx, player, 664, 755)?;
                    player.message(cx, Some("You skillfully swing across the stream"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 50, true)?;
                }
                AgilityShortcuts::GREW_ISLAND_SWING_BACK => {
                    player.message(cx, Some("You grab the rope and try and swing across"))?;
                    delay(cx, 2).await?;
                    teleport(cx, player, 666, 755)?;
                    player.message(cx, Some("You skillfully swing across the stream"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 50, true)?;
                }
                AgilityShortcuts::EAST_KARAMJA_LOG => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 32 {
                        player
                            .message(cx, Some("You need an agility level of 32 to attempt balancing along this log"))?;
                        return Ok(());
                    }
                    player.message(cx, Some("You attempt to walk over the the slippery log.."))?;
                    delay(cx, 3).await?;
                    if !self.succeed(cx, player, 32)? {
                        teleport(cx, player, 368, 781)?;
                        delay_none(cx).await?;
                        player.message(cx, Some("@red@You fall into the stream!"))?;
                        player.message(cx, Some("You lose some health"))?;
                        teleport(cx, player, 370, 776)?;
                        player.damage(cx, 1)?;
                        return Ok(());
                    }
                    if player.get_x(cx)? <= 367 {
                        teleport(cx, player, 368, 781)?;
                        delay_none(cx).await?;
                        teleport(cx, player, 370, 781)?;
                    } else {
                        teleport(cx, player, 368, 781)?;
                        delay_none(cx).await?;
                        teleport(cx, player, 366, 781)?;
                    }
                    player.message(cx, Some("...and make it without any problems!"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 10, true)?;
                }
                AgilityShortcuts::EAST_KARAMJA_STONES => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 32 {
                        player.message(cx, Some("You need an agility level of 32 to step on these stones"))?;
                        return Ok(());
                    }
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too fatigued to continue."))?;
                            return Ok(());
                        }
                    }
                    player.message(cx, Some("You jump onto the rock"))?;
                    if player.get_y(cx)? <= 805 {
                        teleport(cx, player, 347, 806)?;
                        delay_none(cx).await?;
                        if !self.succeed(cx, player, 32)? {
                            delay(cx, 2).await?;
                            teleport(cx, player, 341, 809)?;
                            player.message(cx, Some("@red@!!! You Fall !!!"))?;
                            mes(cx, &["You get washed up on the other side of the river..."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["After being nearly half drowned"])?;
                            delay(cx, 3).await?;
                            player.damage(
                                cx,
                                (player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? / 4) + 2,
                            )?;
                            return Ok(());
                        }
                        teleport(cx, player, 346, 808)?;
                    } else {
                        teleport(cx, player, 346, 807)?;
                        delay_none(cx).await?;
                        if !self.succeed(cx, player, 32)? {
                            delay(cx, 2).await?;
                            teleport(cx, player, 341, 805)?;
                            player.message(cx, Some("@red@!!! You Fall !!!"))?;
                            mes(cx, &["You get washed up on the other side of the river..."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["After being nearly half drowned"])?;
                            delay(cx, 3).await?;
                            player.damage(
                                cx,
                                (player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? / 4) + 2,
                            )?;
                            return Ok(());
                        }
                        teleport(cx, player, 347, 805)?;
                    }
                    player.message(cx, Some("And cross the water without problems."))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 10, true)?;
                }
                AgilityShortcuts::YANILLE_CLIMBING_ROCKS => {
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to climb up the wall"))?;
                            return Ok(());
                        }
                    }
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 15 {
                        player.message(cx, Some("You need an agility level of 15 to climb the wall"))?;
                        return Ok(());
                    }
                    player.message(cx, Some("You climb over the wall"))?;
                    teleport(cx, player, 624, 741)?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 40, true)?;
                }
                AgilityShortcuts::YANILLE_WATCHTOWER_HANDHOLDS => {
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to climb up the wall"))?;
                            return Ok(());
                        }
                    }
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 18 {
                        player.message(cx, Some("You need an agility level of 18 to climb the wall"))?;
                        return Ok(());
                    }
                    player.message(cx, Some("You climb up the wall"))?;
                    player.teleport(cx, 637, 1680)?;
                    player.message(cx, Some("And climb in through the window"))?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 50, true)?;
                }
                AgilityShortcuts::TAVERLY_PIPE_RETURN => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 70 {
                        player.message(
                            cx,
                            Some("You need an agility level of 70 to attempt to squeeze through the pipe"),
                        )?;
                        return Ok(());
                    }
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to squeeze through the pipe"))?;
                            return Ok(());
                        }
                    }
                    player.message(cx, Some("You squeeze through the pipe"))?;
                    teleport(cx, player, 372, 3352)?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 30, true)?;
                }
                AgilityShortcuts::TAVERLY_PIPE => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 70 {
                        player.message(
                            cx,
                            Some("You need an agility level of 70 to attempt to squeeze through the pipe"),
                        )?;
                        return Ok(());
                    }
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to squeeze through the pipe"))?;
                            return Ok(());
                        }
                    }
                    player.message(cx, Some("You squeeze through the pipe"))?;
                    teleport(cx, player, 375, 3352)?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 30, true)?;
                }
                AgilityShortcuts::ENTRANA_RUBBLE => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 55 {
                        player.message(cx, Some("You need an agility level of 55 to climb the rubble"))?;
                        return Ok(());
                    }
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to climb the rubble"))?;
                            return Ok(());
                        }
                    }
                    delay_none(cx).await?;
                    if nn(&player.get_location(cx)?)?.get_y(cx)? < 550 {
                        teleport(cx, player, 434, 551)?;
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 15, true)?;
                    } else {
                        teleport(cx, player, 434, 549)?;
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 15, true)?;
                    }
                }
                AgilityShortcuts::TAVERLY_STEPPING_STONE => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 50 {
                        player.message(cx, Some("You need an agility level of 50 to use this shortcut"))?;
                        return Ok(());
                    }
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to jump to the stone"))?;
                            return Ok(());
                        }
                    }
                    player.teleport(cx, 395, 502)?;
                    delay(cx, 1).await?;
                    player.face_i32_i32(cx, 397, 502)?;
                    player.message(cx, Some("You sure your footing..."))?;
                    delay(cx, 3).await?;
                    teleport(cx, player, 396, 502)?;
                    player.message(cx, Some("and attempt to cross the stones..."))?;
                    delay(cx, 4).await?;
                    success = data_conversions::random(cx, 1, 100)?;
                    if (success > 10) || self.wearing_skillcape(cx, player)? {
                        teleport(cx, player, 397, 502)?;
                        player.message(cx, Some("you make it to the shore of Catherby"))?;
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 60, true)?;
                    } else {
                        player.message(cx, Some("and fall into the water!"))?;
                        damage = get_max_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 5;
                        //If they are going to die from the hit, put their gear on the Taverly side
                        if damage >= get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? {
                            player.teleport(cx, 394, 502)?;
                        } else {
                            player.teleport(cx, 388, 522)?;
                        }
                        player.damage(cx, damage)?;
                    }
                }
                AgilityShortcuts::CATHERBY_STEPPING_STONE => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 50 {
                        player.message(cx, Some("You need an agility level of 50 to use this shortcut"))?;
                        return Ok(());
                    }
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to jump to the stone"))?;
                            return Ok(());
                        }
                    }
                    player.teleport(cx, 397, 502)?;
                    delay(cx, 1).await?;
                    player.face_i32_i32(cx, 395, 502)?;
                    player.message(cx, Some("You sure your footing..."))?;
                    delay(cx, 3).await?;
                    teleport(cx, player, 396, 502)?;
                    player.message(cx, Some("and attempt to cross the stones..."))?;
                    delay(cx, 4).await?;
                    success = data_conversions::random(cx, 1, 100)?;
                    if (success > 10) || self.wearing_skillcape(cx, player)? {
                        teleport(cx, player, 395, 502)?;
                        player.message(cx, Some("you make it to the shore of Taverly"))?;
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 60, true)?;
                    } else {
                        player.message(cx, Some("and fall into the water!"))?;
                        damage = get_max_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 5;
                        //If they are going to die from the hit, put their gear on the Catherby side
                        if damage >= get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? {
                            player.teleport(cx, 397, 501)?;
                        } else {
                            player.teleport(cx, 388, 522)?;
                        }
                        player.damage(cx, damage)?;
                    }
                }
                AgilityShortcuts::FALADOR_MEMBERS_EXIT_HANDHOLDS => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 40 {
                        player.message(cx, Some("You need an agility level of 40 to climb the wall"))?;
                        return Ok(());
                    }
                    player.message(cx, Some("You climb over the wall"))?;
                    teleport(cx, player, 339, 544)?;
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 80, true)?;
                }
                AgilityShortcuts::KBD_TO_LAVADUNG_STEPPING_STONE => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 67 {
                        player.message(cx, Some("You need an agility level of 67 to jump to the stone"))?;
                        return Ok(());
                    }
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to jump to the stone"))?;
                            return Ok(());
                        }
                    }
                    player.teleport(cx, 280, 3015)?;
                    player.face_i32_i32(cx, 274, 3015)?;
                    player.message(cx, Some("You focus on not slipping..."))?;
                    delay(cx, 4).await?;
                    if formulae::calc_production_successful_legacy_i32_i32_bool_i32_i32(
                        cx,
                        19,
                        get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? - 48,
                        false,
                        58,
                        26,
                    )? || self.wearing_skillcape(cx, player)?
                    {
                        AgilityShortcuts::lava_to_dungeon(cx, Some(player), 0).await?;
                    } else {
                        player.message(cx, Some("but fall into the lava"))?;
                        let lava_damage: i32 = fastrsc_java::number::round(
                            ((player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?) as f64) * 0.21,
                        ) as i32;
                        player.teleport(cx, 281, 3016)?;
                        player.damage(cx, lava_damage)?;
                    }
                }
                AgilityShortcuts::LAVADUNG_TO_KBD_STEPPING_STONE => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 67 {
                        player.message(cx, Some("You need an agility level of 67 to jump to the stone"))?;
                        return Ok(());
                    }
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to jump to the stone"))?;
                            return Ok(());
                        }
                    }
                    player.teleport(cx, 272, 3013)?;
                    player.face_i32_i32(cx, 272, 3015)?;
                    player.message(cx, Some("You focus on not slipping..."))?;
                    delay(cx, 4).await?;
                    if formulae::calc_production_successful_legacy_i32_i32_bool_i32_i32(
                        cx,
                        19,
                        get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? - 48,
                        false,
                        58,
                        26,
                    )? || self.wearing_skillcape(cx, player)?
                    {
                        AgilityShortcuts::lava_to_king_black_dragon(cx, Some(player), 0).await?;
                    } else {
                        player.message(cx, Some("but fall into the lava"))?;
                        let lava_damage: i32 = fastrsc_java::number::round(
                            ((player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?) as f64) * 0.21,
                        ) as i32;
                        player.teleport(cx, 271, 3012)?;
                        player.damage(cx, lava_damage)?;
                    }
                }
                AgilityShortcuts::SHILO_TO_NATURE_STEPPING_STONE => {
                    if get_current_level(cx, Some(player), skill::agility(cx)?.id(cx)?)? < 85 {
                        player.message(cx, Some("You need an agility level of 85 to jump to the stone"))?;
                        return Ok(());
                    }
                    if nn(&config(cx)?)?.want_fatigue(cx)? {
                        if player.get_fatigue(cx)? >= player.max_fatigue(cx)? {
                            player.message(cx, Some("You are too tired to jump to the stone"))?;
                            return Ok(());
                        }
                    }
                    // Check if we're going to fail
                    let cross: bool = self.succeed(cx, player, 85)?;
                    damage = fastrsc_java::number::round(
                        ((player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)?) as f64) * 0.20,
                    ) as i32;
                    let success_point: Point =
                        if player.get_y(cx)? > 830 { Point::new(cx, 369, 829)? } else { Point::new(cx, 367, 831)? };
                    let fail_point: Point =
                        if player.get_y(cx)? > 830 { Point::new(cx, 383, 836)? } else { Point::new(cx, 383, 833)? };
                    mes(cx, &["You jump out onto the stone"])?;
                    player.teleport(cx, 368, 830)?;
                    delay(cx, 3).await?;
                    if cross {
                        mes(cx, &["You successfully cross the river"])?;
                        player.teleport(cx, success_point.get_x(cx)?, success_point.get_y(cx)?)?;
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 80, true)?;
                    } else {
                        mes(cx, &["You slip and fall into the river"])?;
                        player.damage(cx, damage)?;
                        player.teleport(cx, fail_point.get_x(cx)?, fail_point.get_y(cx)?)?;
                    }
                }
                _ => {}
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for AgilityShortcuts {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == AgilityShortcuts::GREW_ISLAND_ROPE_ATTACH)
            && (item.get_catalog_id(cx)? == ItemId::ROPE.id()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == AgilityShortcuts::GREW_ISLAND_ROPE_ATTACH)
                && (item.get_catalog_id(cx)? == ItemId::ROPE.id())
            {
                player.message(cx, Some("you tie the rope to the tree"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ROPE.id())?))?;
                player.get_world(cx)?.replace_game_object(
                    cx,
                    Some(obj),
                    Some(GameObject::new(
                        cx,
                        player.get_world(cx)?,
                        obj.get_location(cx)?,
                        663,
                        obj.get_direction(cx)?,
                        obj.get_type(cx)?,
                    )?),
                )?;
                player.get_world(cx)?.delayed_spawn_object(
                    cx,
                    obj.get_loc(cx)?,
                    nn(&config(cx)?)?.scaled_game_ms(cx, 60000)? as i32,
                )?;
            }
            Ok(())
        })
    }
}
// HERRING SPAWN I CHEST ROOM SINISTER CHEST = 362, 614, 3564
