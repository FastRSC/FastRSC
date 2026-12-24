// Translated from fastrsc/content/plugins/authentic/quests/members/shilovillage/ShiloVillageObjects.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::quests::members::shilovillage::shilo_village_utils::ShiloVillageUtils;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::content::resumable_crossings;
use fastrsc_content_api::api::content::resumable_crossings::Crossing;
use fastrsc_content_api::api::content::resumable_crossings::Resumer;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::model::point::Point;
use fastrsc_content_api::api::plugins::functions::addloc;
use fastrsc_content_api::api::plugins::functions::addloc_game_object;
use fastrsc_content_api::api::plugins::functions::changeloc;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::delloc;
use fastrsc_content_api::api::plugins::functions::display_teleport_bubble;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ShiloVillageObjects {
    me: Weak<ShiloVillageObjects>,
}
impl ShiloVillageObjects {
    /* Objects */
    pub const SPEC_STONE: i32 = 674;
    pub const BUMPY_DIRT: i32 = 651;
    pub const PILE_OF_RUBBLE: i32 = 670;
    pub const SMASHED_TABLE: i32 = 697;
    pub const WET_ROCKS: i32 = 696;
    pub const CAVE_SACK: i32 = 783;
    pub const ROTTEN_GALLOWS: i32 = 682;
    pub const PILE_OF_RUBBLE_TATTERED_SCROLL: i32 = 683;
    pub const BRIDGE_BLOCKADE: i32 = 691;
    pub const WELL_STACKED_ROCKS: i32 = 688;
    pub const TOMB_DOLMEN_HANDHOLDS: i32 = 690;
    pub const SEARCH_TREE_FOR_ENTRANCE: i32 = 573;
    pub const HILLSIDE_ENTRANCE: i32 = 572;
    pub const RASH_EXIT_DOOR: i32 = 583;
    pub const METALLIC_DUNGEON_GATE: i32 = 577;
    pub const CLIMB_CAVE_ROCKS: i32 = 719;
    pub const TOMB_DOORS: i32 = 794;
    /// The raft's scenery (ShiloVillageObjects.java:475).
    pub const RAFT: i32 = 698;
    pub fn new(cx: &Cx) -> Result<Rc<ShiloVillageObjects>> {
        Ok(Rc::new_cyclic(|me| ShiloVillageObjects { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ShiloVillageObjects> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    /// The handholds' failed climb from {@code from} (ShiloVillageObjects.java:229-239): before each step's wait the record
    /// names the next step, and it is cleared once nothing but the last line's wait is left.
    pub async fn handholds_fall(cx: &Cx, player: Option<Player>, from: i32) -> Result<()> {
        match from {
            0 => {
                nn(&player)?.message(cx, Some("You get halfway but loose your grip."))?;
                mes(cx, &["You fall back to the floor."])?;
                resumable_crossings::reached(cx, player, Crossing::BERVIRIUS_HANDHOLDS_FALL, 1)?;
                delay(cx, 3).await?;
                nn(&player)?.teleport(cx, 380, 3692)?;
                resumable_crossings::reached(cx, player, Crossing::BERVIRIUS_HANDHOLDS_FALL, 2)?;
                say(cx, player, None, &["Ahhhhh!"]).await?;
                nn(&player)?.damage(cx, get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10)?;
                mes(cx, &["And it knocks the wind out of you."])?;
                resumable_crossings::reached(cx, player, Crossing::BERVIRIUS_HANDHOLDS_FALL, 3)?;
                delay(cx, 3).await?;
                nn(&player)?.damage(cx, get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10)?;
                nn(&player)?.teleport(cx, 467, 3674)?;
                resumable_crossings::crossed(cx, player)?;
                say(cx, player, None, &["Oooff!"]).await?;
            }
            1 => {
                nn(&player)?.teleport(cx, 380, 3692)?;
                resumable_crossings::reached(cx, player, Crossing::BERVIRIUS_HANDHOLDS_FALL, 2)?;
                say(cx, player, None, &["Ahhhhh!"]).await?;
                nn(&player)?.damage(cx, get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10)?;
                mes(cx, &["And it knocks the wind out of you."])?;
                resumable_crossings::reached(cx, player, Crossing::BERVIRIUS_HANDHOLDS_FALL, 3)?;
                delay(cx, 3).await?;
                nn(&player)?.damage(cx, get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10)?;
                nn(&player)?.teleport(cx, 467, 3674)?;
                resumable_crossings::crossed(cx, player)?;
                say(cx, player, None, &["Oooff!"]).await?;
            }
            2 => {
                nn(&player)?.damage(cx, get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10)?;
                mes(cx, &["And it knocks the wind out of you."])?;
                resumable_crossings::reached(cx, player, Crossing::BERVIRIUS_HANDHOLDS_FALL, 3)?;
                delay(cx, 3).await?;
                nn(&player)?.damage(cx, get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10)?;
                nn(&player)?.teleport(cx, 467, 3674)?;
                resumable_crossings::crossed(cx, player)?;
                say(cx, player, None, &["Oooff!"]).await?;
            }
            3 => {
                nn(&player)?.damage(cx, get_current_level(cx, player, skill::hits(cx)?.id(cx)?)? / 10)?;
                nn(&player)?.teleport(cx, 467, 3674)?;
                resumable_crossings::crossed(cx, player)?;
                say(cx, player, None, &["Oooff!"]).await?;
            }
            _ => {
                return Err(Fault::with(Throwable::IllegalArgumentException, format!("step {}", from)));
            }
        }
        Ok(())
    }
    /// The raft ride from {@code from} (ShiloVillageObjects.java:469-527), as {@link #handholdsFall}. Each step takes up the
    /// raft the step before put out. One resumed takes up none: the raft a forced logout left on its tile stays, as upstream
    /// leaves it, until the next ride's raft on that tile replaces it (World.java:489-495).
    pub async fn raft(cx: &Cx, player: Option<Player>, from: i32) -> Result<()> {
        let mut raft: Option<GameObject> = None;
        match from {
            0 => {
                mes(cx, &["You see that this table already looks very sea worthy"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 1)?;
                delay(cx, 3).await?;
                mes(cx, &["it takes virtually no time at all to help fix it into."])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 2)?;
                delay(cx, 3).await?;
                mes(cx, &["a crude raft."])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 3)?;
                delay(cx, 3).await?;
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 353, 3669)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 353, 3669)?;
                mes(cx, &["You place it carefully on the water!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 4)?;
                delay(cx, 3).await?;
                mes(cx, &["You board the raft!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 5)?;
                delay(cx, 3).await?;
                mes(cx, &["You push off!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 6)?;
                delay(cx, 3).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 357, 3673)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 357, 3673)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 7)?;
                say(cx, player, None, &["Weeeeeeee!"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 356, 3678)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 356, 3678)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 8)?;
                delay(cx, 2).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 353, 3682)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 353, 3682)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 9)?;
                say(cx, player, None, &["Weeeeeeee!"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 349, 3685)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 349, 3685)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 10)?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 345, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 345, 3686)?;
                nn(&player)?.message(cx, Some("You come to a huge waterfall..."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 11)?;
                say(cx, player, None, &["* Oh oh! *"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 341, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 341, 3686)?;
                mes(cx, &["...and plough through it!"])?;
                delloc(cx, raft)?;
                nn(&player)?.message(cx, Some("The raft soon breaks up."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 12)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 341, 810)?;
                resumable_crossings::crossed(cx, player)?;
            }
            1 => {
                mes(cx, &["it takes virtually no time at all to help fix it into."])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 2)?;
                delay(cx, 3).await?;
                mes(cx, &["a crude raft."])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 3)?;
                delay(cx, 3).await?;
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 353, 3669)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 353, 3669)?;
                mes(cx, &["You place it carefully on the water!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 4)?;
                delay(cx, 3).await?;
                mes(cx, &["You board the raft!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 5)?;
                delay(cx, 3).await?;
                mes(cx, &["You push off!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 6)?;
                delay(cx, 3).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 357, 3673)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 357, 3673)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 7)?;
                say(cx, player, None, &["Weeeeeeee!"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 356, 3678)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 356, 3678)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 8)?;
                delay(cx, 2).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 353, 3682)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 353, 3682)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 9)?;
                say(cx, player, None, &["Weeeeeeee!"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 349, 3685)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 349, 3685)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 10)?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 345, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 345, 3686)?;
                nn(&player)?.message(cx, Some("You come to a huge waterfall..."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 11)?;
                say(cx, player, None, &["* Oh oh! *"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 341, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 341, 3686)?;
                mes(cx, &["...and plough through it!"])?;
                delloc(cx, raft)?;
                nn(&player)?.message(cx, Some("The raft soon breaks up."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 12)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 341, 810)?;
                resumable_crossings::crossed(cx, player)?;
            }
            2 => {
                mes(cx, &["a crude raft."])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 3)?;
                delay(cx, 3).await?;
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 353, 3669)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 353, 3669)?;
                mes(cx, &["You place it carefully on the water!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 4)?;
                delay(cx, 3).await?;
                mes(cx, &["You board the raft!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 5)?;
                delay(cx, 3).await?;
                mes(cx, &["You push off!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 6)?;
                delay(cx, 3).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 357, 3673)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 357, 3673)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 7)?;
                say(cx, player, None, &["Weeeeeeee!"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 356, 3678)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 356, 3678)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 8)?;
                delay(cx, 2).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 353, 3682)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 353, 3682)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 9)?;
                say(cx, player, None, &["Weeeeeeee!"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 349, 3685)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 349, 3685)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 10)?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 345, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 345, 3686)?;
                nn(&player)?.message(cx, Some("You come to a huge waterfall..."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 11)?;
                say(cx, player, None, &["* Oh oh! *"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 341, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 341, 3686)?;
                mes(cx, &["...and plough through it!"])?;
                delloc(cx, raft)?;
                nn(&player)?.message(cx, Some("The raft soon breaks up."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 12)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 341, 810)?;
                resumable_crossings::crossed(cx, player)?;
            }
            3 => {
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 353, 3669)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 353, 3669)?;
                mes(cx, &["You place it carefully on the water!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 4)?;
                delay(cx, 3).await?;
                mes(cx, &["You board the raft!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 5)?;
                delay(cx, 3).await?;
                mes(cx, &["You push off!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 6)?;
                delay(cx, 3).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 357, 3673)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 357, 3673)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 7)?;
                say(cx, player, None, &["Weeeeeeee!"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 356, 3678)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 356, 3678)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 8)?;
                delay(cx, 2).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 353, 3682)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 353, 3682)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 9)?;
                say(cx, player, None, &["Weeeeeeee!"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 349, 3685)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 349, 3685)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 10)?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 345, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 345, 3686)?;
                nn(&player)?.message(cx, Some("You come to a huge waterfall..."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 11)?;
                say(cx, player, None, &["* Oh oh! *"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 341, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 341, 3686)?;
                mes(cx, &["...and plough through it!"])?;
                delloc(cx, raft)?;
                nn(&player)?.message(cx, Some("The raft soon breaks up."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 12)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 341, 810)?;
                resumable_crossings::crossed(cx, player)?;
            }
            4 => {
                mes(cx, &["You board the raft!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 5)?;
                delay(cx, 3).await?;
                mes(cx, &["You push off!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 6)?;
                delay(cx, 3).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 357, 3673)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 357, 3673)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 7)?;
                say(cx, player, None, &["Weeeeeeee!"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 356, 3678)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 356, 3678)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 8)?;
                delay(cx, 2).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 353, 3682)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 353, 3682)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 9)?;
                say(cx, player, None, &["Weeeeeeee!"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 349, 3685)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 349, 3685)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 10)?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 345, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 345, 3686)?;
                nn(&player)?.message(cx, Some("You come to a huge waterfall..."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 11)?;
                say(cx, player, None, &["* Oh oh! *"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 341, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 341, 3686)?;
                mes(cx, &["...and plough through it!"])?;
                delloc(cx, raft)?;
                nn(&player)?.message(cx, Some("The raft soon breaks up."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 12)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 341, 810)?;
                resumable_crossings::crossed(cx, player)?;
            }
            5 => {
                mes(cx, &["You push off!"])?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 6)?;
                delay(cx, 3).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 357, 3673)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 357, 3673)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 7)?;
                say(cx, player, None, &["Weeeeeeee!"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 356, 3678)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 356, 3678)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 8)?;
                delay(cx, 2).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 353, 3682)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 353, 3682)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 9)?;
                say(cx, player, None, &["Weeeeeeee!"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 349, 3685)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 349, 3685)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 10)?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 345, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 345, 3686)?;
                nn(&player)?.message(cx, Some("You come to a huge waterfall..."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 11)?;
                say(cx, player, None, &["* Oh oh! *"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 341, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 341, 3686)?;
                mes(cx, &["...and plough through it!"])?;
                delloc(cx, raft)?;
                nn(&player)?.message(cx, Some("The raft soon breaks up."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 12)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 341, 810)?;
                resumable_crossings::crossed(cx, player)?;
            }
            6 => {
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 357, 3673)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 357, 3673)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 7)?;
                say(cx, player, None, &["Weeeeeeee!"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 356, 3678)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 356, 3678)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 8)?;
                delay(cx, 2).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 353, 3682)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 353, 3682)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 9)?;
                say(cx, player, None, &["Weeeeeeee!"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 349, 3685)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 349, 3685)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 10)?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 345, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 345, 3686)?;
                nn(&player)?.message(cx, Some("You come to a huge waterfall..."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 11)?;
                say(cx, player, None, &["* Oh oh! *"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 341, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 341, 3686)?;
                mes(cx, &["...and plough through it!"])?;
                delloc(cx, raft)?;
                nn(&player)?.message(cx, Some("The raft soon breaks up."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 12)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 341, 810)?;
                resumable_crossings::crossed(cx, player)?;
            }
            7 => {
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 356, 3678)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 356, 3678)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 8)?;
                delay(cx, 2).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 353, 3682)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 353, 3682)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 9)?;
                say(cx, player, None, &["Weeeeeeee!"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 349, 3685)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 349, 3685)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 10)?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 345, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 345, 3686)?;
                nn(&player)?.message(cx, Some("You come to a huge waterfall..."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 11)?;
                say(cx, player, None, &["* Oh oh! *"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 341, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 341, 3686)?;
                mes(cx, &["...and plough through it!"])?;
                delloc(cx, raft)?;
                nn(&player)?.message(cx, Some("The raft soon breaks up."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 12)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 341, 810)?;
                resumable_crossings::crossed(cx, player)?;
            }
            8 => {
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 353, 3682)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 353, 3682)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 9)?;
                say(cx, player, None, &["Weeeeeeee!"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 349, 3685)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 349, 3685)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 10)?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 345, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 345, 3686)?;
                nn(&player)?.message(cx, Some("You come to a huge waterfall..."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 11)?;
                say(cx, player, None, &["* Oh oh! *"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 341, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 341, 3686)?;
                mes(cx, &["...and plough through it!"])?;
                delloc(cx, raft)?;
                nn(&player)?.message(cx, Some("The raft soon breaks up."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 12)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 341, 810)?;
                resumable_crossings::crossed(cx, player)?;
            }
            9 => {
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 349, 3685)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 349, 3685)?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 10)?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 345, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 345, 3686)?;
                nn(&player)?.message(cx, Some("You come to a huge waterfall..."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 11)?;
                say(cx, player, None, &["* Oh oh! *"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 341, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 341, 3686)?;
                mes(cx, &["...and plough through it!"])?;
                delloc(cx, raft)?;
                nn(&player)?.message(cx, Some("The raft soon breaks up."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 12)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 341, 810)?;
                resumable_crossings::crossed(cx, player)?;
            }
            10 => {
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 345, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 345, 3686)?;
                nn(&player)?.message(cx, Some("You come to a huge waterfall..."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 11)?;
                say(cx, player, None, &["* Oh oh! *"]).await?;
                delay_none(cx).await?;
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 341, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 341, 3686)?;
                mes(cx, &["...and plough through it!"])?;
                delloc(cx, raft)?;
                nn(&player)?.message(cx, Some("The raft soon breaks up."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 12)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 341, 810)?;
                resumable_crossings::crossed(cx, player)?;
            }
            11 => {
                if raft.is_some() {
                    delloc(cx, raft)?;
                }
                raft = Some(GameObject::new(
                    cx,
                    nn(&player)?.get_world(cx)?,
                    Some(point::location(cx, 341, 3686)?),
                    ShiloVillageObjects::RAFT,
                    0,
                    0,
                )?);
                addloc_game_object(cx, raft)?;
                nn(&player)?.teleport(cx, 341, 3686)?;
                mes(cx, &["...and plough through it!"])?;
                delloc(cx, raft)?;
                nn(&player)?.message(cx, Some("The raft soon breaks up."))?;
                resumable_crossings::reached(cx, player, Crossing::SHILO_RAFT, 12)?;
                delay_none(cx).await?;
                nn(&player)?.teleport(cx, 341, 810)?;
                resumable_crossings::crossed(cx, player)?;
            }
            12 => {
                nn(&player)?.teleport(cx, 341, 810)?;
                resumable_crossings::crossed(cx, player)?;
            }
            _ => {
                return Err(Fault::with(Throwable::IllegalArgumentException, format!("step {}", from)));
            }
        }
        Ok(())
    }
}
impl Resumer for ShiloVillageObjects {
    fn crossings(&self, cx: &Cx) -> Result<Arr<Crossing>> {
        return Ok(arr![Crossing::SHILO_RAFT, Crossing::BERVIRIUS_HANDHOLDS_FALL, Crossing::SHILO_FISSURE_FALL,]);
    }
    /// The raft, the handholds' fall and the fissure's, which the bumpy dirt starts (ShiloVillageObjects.java:571), run on
    /// from a step a save caught them at, a deliberate deviation (design §2, D-resumable-crossings).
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
                Crossing::SHILO_RAFT => {
                    ShiloVillageObjects::raft(cx, player, step).await?;
                }
                Crossing::BERVIRIUS_HANDHOLDS_FALL => {
                    ShiloVillageObjects::handholds_fall(cx, player, step).await?;
                }
                Crossing::SHILO_FISSURE_FALL => {
                    ShiloVillageUtils::fissure_fall(cx, player, step).await?;
                }
                _ => {
                    return Err(Fault::with(Throwable::IllegalArgumentException, crossing.name().to_string()));
                }
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for ShiloVillageObjects {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(obj.get_id(cx)?),
            &[
                Obj::from(ShiloVillageObjects::SPEC_STONE),
                Obj::from(ShiloVillageObjects::BUMPY_DIRT),
                Obj::from(ShiloVillageObjects::PILE_OF_RUBBLE),
                Obj::from(ShiloVillageObjects::SMASHED_TABLE),
                Obj::from(ShiloVillageObjects::WET_ROCKS),
                Obj::from(ShiloVillageObjects::CAVE_SACK),
                Obj::from(ShiloVillageObjects::ROTTEN_GALLOWS),
                Obj::from(ShiloVillageObjects::PILE_OF_RUBBLE_TATTERED_SCROLL),
                Obj::from(ShiloVillageObjects::WELL_STACKED_ROCKS),
                Obj::from(ShiloVillageObjects::TOMB_DOLMEN_HANDHOLDS),
                Obj::from(ShiloVillageObjects::SEARCH_TREE_FOR_ENTRANCE),
                Obj::from(ShiloVillageObjects::HILLSIDE_ENTRANCE),
                Obj::from(ShiloVillageObjects::RASH_EXIT_DOOR),
                Obj::from(ShiloVillageObjects::METALLIC_DUNGEON_GATE),
                Obj::from(ShiloVillageObjects::CLIMB_CAVE_ROCKS),
                Obj::from(ShiloVillageObjects::TOMB_DOORS),
            ],
        )? || ((obj.get_id(cx)? == ShiloVillageObjects::BRIDGE_BLOCKADE)
            && fastrsc_java::string::equals_ignore_case(&command, "Investigate")));
    }
    // 377 3633
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == ShiloVillageObjects::TOMB_DOORS {
                if fastrsc_java::string::equals_ignore_case(&command, "Open") {
                    if player.get_cache(cx)?.has_key(cx, Some("tomb_door_shilo"))? {
                        if player.get_y(cx)? >= 3632 {
                            changeloc(cx, Some(obj), nn(&config(cx)?)?.scaled_game_ms(cx, 800)? as i32, 497)?;
                            player.teleport(cx, 377, 3631)?;
                        } else {
                            changeloc(cx, Some(obj), nn(&config(cx)?)?.scaled_game_ms(cx, 800)? as i32, 497)?;
                            player.teleport(cx, 377, 3633)?;
                        }
                        return Ok(());
                    }
                    player.message(cx, Some("This door is completely sealed, it is very ornately carved."))?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "Search") {
                    mes(cx, &["The door is ornately carved with depictions of skeletal warriors."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["You notice that some of the skeletal warriors depictions are not complete."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Instead, there are reccesses were some of the bones should be."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("There are three recesses."))?;
                }
            } else if obj.get_id(cx)? == ShiloVillageObjects::CLIMB_CAVE_ROCKS {
                if nn(&config(cx)?)?.want_fatigue(cx)? {
                    if (nn(&config(cx)?)?.stop_skilling_fatigued(cx)? >= 1)
                        && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
                    {
                        player.message(cx, Some("You are too fatigued to go any further."))?;
                        return Ok(());
                    }
                }
                if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::BEADS_OF_THE_DEAD.id())? {
                    //going down
                    if obj.get_y(cx)? > player.get_y(cx)? {
                        player
                            .message(cx, Some("@red@You simply cannot concentrate enough to climb down the rocks."))?;
                    } else {
                        //going up
                        player.message(cx, Some("@red@You simply cannot concentrate enough to climb up the rocks."))?;
                    }
                    return Ok(());
                }
                player.message(cx, Some("You carefully pick your way through the rocks."))?;
                player.teleport(cx, 349, 3618)?;
                if ShiloVillageUtils::succeed(cx, player, 32)? {
                    delay(cx, 2).await?;
                    if obj.get_y(cx)? == 3619 {
                        player.teleport(cx, 348, 3616)?;
                        delay(cx, 2).await?;
                        player.message(cx, Some("You manage to carefully clamber up."))?;
                    } else {
                        player.teleport(cx, 348, 3620)?;
                        delay(cx, 2).await?;
                        player.message(cx, Some("You manage to carefully clamber down."))?;
                    }
                } else {
                    player.message(cx, Some("@red@You fall!"))?;
                    delay(cx, 2).await?;
                    player.teleport(cx, 348, 3620)?;
                    player.message(cx, Some("You take damage!"))?;
                    player.damage(cx, 3)?;
                    delay(cx, 2).await?;
                    player.damage(cx, 0)?;
                    say(cx, Some(player), None, &["Ooooff!"]).await?;
                }
                player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 5, true)?;
            } else if obj.get_id(cx)? == ShiloVillageObjects::METALLIC_DUNGEON_GATE {
                if fastrsc_java::string::equals_ignore_case(&command, "Open") {
                    if player.get_y(cx)? >= 3616 {
                        changeloc(cx, Some(obj), nn(&config(cx)?)?.game_tick(cx)? * 3, 181)?;
                        player.teleport(cx, 348, 3614)?;
                        return Ok(());
                    }
                    player.message(cx, Some("The gates feel unearthly cold to the touch!"))?;
                    player.message(cx, Some("Are you sure you want to go through?"))?;
                    let menu: i32 = multi_player_strs(
                        cx,
                        player,
                        &["Yes, I am completely fearless!", "Err, I'm having second thoughts now!"],
                    )
                    .await?;
                    if menu == 0 {
                        if !player
                            .get_carried_items(cx)?
                            .get_equipment(cx)?
                            .has_equipped(cx, ItemId::BEADS_OF_THE_DEAD.id())?
                        {
                            changeloc(cx, Some(obj), nn(&config(cx)?)?.game_tick(cx)? * 3, 181)?;
                            player.teleport(cx, 348, 3616)?;
                            player
                                .damage(cx, (get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 2) + 1)?;
                            if get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? > 0 {
                                mes(cx, &["@red@You feel invisible hands starting to choke you..."])?;
                                delay(cx, 3).await?;
                                player.teleport(cx, 348, 3614)?;
                                delay(cx, 2).await?;
                                say(cx, Some(player), None, &["*Cough*", "*Choke*"]).await?;
                                player.message(
                                    cx,
                                    Some("@red@You can barely manage to crawl back through the gates..."),
                                )?;
                                say(cx, Some(player), None, &["*Cough*", "*Choke*", "*...*", "* Gaaaa....*"]).await?;
                            }
                        } else {
                            changeloc(cx, Some(obj), nn(&config(cx)?)?.game_tick(cx)? * 3, 181)?;
                            player.teleport(cx, 348, 3616)?;
                            display_teleport_bubble(cx, player, player.get_x(cx)?, player.get_y(cx)?, false)?;
                            player.message(cx, Some("@red@The Beads of the dead start to glow..."))?;
                        }
                    } else if menu == 1 {
                        player.teleport(cx, 348, 3614)?;
                        player
                            .message(cx, Some("You manage to pull your spineless body away from the ancient gates."))?;
                    }
                } else if fastrsc_java::string::equals_ignore_case(&command, "Search") {
                    mes(cx, &["There is an ancient symbol on the gate."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["It looks like a human figure with something around it's neck."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("It looks pretty scary."))?;
                }
            } else if obj.get_id(cx)? == ShiloVillageObjects::RASH_EXIT_DOOR {
                if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::BEADS_OF_THE_DEAD.id())? {
                    mes(cx, &["@red@You feel invisible hands starting to choke you..."])?;
                    delay(cx, 3).await?;
                    player.damage(cx, 18)?; // todo?
                }
                if fastrsc_java::string::equals_ignore_case(&command, "Open") {
                    mes(cx, &["The door seems to be locked!"])?;
                    delay(cx, 3).await?;
                    say(
                        cx,
                        Some(player),
                        None,
                        &[
                            "Oh no, I'm going to be stuck in here forever!",
                            "How will I ever get out!",
                            "I'm too young to die!",
                        ],
                    )
                    .await?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "Search") {
                    player.message(
                        cx,
                        Some("You can see a small recepticle, not unlike the one on the opposite side of the door!"),
                    )?;
                }
            } else if obj.get_id(cx)? == ShiloVillageObjects::HILLSIDE_ENTRANCE {
                if fastrsc_java::string::equals_ignore_case(&command, "Open") {
                    mes(cx, &["There seems to be some sort of recepticle,"])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("perhaps it needs a key?"))?;
                    if (!player.get_cache(cx)?.has_key(cx, Some("can_chisel_bone"))?)
                        && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                            == 7)
                    {
                        player.get_cache(cx)?.store(cx, Some("can_chisel_bone"), true)?;
                    }
                } else if fastrsc_java::string::equals_ignore_case(&command, "Search") {
                    mes(cx, &["Examining the door, you see that it has a very strange lock."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("Ewww...it seems to be made out of bone!"))?;
                    if (!player.get_cache(cx)?.has_key(cx, Some("can_chisel_bone"))?)
                        && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                            == 7)
                    {
                        player.get_cache(cx)?.store(cx, Some("can_chisel_bone"), true)?;
                    }
                }
            } else if obj.get_id(cx)? == ShiloVillageObjects::SEARCH_TREE_FOR_ENTRANCE {
                if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1))
                    && (!nn(&config(cx)?)?.locked_post_quest_regions_accessible(cx)?)
                {
                    player.message(cx, Some("You find nothing significant."))?;
                    return Ok(());
                }
                mes(cx, &["You pull the trees apart..."])?;
                delay(cx, 3).await?;
                player.message(cx, Some("...and reveal an ancient doorway set into the side of the hill!"))?;
                delay(cx, 4).await?;
                let entrance: GameObject = GameObject::new(
                    cx,
                    player.get_world(cx)?,
                    Some(point::location(cx, 350, 782)?),
                    ShiloVillageObjects::HILLSIDE_ENTRANCE,
                    2,
                    0,
                )?;
                addloc_game_object(cx, Some(entrance))?;
                addloc(
                    cx,
                    player.get_world(cx)?,
                    GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, 350, 782)?), 398, 2, 0)?
                        .get_loc(cx)?,
                    15000,
                )?;
            } else if obj.get_id(cx)? == ShiloVillageObjects::TOMB_DOLMEN_HANDHOLDS {
                mes(cx, &["You start to climb up the side of the rock wall using the hand holds"])?;
                delay(cx, 3).await?;
                if ShiloVillageUtils::succeed(cx, player, 32)? {
                    player.message(cx, Some("You push your way through a cunningly designed trap door.."))?;
                    player.teleport(cx, 471, 836)?;
                    delay_none(cx).await?;
                    player.message(cx, Some("And appear in bright sunshine and the salty sea air."))?;
                } else {
                    ShiloVillageObjects::handholds_fall(cx, Some(player), 0).await?;
                }
            } else if obj.get_id(cx)? == ShiloVillageObjects::WELL_STACKED_ROCKS {
                if fastrsc_java::string::equals_ignore_case(&command, "Investigate") {
                    player.message(cx, Some("Rocks that have been stacked uniformly."))?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "Search") {
                    if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                        player.message(cx, Some("This tomb entrance seems to be completely flooded."))?;
                        player.message(cx, Some("A great sense of peace pervades in this area."))?;
                    } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                        >= 5
                    {
                        mes(cx, &["You investigate the rocks and find a dank,narrow crawl-way."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["Do you want to crawl into this dank, dark, narrow,"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["possibly dangerous hole?"])?;
                        delay(cx, 3).await?;
                        let menu: i32 = multi_player_strs(
                            cx,
                            player,
                            &["Yes please, I can think of nothing nicer !", "No way could you get me to go in there !"],
                        )
                        .await?;
                        if menu == 0 {
                            player.message(
                                cx,
                                Some("You contort your body and prepare to squirm, worm like, into the hole."),
                            )?;
                            if ShiloVillageUtils::succeed(cx, player, 32)? {
                                mes(cx, &["You struggle through the narrow crevice in the rocks"])?;
                                delay(cx, 3).await?;
                                player.teleport(cx, 471, 3658)?;
                                player.message(cx, Some("and drop to your feet into a narrow underground corridor"))?;
                                if player
                                    .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                                    == 5
                                {
                                    player.update_quest_stage(
                                        cx,
                                        fastrsc_content_api::api::constants::quests::SHILO_VILLAGE,
                                        6,
                                    )?;
                                }
                            } else {
                                mes(cx, &["You managed to get yourself stuck."])?;
                                delay(cx, 3).await?;
                                mes(cx, &["You have to wrench yourself free to get out."])?;
                                delay(cx, 3).await?;
                                mes(cx, &["You manage to pull yourself out, but hurt yourself in the process."])?;
                                delay(cx, 3).await?;
                                player.damage(cx, 3)?;
                                delay(cx, 2).await?;
                                player.damage(cx, 0)?;
                                player.message(cx, Some("Maybe you'll have better luck next time?"))?;
                            }
                        } else if menu == 1 {
                            player.message(cx, Some("You decide that the surface is the place for you!"))?;
                        }
                    } else {
                        player.message(cx, Some("You find nothing of significance."))?;
                        player.message(cx, Some("And it does look quite scarey."))?;
                    }
                }
            } else if (obj.get_id(cx)? == ShiloVillageObjects::BRIDGE_BLOCKADE)
                && fastrsc_java::string::equals_ignore_case(&command, "Investigate")
            {
                player.message(cx, Some("Someone has put this here to prevent access to the other side."))?;
                player.message(cx, Some("The remainder of the bridge looks even more rickety.."))?;
            } else if obj.get_id(cx)? == ShiloVillageObjects::PILE_OF_RUBBLE_TATTERED_SCROLL {
                mes(cx, &["You can see that there is something hidden behind some of the rocks."])?;
                delay(cx, 3).await?;
                mes(cx, &["Do you want to have a look?"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("It looks a bit dangerous because the ceiling doesn't look safe!"))?;
                let menu: i32 = multi_player_strs(
                    cx,
                    player,
                    &[
                        "Yes, I'll carefully move the rocks to see what's behind them.",
                        "No, I'll leave them, I don't like the look of that ceiling.",
                    ],
                )
                .await?;
                if menu == 0 {
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::TATTERED_SCROLL.id(), Some(false))? {
                        player.message(cx, Some("You see nothing here but an empty book case behind rocks."))?;
                    } else {
                        mes(cx, &["You start to slowly move the rocks to one side."])?;
                        delay(cx, 3).await?;
                        if ShiloVillageUtils::succeed(cx, player, 32)? {
                            mes(cx, &["You carefully manage to remove enough rocks to see a book shelf."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["You gingerly remove a delicate scroll from the shelf"])?;
                            delay(cx, 3).await?;
                            player.message(cx, Some("and place it carefully in your inventory."))?;
                            give(cx, Some(player), ItemId::TATTERED_SCROLL.id(), 1)?;
                            if !player.get_cache(cx)?.has_key(cx, Some("obtained_shilo_info"))? {
                                player.get_cache(cx)?.store(cx, Some("obtained_shilo_info"), true)?;
                            }
                            player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 15, true)?;
                        } else {
                            mes(cx, &["You acidently knock some rocks and the ceiling starts to cave in."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["Some rocks fall on you."])?;
                            delay(cx, 3).await?;
                            player.damage(
                                cx,
                                (((get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? as f64) * 0.1) + 1.0)
                                    as i32,
                            )?;
                            player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 5, true)?;
                        }
                    }
                } else if menu == 1 {
                    mes(cx, &["You decide to leave the rocks well alone."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("The ceiling does look a little unsafe."))?;
                }
            } else if obj.get_id(cx)? == ShiloVillageObjects::ROTTEN_GALLOWS {
                if fastrsc_java::string::equals_ignore_case(&command, "Look") {
                    mes(cx, &["You take a look at the Gallows."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["The gallows look pretty eerie."])?;
                    delay(cx, 3).await?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ZADIMUS_CORPSE.id(), Some(false))?
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                            == (-1))
                    {
                        mes(cx, &["An empty noose swings eerily in the half light of the tomb."])?;
                        delay(cx, 3).await?;
                    } else {
                        mes(cx, &["A grisly sight meets your eyes. A human corpse hangs from the noose."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["His hands have been tied behind his back."])?;
                        delay(cx, 3).await?;
                    }
                } else if fastrsc_java::string::equals_ignore_case(&command, "Search") {
                    mes(cx, &["You search the gallows."])?;
                    delay(cx, 3).await?;
                    if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ZADIMUS_CORPSE.id(), Some(false))?
                        || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)?
                            == (-1))
                    {
                        player.message(cx, Some("The gallows look pretty eerie. You search but find nothing."))?;
                    } else {
                        mes(cx, &["You find a human corpse hanging in the noose."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["It looks as if the corpse will be removed easily."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["Would you like to remove the corpse from the noose?"])?;
                        delay(cx, 3).await?;
                        let menu: i32 = multi_player_strs(
                            cx,
                            player,
                            &[
                                "I don't think so it might animate and attack me!",
                                "Yes, I may find something else on the corpse",
                            ],
                        )
                        .await?;
                        if menu == 0 {
                            mes(cx, &["You move away from the corpse quietly and slowly..."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["...you have an eerie feeling about this!"])?;
                            delay(cx, 3).await?;
                            say(cx, Some(player), None, &["** Gulp! **"]).await?;
                        } else if menu == 1 {
                            mes(
                                cx,
                                &["You gently support the frame of the skeleton and lift the skull through the noose."],
                            )?;
                            delay(cx, 3).await?;
                            mes(cx, &["You find an old sack and place the skeleton in this."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["Maybe Trufitus can give you some tips on what to do with it."])?;
                            delay(cx, 3).await?;
                            mes(cx, &["You sense that there is a spirit that needs to be put to rest."])?;
                            delay(cx, 3).await?;
                            give(cx, Some(player), ItemId::ZADIMUS_CORPSE.id(), 1)?;
                            if !player.get_cache(cx)?.has_key(cx, Some("obtained_shilo_info"))? {
                                player.get_cache(cx)?.store(cx, Some("obtained_shilo_info"), true)?;
                            }
                        }
                    }
                }
            } else if obj.get_id(cx)? == ShiloVillageObjects::CAVE_SACK {
                if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::CRUMPLED_SCROLL.id(), Some(false))? {
                    player.message(cx, Some("You find nothing in the sacks."))?;
                } else {
                    player.message(cx, Some("You find a tattatered, very ornate scroll."))?;
                    player.message(cx, Some("Which you place carefully in your inventory."))?;
                    give(cx, Some(player), ItemId::CRUMPLED_SCROLL.id(), 1)?;
                    if !player.get_cache(cx)?.has_key(cx, Some("obtained_shilo_info"))? {
                        player.get_cache(cx)?.store(cx, Some("obtained_shilo_info"), true)?;
                    }
                }
            } else if obj.get_id(cx)? == ShiloVillageObjects::WET_ROCKS {
                mes(cx, &["You see a huge waterfall blocking your path."])?;
                delay(cx, 3).await?;
                mes(cx, &["The rocks look quite perilous but you could try scale them."])?;
                delay(cx, 3).await?;
                player.message(cx, Some("Or maybe you could use something to float through the waterfall?"))?;
                let m: i32 = multi_player_strs(
                    cx,
                    player,
                    &["Yes, I'll try to climb out", "No, thanks, I'll look for another exit."],
                )
                .await?;
                if m == 0 {
                    mes(cx, &["You start searching for handholds in the slippery cave entrance..."])?;
                    delay(cx, 3).await?;
                    player.teleport(cx, 342, 3684)?;
                    if ShiloVillageUtils::succeed(cx, player, 32)? {
                        mes(cx, &["@red@*** YOU FALL ***"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You slip into the water and get washed out through the waterfall!"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You're pumelled as the thrashing water throws"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["you against the rocks..."])?;
                        delay(cx, 3).await?;
                        player.teleport(cx, 339, 808)?;
                        mes(cx, &["You are washed onto the waterfall river bank"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("barely alive!"))?;
                        player.damage(
                            cx,
                            (((get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? as f64) * 0.2) + 4.0)
                                as i32,
                        )?;
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 5, true)?;
                    } else {
                        mes(cx, &["You manage to work your way along the slippery wall"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["and avoid falling into the water below."])?;
                        delay(cx, 3).await?;
                        player.teleport(cx, 344, 808)?;
                        mes(cx, &["You make it out of the cave"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("and into the warmth of the jungle."))?;
                        player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 100, true)?;
                    }
                } else if m == 1 {
                    mes(cx, &["You decide to have another look around."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("And see if you can find a better way to get out."))?;
                }
            } else if obj.get_id(cx)? == ShiloVillageObjects::SMASHED_TABLE {
                // 698
                if fastrsc_java::string::equals_ignore_case(&command, "Examine") {
                    mes(cx, &["This table might be useful..."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("with some adjustment"))?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "Craft") {
                    mes(cx, &["You may be able to turn this delapidated table into "])?;
                    delay(cx, 3).await?;
                    mes(cx, &["something that could help you to get out of this place."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["What would you like to try and turn this table into?"])?;
                    delay(cx, 3).await?;
                    let sub: i32 = multi_player_strs(cx, player, &["A ladder", "A crude raft", "A pole vault"]).await?;
                    if sub == 0 {
                        mes(cx, &["Your experience in crafting tells you that"])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("there isn't enough wood to complete this task."))?;
                    } else if sub == 1 {
                        // WATER RAFT SCENE
                        ShiloVillageObjects::raft(cx, Some(player), 0).await?;
                    } else if sub == 2 {
                        mes(cx, &["You happily start hacking away at the table"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["But realise that you won't have enough woood to properly finish the item off!"])?;
                        delay(cx, 3).await?;
                        say(
                            cx,
                            Some(player),
                            None,
                            &["Oops! Not enough wood left to do anything else with the table!"],
                        )
                        .await?;
                        mes(cx, &["There isn't enough wood left in this table to make anything!"])?;
                        delay(cx, 3).await?;
                    }
                }
            } else if obj.get_id(cx)? == ShiloVillageObjects::PILE_OF_RUBBLE {
                mes(cx, &["You can see that there is a narrow gap through into darkness."])?;
                delay(cx, 3).await?;
                mes(cx, &["You could try to wriggle through and see where it takes you."])?;
                delay(cx, 3).await?;
                let menu: i32 =
                    multi_player_strs(cx, player, &["Yes, I'll wriggle through.", "No, I'll stay here."]).await?;
                if menu == 0 {
                    player.message(cx, Some("You manage to wriggle through the rubble"))?;
                    if (obj.get_x(cx)? == 348) && (obj.get_y(cx)? == 3708) {
                        player.teleport(cx, 356, 3667)?;
                    } else if (obj.get_x(cx)? == 357) && (obj.get_y(cx)? == 3668) {
                        player.teleport(cx, 347, 3709)?;
                    }
                    player.inc_exp(cx, skill::agility(cx)?.id(cx)?, 10, true)?;
                } else if menu == 1 {
                    player.message(cx, Some("You decide to stay where you are"))?;
                }
            } else if obj.get_id(cx)? == ShiloVillageObjects::BUMPY_DIRT {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    player.message(cx, Some("The entrance seems to have caved in."))?;
                } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? >= 2 {
                    if player.get_cache(cx)?.has_key(cx, Some("SV_DIG_BUMP"))? {
                        mes(cx, &["You see a small fissure in the granite"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["that you might just be able to crawl through."])?;
                        delay(cx, 3).await?;
                        if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIT_CANDLE.id(), Some(false))?)
                            && (!player.get_cache(cx)?.has_key(cx, Some("SV_DIG_LIT"))?)
                        {
                            player.message(cx, Some("It's very dark beyond the fissure."))?;
                        }
                        ShiloVillageUtils::bumpy_dirt_holder(cx, player).await?;
                        return Ok(());
                    }
                    if fastrsc_java::string::equals_ignore_case(&command, "Look") {
                        player.message(cx, Some("It looks as if something is buried here."))?;
                    } else if fastrsc_java::string::equals_ignore_case(&command, "Search") {
                        mes(cx, &["It looks as if something is buried here."])?;
                        delay(cx, 3).await?;
                        player.message(cx, Some("It looks quite big, you may need some tools to excavate further."))?;
                    }
                } else {
                    player.message(cx, Some("It just looks like some bumpy ground"))?;
                }
            } else if obj.get_id(cx)? == ShiloVillageObjects::SPEC_STONE {
                if fastrsc_java::string::equals_ignore_case(&command, "Look Closer") {
                    player.message(cx, Some("This stone seems to have strange markings on it"))?;
                } else if fastrsc_java::string::equals_ignore_case(&command, "Investigate") {
                    mes(cx, &["This stone seems to have strange markings on it"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Maybe Trufitus can decipher them."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["The stone is too heavy to carry"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["But the letters stand proud on a plaque"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Maybe you could seperate the plaque from the rock?"])?;
                    delay(cx, 3).await?;
                }
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for ShiloVillageObjects {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(((((((((obj.get_id(cx)? == ShiloVillageObjects::BUMPY_DIRT)
            && (item.get_catalog_id(cx)? == ItemId::SPADE.id()))
            || ((obj.get_id(cx)? == ShiloVillageObjects::BUMPY_DIRT)
                && (item.get_catalog_id(cx)? == ItemId::LIT_CANDLE.id())))
            || ((obj.get_id(cx)? == ShiloVillageObjects::BUMPY_DIRT)
                && (item.get_catalog_id(cx)? == ItemId::ROPE.id())))
            || ((obj.get_id(cx)? == ShiloVillageObjects::HILLSIDE_ENTRANCE)
                && (item.get_catalog_id(cx)? == ItemId::BONE_SHARD.id())))
            || ((obj.get_id(cx)? == ShiloVillageObjects::HILLSIDE_ENTRANCE)
                && (item.get_catalog_id(cx)? == ItemId::BONE_KEY.id())))
            || ((obj.get_id(cx)? == ShiloVillageObjects::RASH_EXIT_DOOR)
                && (item.get_catalog_id(cx)? == ItemId::BONE_KEY.id())))
            || ((obj.get_id(cx)? == ShiloVillageObjects::TOMB_DOORS)
                && (item.get_catalog_id(cx)? == ItemId::BONES.id())))
            || ((obj.get_id(cx)? == ShiloVillageObjects::SPEC_STONE)
                && (item.get_catalog_id(cx)? == ItemId::CHISEL.id())));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == ShiloVillageObjects::TOMB_DOORS) && (item.get_catalog_id(cx)? == ItemId::BONES.id())
            {
                if !ifheld(cx, player, ItemId::BONES.id(), 3)? {
                    player.message(cx, Some("You do not have enough bones for all the recesses."))?;
                } else {
                    for i in 0..3 {
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::BONES.id())?))?;
                    }
                    mes(cx, &["You fit the bones into the reccesses of the door."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["The door seems to change slightly."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Two depictions of skeletal warriors turn their heads towards you."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["They are alive!"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["The Skeletons wrench themselves free of the door."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["Stepping out of the door, with grinning teeth they push the huge doors open."])?;
                    delay(cx, 3).await?;
                    changeloc(cx, Some(obj), nn(&config(cx)?)?.scaled_game_ms(cx, 800)? as i32, 497)?;
                    player.teleport(cx, 377, 3631)?;
                    if !player.get_cache(cx)?.has_key(cx, Some("tomb_door_shilo"))? {
                        player.get_cache(cx)?.store(cx, Some("tomb_door_shilo"), true)?;
                    }
                }
            } else if (obj.get_id(cx)? == ShiloVillageObjects::RASH_EXIT_DOOR)
                && (item.get_catalog_id(cx)? == ItemId::BONE_KEY.id())
            {
                if !player.get_carried_items(cx)?.get_equipment(cx)?.has_equipped(cx, ItemId::BEADS_OF_THE_DEAD.id())? {
                    mes(cx, &["@red@You feel invisible hands starting to choke you..."])?;
                    delay(cx, 3).await?;
                    player.damage(cx, get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? / 2)?;
                }
                mes(cx, &["You insert the key into the lock and it merges with the door."])?;
                delay(cx, 3).await?;
                mes(cx, &["The doors creak open revealing bright day light."])?;
                delay(cx, 3).await?;
                player.message(cx, Some("You walk outside into the warmth of the Jungle heat."))?;
                player.teleport(cx, 350, 782)?;
                if player.get_cache(cx)?.has_key(cx, Some("tomb_door_shilo"))? {
                    player.get_cache(cx)?.remove(cx, Some("tomb_door_shilo"))?;
                }
            } else if (obj.get_id(cx)? == ShiloVillageObjects::HILLSIDE_ENTRANCE)
                && (item.get_catalog_id(cx)? == ItemId::BONE_KEY.id())
            {
                mes(cx, &["You try the key with the lock."])?;
                delay(cx, 3).await?;
                mes(cx, &["As soon as you push the key into the lock."])?;
                delay(cx, 3).await?;
                display_teleport_bubble(cx, player, 350, 782, true)?;
                delay(cx, 2).await?;
                player.message(
                    cx,
                    Some("A shimmering light dances over the doors, before you can blink, the doors creak open."),
                )?;
                player.teleport(cx, 348, 3611)?;
                delay_none(cx).await?;
                mes(cx, &["You feel a strange force pulling you inside."])?;
                delay(cx, 3).await?;
                mes(cx, &["The doors close behind you with the sound of crunching bone."])?;
                delay(cx, 3).await?;
                mes(cx, &["Before you stretches a winding tunnel blocked by an ancient gate."])?;
                delay(cx, 3).await?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == 7 {
                    player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE, 8)?;
                }
            } else if (obj.get_id(cx)? == ShiloVillageObjects::HILLSIDE_ENTRANCE)
                && (item.get_catalog_id(cx)? == ItemId::BONE_SHARD.id())
            {
                mes(cx, &["You try to use the bone shard on the lock."])?;
                delay(cx, 3).await?;
                mes(cx, &["Although it isabout the right size,"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("you find that it just doesn't fit the delicate lock mechanism."))?;
            } else if (obj.get_id(cx)? == ShiloVillageObjects::BUMPY_DIRT)
                && (item.get_catalog_id(cx)? == ItemId::ROPE.id())
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    player.message(cx, Some("The entrance seems to have caved in."))?;
                } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? >= 2 {
                    // player has not lit place on bumpy dirt
                    if !player.get_cache(cx)?.has_key(cx, Some("SV_DIG_LIT"))? {
                        player.message(cx, Some("It's too dark to see where to attach it."))?;
                    } else if !player.get_cache(cx)?.has_key(cx, Some("SV_DIG_ROPE"))? {
                        mes(cx, &["You see where to attach the rope very clearly."])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You secure it well."])?;
                        delay(cx, 3).await?;
                        // The rope may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                        if !ifheld(cx, player, ItemId::ROPE.id(), 1)? {
                            return Ok(());
                        }
                        player.message(cx, Some("A rope is already secured there"))?;
                        player.get_cache(cx)?.store(cx, Some("SV_DIG_ROPE"), true)?;
                        let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ROPE.id())?))?;
                    } else {
                        player.message(cx, Some("A rope is already secured there"))?;
                    }
                } else {
                    //possibly had other behavior
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            } else if (obj.get_id(cx)? == ShiloVillageObjects::BUMPY_DIRT)
                && (item.get_catalog_id(cx)? == ItemId::LIT_CANDLE.id())
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    player.message(cx, Some("The entrance seems to have caved in."))?;
                } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? >= 2 {
                    // player has not lit place on bumpy dirt
                    if !player.get_cache(cx)?.has_key(cx, Some("SV_DIG_LIT"))? {
                        mes(cx, &["You hold the candle to the fissure and see that"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["there is quite a large drop after you get through the hole."])?;
                        delay(cx, 3).await?;
                        // The candle may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                        if !ifheld(cx, player, ItemId::LIT_CANDLE.id(), 1)? {
                            return Ok(());
                        }
                        if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::ROPE.id(), Some(false))? {
                            player.message(cx, Some("It's a pity you don't have some rope"))?;
                        } else {
                            player.message(cx, Some("Some rope might help here"))?;
                        }
                        player.get_cache(cx)?.store(cx, Some("SV_DIG_LIT"), true)?;
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::LIT_CANDLE.id())?))?;
                    } else {
                        //what's authentic behavior here?
                        player.message(cx, Some("The spot is already lit"))?;
                    }
                } else {
                    //possibly had other behavior
                    player.message(cx, Some("Nothing interesting happens"))?;
                }
            } else if (obj.get_id(cx)? == ShiloVillageObjects::BUMPY_DIRT)
                && (item.get_catalog_id(cx)? == ItemId::SPADE.id())
            {
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? == (-1) {
                    player.message(cx, Some("The entrance seems to have caved in."))?;
                } else if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SHILO_VILLAGE)? >= 2 {
                    if !player.get_cache(cx)?.has_key(cx, Some("SV_DIG_BUMP"))? {
                        mes(cx, &["You dig a small hole and almost immediately hit granite"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["You excavate the hole a bit more and see that there is a small fissure"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["that you might just be able to crawl through."])?;
                        delay(cx, 3).await?;
                        if (!player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::LIT_CANDLE.id(), Some(false))?)
                            && (!player.get_cache(cx)?.has_key(cx, Some("SV_DIG_LIT"))?)
                        {
                            player.message(cx, Some("It's very dark beyond the fissure."))?;
                        }
                        player.get_cache(cx)?.store(cx, Some("SV_DIG_BUMP"), true)?;
                        ShiloVillageUtils::bumpy_dirt_holder(cx, player).await?;
                    } else {
                        player.message(cx, Some("You have already excavated this area."))?;
                        player.message(cx, Some("Your spade clangs against the granite"))?;
                    }
                } else {
                    mes(cx, &["You start digging..."])?;
                    delay(cx, 3).await?;
                    mes(cx, &["But without knowing what you're digging for..."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("you decide to give up."))?;
                }
            } else if (obj.get_id(cx)? == ShiloVillageObjects::SPEC_STONE)
                && (item.get_catalog_id(cx)? == ItemId::CHISEL.id())
            {
                mes(cx, &["You cleanly cut the plaque of letters away from the rock."])?;
                delay(cx, 3).await?;
                mes(cx, &["You place it carefully into your inventory."])?;
                delay(cx, 3).await?;
                give(cx, Some(player), ItemId::STONE_PLAQUE.id(), 1)?;
                player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 10, true)?;
            }
            Ok(())
        })
    }
}
// 572
