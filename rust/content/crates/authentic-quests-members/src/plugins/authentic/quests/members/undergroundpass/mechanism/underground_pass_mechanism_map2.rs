// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap2.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::authentic::quests::members::undergroundpass::obstacles::underground_pass_obstacles_map2::UndergroundPassObstaclesMap2;
use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addloc;
use fastrsc_content_api::api::plugins::functions::at_quest_stages;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delloc;
use fastrsc_content_api::api::plugins::functions::display_teleport_bubble;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::in_array;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassMechanismMap2 {
    me: Weak<UndergroundPassMechanismMap2>,
}
impl UndergroundPassMechanismMap2 {
    /// ITEMS_TO_FLAMES: Unicorn horn, coat of arms red and blue.
    pub const ITEMS_TO_FLAMES: &'static [i32] =
        &[ItemId::UNDERGROUND_PASS_UNICORN_HORN.id(), ItemId::COAT_OF_ARMS_RED.id(), ItemId::COAT_OF_ARMS_BLUE.id()];
    /// OBJECT IDs
    pub const BOULDER: i32 = 867;
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassMechanismMap2>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassMechanismMap2 { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassMechanismMap2> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl UseLocTrigger for UndergroundPassMechanismMap2 {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((((((obj.get_id(cx)? == UndergroundPassObstaclesMap2::WALL_GRILL_EAST)
            && (item.get_catalog_id(cx)? == ItemId::ROPE.id()))
            || ((obj.get_id(cx)? == UndergroundPassObstaclesMap2::PASSAGE)
                && (item.get_catalog_id(cx)? == ItemId::PLANK.id())))
            || ((obj.get_id(cx)? == UndergroundPassMechanismMap2::BOULDER)
                && (item.get_catalog_id(cx)? == ItemId::RAILING.id())))
            || ((obj.get_id(cx)? == UndergroundPassObstaclesMap2::FLAMES_OF_ZAMORAK)
                && in_array(
                    cx,
                    item.get_catalog_id(cx)?,
                    Some(Arr::of(UndergroundPassMechanismMap2::ITEMS_TO_FLAMES)),
                )?))
            || ((obj.get_id(cx)? == UndergroundPassObstaclesMap2::FLAMES_OF_ZAMORAK)
                && (item.get_catalog_id(cx)? == ItemId::STAFF_OF_IBAN.id())));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == UndergroundPassObstaclesMap2::WALL_GRILL_EAST)
                && (item.get_catalog_id(cx)? == ItemId::ROPE.id())
            {
                if (player.get_x(cx)? == 763) && (player.get_y(cx)? == 3463) {
                    player.message(cx, Some("you can't reach the grill from here"))?;
                } else {
                    mes(cx, &["you tie the rope to the grill..."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("..and poke it through to the otherside"))?;
                    if !player.get_cache(cx)?.has_key(cx, Some("rope_wall_grill"))? {
                        player.get_cache(cx)?.store(cx, Some("rope_wall_grill"), true)?;
                    }
                }
            } else if (item.get_catalog_id(cx)? == ItemId::PLANK.id())
                && (obj.get_id(cx)? == UndergroundPassObstaclesMap2::PASSAGE)
            {
                player.message(cx, Some("you carefully place the planks over the pressure triggers"))?;
                player.message(cx, Some("you walk across the wooden planks"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PLANK.id())?))?;
                player.teleport(cx, 735, 3489)?;
                delay(cx, 2).await?;
                if obj.get_x(cx)? == 737 {
                    player.teleport(cx, 732, 3489)?;
                } else if obj.get_x(cx)? == 733 {
                    player.teleport(cx, 738, 3489)?;
                }
            } else if (obj.get_id(cx)? == UndergroundPassMechanismMap2::BOULDER)
                && (item.get_catalog_id(cx)? == ItemId::RAILING.id())
            {
                mes(cx, &["you use the pole as leverage..."])?;
                delay(cx, 3).await?;
                mes(cx, &["..and tip the bolder onto its side"])?;
                delay(cx, 3).await?;
                delloc(cx, Some(obj))?;
                addloc(cx, obj.get_world(cx)?, obj.get_loc(cx)?, nn(&config(cx)?)?.scaled_game_ms(cx, 5000)? as i32)?;
                player.message(cx, Some("it tumbles down the slope"))?;
                if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)? == 3 {
                    player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS, 4)?;
                }
            } else if (obj.get_id(cx)? == UndergroundPassObstaclesMap2::FLAMES_OF_ZAMORAK)
                && in_array(cx, item.get_catalog_id(cx)?, Some(Arr::of(UndergroundPassMechanismMap2::ITEMS_TO_FLAMES)))?
            {
                mes(
                    cx,
                    &[format!(
                        "you throw the {} into the flames",
                        fastrsc_java::string::to_lower_case(
                            &nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                        )
                    )
                    .as_str()],
                )?;
                delay(cx, 3).await?;
                // The item may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                if !ifheld(cx, player, item.get_catalog_id(cx)?, 1)? {
                    return Ok(());
                }
                if !at_quest_stages(
                    cx,
                    player,
                    fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS,
                    &[7, 8, -1],
                )? {
                    if (!player.get_cache(cx)?.has_key(cx, Some("flames_of_zamorak1"))?)
                        && (item.get_catalog_id(cx)? == ItemId::UNDERGROUND_PASS_UNICORN_HORN.id())
                    {
                        player.get_cache(cx)?.store(cx, Some("flames_of_zamorak1"), true)?;
                    }
                    if (!player.get_cache(cx)?.has_key(cx, Some("flames_of_zamorak2"))?)
                        && (item.get_catalog_id(cx)? == ItemId::COAT_OF_ARMS_RED.id())
                    {
                        player.get_cache(cx)?.store(cx, Some("flames_of_zamorak2"), true)?;
                    }
                    let mut stage: i32 = 0;
                    if item.get_catalog_id(cx)? == ItemId::COAT_OF_ARMS_BLUE.id() {
                        if !player.get_cache(cx)?.has_key(cx, Some("flames_of_zamorak3"))? {
                            player.get_cache(cx)?.set(cx, "flames_of_zamorak3", 1)?;
                        } else {
                            stage = player.get_cache(cx)?.get_int(cx, "flames_of_zamorak3")?;
                            if stage < 2 {
                                player.get_cache(cx)?.set(cx, "flames_of_zamorak3", stage + 1)?;
                            }
                        }
                    }
                }
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?;
                player.message(cx, Some("you hear a howl in the distance"))?;
            } else if (obj.get_id(cx)? == UndergroundPassObstaclesMap2::FLAMES_OF_ZAMORAK)
                && (item.get_catalog_id(cx)? == ItemId::STAFF_OF_IBAN.id())
            {
                mes(cx, &["you hold the staff above the well"])?;
                display_teleport_bubble(cx, player, player.get_x(cx)?, player.get_y(cx)?, true)?;
                player.message(cx, Some("and feel the power of zamorak flow through you"))?;
                player.get_cache(cx)?.set(cx, "Iban blast_casts", 25)?;
            }
            Ok(())
        })
    }
}
