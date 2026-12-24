// Translated from fastrsc/content/plugins/authentic/misc/Cannon.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::event::rsc::impl_::projectile::fire_cannon_event::FireCannonEvent;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Cannon {
    me: Weak<Cannon>,
}
impl Cannon {
    pub const CANNON_OBJECT_IDS: &'static [i32] = &[946, 947, 948, 943];
    pub fn new(cx: &Cx) -> Result<Rc<Cannon>> {
        Ok(Rc::new_cyclic(|me| Cannon { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Cannon> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn pickup_base(&self, cx: &Cx, player: Player, object: GameObject) -> Result<()> {
        player.message(cx, Some("you pick up the cannon"))?;
        player.message(cx, Some("it's really heavy"))?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new_i32_i32(cx, ItemId::DWARF_CANNON_BASE.id(), 1)?))?;
        player.get_world(cx)?.unregister_game_object(cx, Some(object))?;
        if player.get_cache(cx)?.has_key(cx, Some("has_cannon"))? {
            player.get_cache(cx)?.remove(cx, Some("has_cannon"))?;
            player.get_cache(cx)?.remove(cx, Some("cannon_stage"))?;
            player.get_cache(cx)?.remove(cx, Some("cannon_x"))?;
            player.get_cache(cx)?.remove(cx, Some("cannon_y"))?;
        }
        Ok(())
    }
    pub fn pickup_stand(&self, cx: &Cx, player: Player, object: GameObject) -> Result<()> {
        player.message(cx, Some("you pick up the cannon"))?;
        player.message(cx, Some("it's really heavy"))?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new_i32_i32(cx, ItemId::DWARF_CANNON_BASE.id(), 1)?))?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new_i32_i32(cx, ItemId::DWARF_CANNON_STAND.id(), 1)?))?;
        player.get_world(cx)?.unregister_game_object(cx, Some(object))?;
        if player.get_cache(cx)?.has_key(cx, Some("has_cannon"))? {
            player.get_cache(cx)?.remove(cx, Some("has_cannon"))?;
            player.get_cache(cx)?.remove(cx, Some("cannon_stage"))?;
            player.get_cache(cx)?.remove(cx, Some("cannon_x"))?;
            player.get_cache(cx)?.remove(cx, Some("cannon_y"))?;
        }
        Ok(())
    }
    pub fn pickup_barrels(&self, cx: &Cx, player: Player, object: GameObject) -> Result<()> {
        player.message(cx, Some("you pick up the cannon base"))?;
        player.message(cx, Some("it's really heavy"))?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new_i32_i32(cx, ItemId::DWARF_CANNON_BASE.id(), 1)?))?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new_i32_i32(cx, ItemId::DWARF_CANNON_STAND.id(), 1)?))?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new_i32_i32(cx, ItemId::DWARF_CANNON_BARRELS.id(), 1)?))?;
        player.get_world(cx)?.unregister_game_object(cx, Some(object))?;
        if player.get_cache(cx)?.has_key(cx, Some("has_cannon"))? {
            player.get_cache(cx)?.remove(cx, Some("has_cannon"))?;
            player.get_cache(cx)?.remove(cx, Some("cannon_stage"))?;
            player.get_cache(cx)?.remove(cx, Some("cannon_x"))?;
            player.get_cache(cx)?.remove(cx, Some("cannon_y"))?;
        }
        Ok(())
    }
    pub fn pickup_cannon(&self, cx: &Cx, player: Player, object: GameObject) -> Result<()> {
        player.message(cx, Some("you pick up the cannon"))?;
        player.message(cx, Some("it's really heavy"))?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new_i32_i32(cx, ItemId::DWARF_CANNON_BASE.id(), 1)?))?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new_i32_i32(cx, ItemId::DWARF_CANNON_STAND.id(), 1)?))?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new_i32_i32(cx, ItemId::DWARF_CANNON_BARRELS.id(), 1)?))?;
        let _ = player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .add(cx, Some(Item::new_i32_i32(cx, ItemId::DWARF_CANNON_FURNACE.id(), 1)?))?;
        player.get_world(cx)?.unregister_game_object(cx, Some(object))?;
        if player.get_cache(cx)?.has_key(cx, Some("has_cannon"))? {
            player.get_cache(cx)?.remove(cx, Some("has_cannon"))?;
            player.get_cache(cx)?.remove(cx, Some("cannon_x"))?;
            player.get_cache(cx)?.remove(cx, Some("cannon_y"))?;
        }
        Ok(())
    }
    pub async fn handle_base(&self, cx: &Cx, player: Player, item: Item, command: String) -> Result<()> {
        if fastrsc_java::string::equals_ignore_case(&command, "set down") {
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::DWARF_CANNON)? != (-1) {
                player.message(cx, Some("you can't set up this cannon..."))?;
                delay(cx, 3).await?;
                player.message(cx, Some("...you need to complete the dwarf cannon quest"))?;
                return Ok(());
            }
            if nn(&player.get_location(cx)?)?.in_dwarf_area(cx)? {
                player.message(cx, Some("it is not permitted to set up a cannon..."))?;
                delay(cx, 3).await?;
                player.message(cx, Some("...this close to the dwarf black guard"))?;
                return Ok(());
            }
            if player.get_cache(cx)?.has_key(cx, Some("has_cannon"))? {
                player.message(cx, Some("you cannot construct more than one cannon at a time..."))?;
                delay(cx, 3).await?;
                player.message(cx, Some("if you have lost your cannon ..."))?;
                delay(cx, 3).await?;
                player.message(cx, Some("...go and see the dwarf cannon engineer"))?;
                return Ok(());
            }
            if nn(&player.get_view_area(cx)?)?.get_game_object_point(cx, player.get_location(cx)?)?.is_some() {
                player.message(cx, Some("you can't set up the cannon here"))?;
                return Ok(());
            }
            // no cannon in KBD lair; most likely authentic, but no direct proof.
            if nn(&player.get_location(cx)?)?.in_bounds(cx, 562, 3314, 572, 3332)? {
                player.message(cx, Some("you can't set up the cannon here"))?;
                return Ok(());
            }
            player.reset_path(cx)?;
            player.message(cx, Some("you place the cannon base on the ground"))?;
            delay(cx, 3).await?;
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DWARF_CANNON_BASE.id())?))?
                == ((-1) as i64)
            {
                return Ok(());
            }
            let cannon_base: GameObject = GameObject::new_world_point_i32_i32_i32_str(
                cx,
                player.get_world(cx)?,
                player.get_location(cx)?,
                Arr::of(Cannon::CANNON_OBJECT_IDS).get(0)?,
                0,
                0,
                Some(&player.get_username(cx)?),
            )?;
            player.get_world(cx)?.register_game_object(cx, Some(cannon_base))?;
            player.get_cache(cx)?.store(cx, Some("has_cannon"), true)?;
            player.get_cache(cx)?.set(cx, "cannon_x", cannon_base.get_x(cx)?)?;
            player.get_cache(cx)?.set(cx, "cannon_y", cannon_base.get_y(cx)?)?;
            player.get_cache(cx)?.set(cx, "cannon_stage", 1)?;
        }
        Ok(())
    }
    pub fn add_cannon_stand(&self, cx: &Cx, player: Player, item: Item, object: GameObject) -> Result<()> {
        if (item.get_catalog_id(cx)? == ItemId::DWARF_CANNON_STAND.id()) && (object.get_id(cx)? == 946) {
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DWARF_CANNON_STAND.id())?))?
                == ((-1) as i64)
            {
                return Ok(());
            }
            player.message(cx, Some("you add the stand"))?;
            player.get_cache(cx)?.set(cx, "cannon_stage", 2)?;
            player.get_world(cx)?.unregister_game_object(cx, Some(object))?;
            let cannon_stand: GameObject = GameObject::new_world_point_i32_i32_i32_str(
                cx,
                player.get_world(cx)?,
                object.get_location(cx)?,
                Arr::of(Cannon::CANNON_OBJECT_IDS).get(1)?,
                0,
                0,
                Some(&player.get_username(cx)?),
            )?;
            player.get_world(cx)?.register_game_object(cx, Some(cannon_stand))?;
        } else {
            player.message(cx, Some("these parts don't seem to fit together"))?;
        }
        Ok(())
    }
    pub fn add_cannon_barrels(&self, cx: &Cx, player: Player, item: Item, object: GameObject) -> Result<()> {
        if (item.get_catalog_id(cx)? == ItemId::DWARF_CANNON_BARRELS.id()) && (object.get_id(cx)? == 947) {
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DWARF_CANNON_BARRELS.id())?))?
                == ((-1) as i64)
            {
                return Ok(());
            }
            player.message(cx, Some("you add the barrels"))?;
            player.get_world(cx)?.unregister_game_object(cx, Some(object))?;
            let cannon_barrels: GameObject = GameObject::new_world_point_i32_i32_i32_str(
                cx,
                player.get_world(cx)?,
                object.get_location(cx)?,
                Arr::of(Cannon::CANNON_OBJECT_IDS).get(2)?,
                0,
                0,
                Some(&player.get_username(cx)?),
            )?;
            player.get_world(cx)?.register_game_object(cx, Some(cannon_barrels))?;
            player.get_cache(cx)?.set(cx, "cannon_stage", 3)?;
        } else {
            player.message(cx, Some("these parts don't seem to fit together"))?;
        }
        Ok(())
    }
    pub fn add_cannon_furnace(&self, cx: &Cx, player: Player, item: Item, object: GameObject) -> Result<()> {
        if (item.get_catalog_id(cx)? == ItemId::DWARF_CANNON_FURNACE.id()) && (object.get_id(cx)? == 948) {
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::DWARF_CANNON_FURNACE.id())?))?
                == ((-1) as i64)
            {
                return Ok(());
            }
            player.message(cx, Some("you add the furnace"))?;
            player.get_world(cx)?.unregister_game_object(cx, Some(object))?;
            let cannon_furnace: GameObject = GameObject::new_world_point_i32_i32_i32_str(
                cx,
                player.get_world(cx)?,
                object.get_location(cx)?,
                Arr::of(Cannon::CANNON_OBJECT_IDS).get(3)?,
                0,
                0,
                Some(&player.get_username(cx)?),
            )?;
            player.get_world(cx)?.register_game_object(cx, Some(cannon_furnace))?;
            player.get_cache(cx)?.set(cx, "cannon_stage", 4)?;
        } else {
            player.message(cx, Some("these parts don't seem to fit together"))?;
        }
        Ok(())
    }
    pub fn handle_fire(&self, cx: &Cx, player: Player) -> Result<()> {
        if !player
            .get_carried_items(cx)?
            .get_inventory(cx)?
            .contains(cx, Item::new(cx, ItemId::MULTI_CANNON_BALL.id())?)?
        {
            player.message(cx, Some("you're out of ammo"))?;
            return Ok(());
        } else if player.is_cannon_event_active(cx)? {
            return Ok(());
        }
        let cannon_event: FireCannonEvent = FireCannonEvent::new(cx, player.get_world(cx)?, player)?;
        player.set_cannon_event(cx, cannon_event)?;
        player.get_world(cx)?.get_server(cx)?.get_game_event_handler(cx)?.add(cx, Some(cannon_event.into()))?;
        Ok(())
    }
}
impl OpInvTrigger for Cannon {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::DWARF_CANNON_BASE.id());
    }
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::DWARF_CANNON_BASE.id() {
                self.handle_base(cx, player, item, command.clone()).await?;
            }
            Ok(())
        })
    }
}
impl OpLocTrigger for Cannon {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        if (obj.get_id(cx)? == 943) && (!fastrsc_java::string::equals_ignore_case(&command, "fire")) {
            return Ok(true);
        } else if (obj.get_id(cx)? == 943) && fastrsc_java::string::equals_ignore_case(&command, "fire") {
            return Ok(true);
        } else if obj.get_id(cx)? == 946 {
            return Ok(true);
        } else if obj.get_id(cx)? == 947 {
            return Ok(true);
        } else {
            return Ok(obj.get_id(cx)? == 948);
        }
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if in_array_object_objects(
                cx,
                Obj::from(obj.get_id(cx)?),
                &[Obj::from(946), Obj::from(947), Obj::from(948), Obj::from(943)],
            )? && (!(nn(&obj.get_owner(cx)?)? == player.get_username(cx)?.as_str()))
            {
                if !fastrsc_java::string::equals_ignore_case(&command, "fire") {
                    player.message(cx, Some("you can't pick that up, the owners still around"))?;
                } else {
                    player.message(cx, Some("you can't fire this cannon..."))?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("...it doesn't belong to you"))?;
                }
            } else if (!fastrsc_java::string::equals_ignore_case(&command, "fire"))
                && (player.get_fatigue(cx)? >= player.max_fatigue(cx)?)
            {
                player.message(cx, Some("you arms are too tired to pick it up"))?;
            } else if obj.get_id(cx)? == 946 {
                self.pickup_base(cx, player, obj)?;
            } else if obj.get_id(cx)? == 947 {
                self.pickup_stand(cx, player, obj)?;
            } else if obj.get_id(cx)? == 948 {
                self.pickup_barrels(cx, player, obj)?;
            } else if (obj.get_id(cx)? == 943) && (!fastrsc_java::string::equals_ignore_case(&command, "fire")) {
                self.pickup_cannon(cx, player, obj)?;
            } else if (obj.get_id(cx)? == 943) && fastrsc_java::string::equals_ignore_case(&command, "fire") {
                self.handle_fire(cx, player)?;
            }
            Ok(())
        })
    }
}
impl UseLocTrigger for Cannon {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        if obj.get_id(cx)? == 946 {
            return Ok(true);
        }
        if obj.get_id(cx)? == 947 {
            return Ok(true);
        }
        if obj.get_id(cx)? == 948 {
            return Ok(true);
        }
        return Ok((obj.get_id(cx)? == 943) && (item.get_catalog_id(cx)? == ItemId::MULTI_CANNON_BALL.id()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 946 {
                if !(nn(&obj.get_owner(cx)?)? == player.get_username(cx)?.as_str()) {
                    player.message(cx, Some("you can only add this stand to your own base"))?;
                    return Ok(());
                }
                self.add_cannon_stand(cx, player, item, obj)?;
            }
            if obj.get_id(cx)? == 947 {
                if !(nn(&obj.get_owner(cx)?)? == player.get_username(cx)?.as_str()) {
                    player.message(cx, Some("you can only add the barrels to your own cannon"))?;
                    return Ok(());
                }
                self.add_cannon_barrels(cx, player, item, obj)?;
            }
            if obj.get_id(cx)? == 948 {
                if !(nn(&obj.get_owner(cx)?)? == player.get_username(cx)?.as_str()) {
                    player.message(cx, Some("you can only add the furnace to your own cannon"))?;
                    return Ok(());
                }
                self.add_cannon_furnace(cx, player, item, obj)?;
            }
            if (obj.get_id(cx)? == 943) && (item.get_catalog_id(cx)? == ItemId::MULTI_CANNON_BALL.id()) {
                player.message(cx, Some("the cannon loads automatically"))?;
            }
            Ok(())
        })
    }
}
// Cannon Base
// Cannon Stand
// Cannon Barrels
// Complete Cannon
/* *
 * Cannon cache values:
 * x, y location.
 * cannon_stage - 1-4 depending on how many parts have been added.
 */
