// Translated from fastrsc/content/plugins/authentic/quests/members/undergroundpass/mechanism/UndergroundPassMechanismMap1.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::model::point;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct UndergroundPassMechanismMap1 {
    me: Weak<UndergroundPassMechanismMap1>,
}
impl UndergroundPassMechanismMap1 {
    /// OBJECT IDs
    pub const OLD_BRIDGE: i32 = 726;
    pub const STALACTITE_1: i32 = 771;
    pub const STALACTITE_2: i32 = 798;
    pub const SWAMP_CROSS: i32 = 754;
    pub fn new(cx: &Cx) -> Result<Rc<UndergroundPassMechanismMap1>> {
        Ok(Rc::new_cyclic(|me| UndergroundPassMechanismMap1 { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<UndergroundPassMechanismMap1> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn has_a_bow(&self, cx: &Cx, player: Player) -> Result<bool> {
        {
            for bow in player.get_carried_items(cx)?.get_inventory(cx)?.get_items(cx)?.to_vec() {
                let bow_name: String =
                    fastrsc_java::string::to_lower_case(&nn(&bow.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?);
                if bow_name.contains("bow") {
                    return Ok(true);
                }
            }
            return Ok(false);
        }
        #[allow(unreachable_code)]
        {
            unreachable!("Java's control flow does not reach here")
        }
    }
}
impl UseInvTrigger for UndergroundPassMechanismMap1 {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        let item_arrow1: String =
            fastrsc_java::string::to_lower_case(&nn(&item1.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?);
        let item_arrow2: String =
            fastrsc_java::string::to_lower_case(&nn(&item2.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?);
        return Ok(((item1.get_catalog_id(cx)? == ItemId::DAMP_CLOTH.id()) && item_arrow2.contains("arrows"))
            || (item_arrow1.contains("arrows") && (item2.get_catalog_id(cx)? == ItemId::DAMP_CLOTH.id())));
    }
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let item_arrow1: String =
                fastrsc_java::string::to_lower_case(&nn(&item1.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?);
            let item_arrow2: String =
                fastrsc_java::string::to_lower_case(&nn(&item2.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?);
            if ((item1.get_catalog_id(cx)? == ItemId::DAMP_CLOTH.id()) && item_arrow2.contains("arrows"))
                || (item_arrow1.contains("arrows") && (item2.get_catalog_id(cx)? == ItemId::DAMP_CLOTH.id()))
            {
                let id_arrow: i32 = if item_arrow2.contains("arrows") {
                    item2.get_catalog_id(cx)?
                } else {
                    item1.get_catalog_id(cx)?
                };
                player.message(cx, Some("you wrap the damp cloth around the arrow head"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DAMP_CLOTH.id())?))?;
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, id_arrow)?))?;
                give(cx, Some(player), ItemId::ARROW.id(), 1)?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for UndergroundPassMechanismMap1 {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok(((((item.get_catalog_id(cx)? == ItemId::ARROW.id()) && (obj.get_id(cx)? == 97))
            || ((item.get_catalog_id(cx)? == ItemId::LIT_ARROW.id())
                && (obj.get_id(cx)? == UndergroundPassMechanismMap1::OLD_BRIDGE)))
            || ((item.get_catalog_id(cx)? == ItemId::ROPE.id())
                && (((obj.get_id(cx)? == UndergroundPassMechanismMap1::STALACTITE_1)
                    || (obj.get_id(cx)? == UndergroundPassMechanismMap1::STALACTITE_2))
                    || (obj.get_id(cx)? == (UndergroundPassMechanismMap1::STALACTITE_2 + 1)))))
            || ((item.get_catalog_id(cx)? == ItemId::ROCKS.id())
                && ((obj.get_id(cx)? == UndergroundPassMechanismMap1::SWAMP_CROSS) || (obj.get_id(cx)? == 795))));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (item.get_catalog_id(cx)? == ItemId::ARROW.id()) && (obj.get_id(cx)? == 97) {
                player.message(cx, Some("you light the cloth wrapped arrow head"))?;
                // The trigger's item is still carried at the plugin's first run (design §2, U178).
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ARROW.id())?))?;
                give(cx, Some(player), ItemId::LIT_ARROW.id(), 1)?;
            } else if (item.get_catalog_id(cx)? == ItemId::LIT_ARROW.id())
                && (obj.get_id(cx)? == UndergroundPassMechanismMap1::OLD_BRIDGE)
            {
                if self.has_a_bow(cx, player)? {
                    // The trigger's item is still carried at the plugin's first run (design §2, U178).
                    let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::LIT_ARROW.id())?))?;
                    if (get_current_level(cx, Some(player), skill::ranged(cx)?.id(cx)?)? < 25)
                        || ((player.get_y(cx)? != 3417) && (player.get_x(cx)? < 701))
                    {
                        mes(cx, &["you fire the lit arrow at the bridge"])?;
                        delay(cx, 3).await?;
                        mes(cx, &["it burns out and has little effect"])?;
                        delay(cx, 3).await?;
                    } else {
                        mes(cx, &["you fire your arrow at the rope supporting the bridge"])?;
                        delay(cx, 3).await?;
                        if nn(&data_conversions::get_random(cx)?)?.next_int_i32(cx, 5)? == 1 {
                            player.message(cx, Some("the arrow just misses the rope"))?;
                        } else {
                            if player
                                .get_quest_stage(cx, fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS)?
                                == 2
                            {
                                player.update_quest_stage(
                                    cx,
                                    fastrsc_content_api::api::constants::quests::UNDERGROUND_PASS,
                                    3,
                                )?;
                            }
                            mes(cx, &["the arrow impales the wooden bridge, just below the rope support"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["the rope catches alight and begins to burn"])?;
                            delay(cx, 3).await?;
                            mes(cx, &["the bridge swings down creating a walkway"])?;
                            delay(cx, 3).await?;
                            player.get_world(cx)?.replace_game_object(
                                cx,
                                Some(obj),
                                Some(GameObject::new(
                                    cx,
                                    obj.get_world(cx)?,
                                    obj.get_location(cx)?,
                                    727,
                                    obj.get_direction(cx)?,
                                    obj.get_type(cx)?,
                                )?),
                            )?;
                            player.get_world(cx)?.delayed_spawn_object(
                                cx,
                                obj.get_loc(cx)?,
                                nn(&config(cx)?)?.scaled_game_ms(cx, 10000)? as i32,
                            )?;
                            player.teleport(cx, 702, 3420)?;
                            delay(cx, 2).await?;
                            player.teleport(cx, 706, 3420)?;
                            delay_none(cx).await?;
                            player.teleport(cx, 709, 3420)?;
                            player.message(cx, Some("you rush across the bridge"))?;
                        }
                    }
                } else {
                    player.message(cx, Some("first you'll need a bow"))?;
                }
            } else if (item.get_catalog_id(cx)? == ItemId::ROPE.id())
                && (((obj.get_id(cx)? == UndergroundPassMechanismMap1::STALACTITE_1)
                    || (obj.get_id(cx)? == UndergroundPassMechanismMap1::STALACTITE_2))
                    || (obj.get_id(cx)? == (UndergroundPassMechanismMap1::STALACTITE_2 + 1)))
            {
                mes(cx, &["you lasso the rope around the stalactite"])?;
                delay(cx, 3).await?;
                mes(cx, &["and pull yourself up"])?;
                delay(cx, 3).await?;
                if obj.get_id(cx)? == UndergroundPassMechanismMap1::STALACTITE_1 {
                    player.teleport(cx, 695, 3435)?;
                } else if obj.get_id(cx)? == UndergroundPassMechanismMap1::STALACTITE_2 {
                    player.teleport(cx, 677, 3435)?;
                } else if obj.get_id(cx)? == (UndergroundPassMechanismMap1::STALACTITE_2 + 1) {
                    player.teleport(cx, 682, 3436)?;
                }
                player.message(cx, Some("you climb from stalactite to stalactite and over the rocks"))?;
            } else if (item.get_catalog_id(cx)? == ItemId::ROCKS.id())
                && (obj.get_id(cx)? == UndergroundPassMechanismMap1::SWAMP_CROSS)
            {
                mes(cx, &["you throw the rocks onto the swamp"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("and carefully tread from one to another"))?;
                // The rocks may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ROCKS.id())?))? == ((-1) as i64)
                {
                    return Ok(());
                }
                let object: GameObject =
                    GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, 697, 3441)?), 774, 2, 0)?;
                player.get_world(cx)?.register_game_object(cx, Some(object))?;
                player.get_world(cx)?.delayed_remove_object(
                    cx,
                    object,
                    nn(&config(cx)?)?.scaled_game_ms(cx, 10000)? as i32,
                )?;
                if player.get_x(cx)? <= 695 {
                    player.teleport(cx, 698, 3441)?;
                    delay(cx, 2).await?;
                    player.teleport(cx, 700, 3441)?;
                } else {
                    player.teleport(cx, 698, 3441)?;
                    delay(cx, 2).await?;
                    player.teleport(cx, 695, 3441)?;
                }
            } else if (item.get_catalog_id(cx)? == ItemId::ROCKS.id()) && (obj.get_id(cx)? == 795) {
                mes(cx, &["you throw the rocks onto the swamp"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("and carefully tread from one to another"))?;
                // The rocks may be gone by the end of the wait, a deliberate deviation (design §2, U182).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ROCKS.id())?))? == ((-1) as i64)
                {
                    return Ok(());
                }
                let object: GameObject =
                    GameObject::new(cx, player.get_world(cx)?, Some(point::location(cx, 714, 3418)?), 774, 0, 0)?;
                player.get_world(cx)?.register_game_object(cx, Some(object))?;
                player.get_world(cx)?.delayed_remove_object(
                    cx,
                    object,
                    nn(&config(cx)?)?.scaled_game_ms(cx, 10000)? as i32,
                )?;
                if player.get_y(cx)? >= 3418 {
                    player.teleport(cx, 715, 3416)?;
                } else {
                    player.teleport(cx, 713, 3420)?;
                }
            }
            Ok(())
        })
    }
}
