// Translated from fastrsc/content/plugins/shared/DropObject.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::appearance_id::AppearanceId;
use fastrsc_content_api::api::database::impl_::mysql::queries::logging::generic_log::GenericLog;
use fastrsc_content_api::api::external::item_definition::ItemDefinition;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct DropObject {
    me: Weak<DropObject>,
}
impl DropObject {
    pub fn new(cx: &Cx) -> Result<Rc<DropObject>> {
        Ok(Rc::new_cyclic(|me| DropObject { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DropObject> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn batch_drop(
        cx: &Cx,
        player: Player,
        mut item: Option<Item>,
        from_inventory: bool,
        mut amount_to_drop: i32,
        total_to_drop: i32,
        inv_index: i32,
    ) -> Result<()> {
        let mut search_item: Option<Item> = None;
        let mut found: bool = false;
        if from_inventory {
            if (inv_index >= 0) && (inv_index < player.get_carried_items(cx)?.get_inventory(cx)?.size(cx)?) {
                // search inventory using specified index
                search_item = player.get_carried_items(cx)?.get_inventory(cx)?.get(cx, inv_index)?;
                if nn(&search_item)?.equals(cx, Obj::from(item))? {
                    item = search_item;
                    found = true;
                }
            }
            if !found {
                // Grab the last item by the ID we are trying to drop when batching.
                item = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                    cx,
                    player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                        cx,
                        nn(&item)?.get_catalog_id(cx)?,
                        Some(nn(&item)?.get_noted(cx)?),
                    )?,
                )?;
            }
        } else {
            item = player.get_carried_items(cx)?.get_equipment(cx)?.get(
                cx,
                player
                    .get_carried_items(cx)?
                    .get_equipment(cx)?
                    .search_equipment_for_item(cx, nn(&item)?.get_catalog_id(cx)?)?,
            )?;
        }
        if item.is_none() {
            player.message(cx, Some("You don't have the entered amount to drop"))?;
            return Ok(());
        }
        let mut removing_this_iteration: i32 = 1;
        if from_inventory {
            // Stacks or notes need to check their amount compared to the amount to drop.
            if nn(&item)?.get_amount(cx)? > 1 {
                removing_this_iteration = amount_to_drop.min(nn(&item)?.get_amount(cx)?);
            }
            if nn(&item)?.get_item_id(cx)? != ((-1) as i64) {
                let _ = player.get_carried_items(cx)?.remove(
                    cx,
                    Some(Item::new_i32_i32_bool_i64(
                        cx,
                        nn(&item)?.get_catalog_id(cx)?,
                        removing_this_iteration,
                        nn(&item)?.get_noted(cx)?,
                        nn(&item)?.get_item_id(cx)?,
                    )?),
                )?;
            } else {
                let _ = player.get_carried_items(cx)?.remove(
                    cx,
                    Some(Item::new_i32_i32_bool(
                        cx,
                        nn(&item)?.get_catalog_id(cx)?,
                        removing_this_iteration,
                        nn(&item)?.get_noted(cx)?,
                    )?),
                )?;
            }
            amount_to_drop -= removing_this_iteration;
        } else {
            let slot: i32 = player
                .get_carried_items(cx)?
                .get_equipment(cx)?
                .search_equipment_for_item(cx, nn(&item)?.get_catalog_id(cx)?)?;
            if slot == (-1) {
                return Ok(());
            }
            // Always remove all when from equipment.
            removing_this_iteration = nn(&item)?.get_amount(cx)?;
            let _ = player.get_carried_items(cx)?.get_equipment(cx)?.remove(cx, item, removing_this_iteration)?;
            action_sender::send_equipment_stats(cx, player)?;
            let item_def: Option<ItemDefinition> = nn(&item)?.get_def(cx, player.get_world(cx)?)?;
            let appearance: AppearanceId = AppearanceId::get_by_id(cx, nn(&item_def)?.get_appearance_id(cx)?)?;
            if (nn(&item_def)?.get_wield_position(cx)? < 12)
                || ((nn(&item_def)?.get_wield_position(cx)? == AppearanceId::SLOT_MORPHING_RING)
                    && (appearance.id() != AppearanceId::NOTHING.id()))
            {
                player.update_worn_items_i32_i32(
                    cx,
                    nn(&item_def)?.get_wield_position(cx)?,
                    player
                        .get_settings(cx)?
                        .get_appearance(cx)?
                        .get_sprite(cx, nn(&item_def)?.get_wield_position(cx)?)?,
                )?;
            }
            amount_to_drop = 0;
        }
        let ground_item: GroundItem = GroundItem::new_world_i32_i32_i32_i32_player_bool(
            cx,
            player.get_world(cx)?,
            nn(&item)?.get_catalog_id(cx)?,
            player.get_x(cx)?,
            player.get_y(cx)?,
            removing_this_iteration,
            Some(player),
            nn(&item)?.get_noted(cx)?,
        )?;
        action_sender::send_sound(cx, player, Some("dropobject"))?;
        if player
            .get_world(cx)?
            .get_player(cx, data_conversions::username_to_hash(cx, Some(&player.get_username(cx)?))?)?
            .is_none()
        {
            return Ok(());
        }
        player.get_world(cx)?.register_item_ground_item_i32(cx, ground_item, nn(&config(cx)?)?.game_tick(cx)? * 300)?;
        player.get_world(cx)?.get_server(cx)?.get_game_logger(cx)?.add_query(
            cx,
            GenericLog::new(
                cx,
                player.get_world(cx)?,
                Some(player),
                &format!(
                    "{} dropped {} x{} at {}",
                    player.get_username(cx)?,
                    nn(&nn(&item)?.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?,
                    data_conversions::number_format(cx, ground_item.get_amount(cx)?)?,
                    nn(&player.get_location(cx)?)?.to_string(cx)?
                ),
            )?
            .into(),
        )?;
        // Display the Dropping x/y message only if we want batching,
        // we're dropping more than one item, and the item isn't a stack.
        if (nn(&config(cx)?)?.batch_progression(cx)? && (total_to_drop > 1)) && (removing_this_iteration == 1) {
            player.message(
                cx,
                Some(&format!(
                    "Dropping {}/{} {}",
                    (total_to_drop - amount_to_drop),
                    total_to_drop,
                    nn(&player
                        .get_world(cx)?
                        .get_server(cx)?
                        .get_entity_handler(cx)?
                        .get_item_def(cx, nn(&item)?.get_catalog_id(cx)?)?)?
                    .get_name(cx)?
                )),
            )?;
        }
        // Repeat
        if (!ifinterrupted(cx)?) && (amount_to_drop > 0) {
            delay_none(cx).await?;
            Box::pin(DropObject::batch_drop(cx, player, item, from_inventory, amount_to_drop, total_to_drop, -1))
                .await?;
        }
        Ok(())
    }
}
