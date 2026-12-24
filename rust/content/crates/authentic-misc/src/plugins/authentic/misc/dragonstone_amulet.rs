// Translated from fastrsc/content/plugins/authentic/misc/DragonstoneAmulet.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::external::item_definition::ItemDefinition;
use fastrsc_content_api::api::model::container::carried_items::CarriedItems;
use fastrsc_content_api::api::model::container::equipment::Equipment;
use fastrsc_content_api::api::model::container::inventory::Inventory;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_loc_trigger::UseLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct DragonstoneAmulet {
    me: Weak<DragonstoneAmulet>,
}
impl DragonstoneAmulet {
    pub const FOUNTAIN_OF_HEROES: i32 = 282;
    pub fn new(cx: &Cx) -> Result<Rc<DragonstoneAmulet>> {
        Ok(Rc::new_cyclic(|me| DragonstoneAmulet { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DragonstoneAmulet> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn batch_amulet_charge(&self, cx: &Cx, player: Player, mut item: Option<Item>) -> Result<()> {
        let inventory: Inventory = player.get_carried_items(cx)?.get_inventory(cx)?;
        item = inventory.get(cx, inventory.get_last_index_by_id(cx, nn(&item)?.get_catalog_id(cx)?, Some(false))?)?;
        player.message(cx, Some("You dip the amulet in the fountain"))?;
        delay(cx, 2).await?;
        if player.get_carried_items(cx)?.remove(cx, item)? != ((-1) as i64) {
            let _ = inventory.add(cx, Some(Item::new(cx, ItemId::CHARGED_DRAGONSTONE_AMULET.id())?))?;
        }
        mes(cx, &["You feel more power emanating from it than before"])?;
        delay(cx, 3).await?;
        mes(cx, &["you can now rub this amulet to teleport"])?;
        delay(cx, 3).await?;
        mes(cx, &["Though using it to much means you will need to recharge it"])?;
        delay(cx, 3).await?;
        player.message(cx, Some("It now also means you can find more gems when mining"))?;
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.batch_amulet_charge(cx, player, item)).await?;
        }
        Ok(())
    }
}
impl OpInvTrigger for DragonstoneAmulet {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::CHARGED_DRAGONSTONE_AMULET.id());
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
            if item.get_catalog_id(cx)? != ItemId::CHARGED_DRAGONSTONE_AMULET.id() {
                return Ok(());
            }
            let mut charges_remaining: i32 = -1;
            player.message(cx, Some("You rub the amulet"))?;
            delay_none(cx).await?;
            if nn(&config(cx)?)?.improved_item_object_names(cx)? {
                if !player.get_cache(cx)?.has_key(cx, Some("charged_ds_amulet"))? {
                    charges_remaining = 4;
                } else {
                    charges_remaining = 4 - player.get_cache(cx)?.get_int(cx, "charged_ds_amulet")?;
                }
                mes(
                    cx,
                    &[format!(
                        "Your amulet has {}{} remaining.",
                        charges_remaining,
                        (if charges_remaining == 1 { " charge".to_string() } else { " charges".to_string() })
                    )
                    .as_str()],
                )?;
                delay_none(cx).await?;
            }
            player.message(cx, Some("Where would you like to teleport to?"))?;
            let menu_options: Arr<Option<String>> = arr![
                Some("Edgeville".to_string()),
                Some("Karamja".to_string()),
                Some("Draynor village".to_string()),
                Some("Al Kharid".to_string()),
                Some("Nowhere".to_string()),
            ];
            let menu_option: i32 = multi_player_strs(cx, player, &menu_options.to_vec()).await?; // Show menu and wait for selection
            if (menu_option < 0) || (menu_option >= menu_options.len()) {
                return Ok(());
            }
            if (((nn(&player.get_location(cx)?)?.wilderness_level(cx)?
                >= fastrsc_content_api::api::constants::constants::GLORY_TELEPORT_LIMIT)
                || nn(&player.get_location(cx)?)?.is_in_fisher_king_realm(cx)?)
                || nn(&player.get_location(cx)?)?.is_inside_grand_tree_ground(cx)?)
                || (nn(&player.get_location(cx)?)?.in_mod_room(cx)? && (!player.is_admin(cx)?))
            {
                player.message(cx, Some("A mysterious force blocks your teleport!"))?;
                player.message(cx, Some("You can't use this teleport after level 30 wilderness"))?;
                return Ok(());
            }
            if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::ANA_IN_A_BARREL.id())? > 0 {
                mes(cx, &["You can't teleport while holding Ana,"])?;
                delay(cx, 3).await?;
                mes(cx, &["It's just too difficult to concentrate."])?;
                delay(cx, 3).await?;
                return Ok(());
            }
            if menu_option == 4 {
                // Nowhere
                player.message(cx, Some("Nothing interesting happens"))?;
                return Ok(());
            }
            let carried_items: CarriedItems = player.get_carried_items(cx)?;
            if nn(&player.get_location(cx)?)?.in_karamja(cx)?
                && carried_items.has_catalog_id_i32(cx, ItemId::KARAMJA_RUM.id())?
            {
                let karamja_rum: Item = Item::new(cx, ItemId::KARAMJA_RUM.id())?;
                loop {
                    if carried_items.remove(cx, Some(karamja_rum))? == ((-1) as i64) {
                        break;
                    }
                    if !(carried_items.has_catalog_id_i32(cx, ItemId::KARAMJA_RUM.id())?) {
                        break;
                    }
                }
            }
            if carried_items.has_catalog_id_i32(cx, ItemId::PLAGUE_SAMPLE.id())? {
                player.message(cx, Some("the plague sample is too delicate..."))?;
                player.message(cx, Some("it disintegrates in the crossing"))?;
                let plague_sample: Item = Item::new(cx, ItemId::PLAGUE_SAMPLE.id())?;
                loop {
                    if carried_items.remove(cx, Some(plague_sample))? == ((-1) as i64) {
                        break;
                    }
                    if !(carried_items.has_catalog_id_i32(cx, ItemId::PLAGUE_SAMPLE.id())?) {
                        break;
                    }
                }
            }
            match menu_option {
                0 => {
                    // Edgeville
                    player.teleport_i32_i32_bool(cx, 226, 447, true)?;
                }
                1 => {
                    // Karamja
                    player.teleport_i32_i32_bool(cx, 360, 696, true)?;
                }
                2 => {
                    // Draynor Village
                    player.teleport_i32_i32_bool(cx, 214, 632, true)?;
                }
                3 => {
                    // Al Kharid
                    player.teleport_i32_i32_bool(cx, 72, 696, true)?;
                }
                _ => {}
            }
            if nn(&config(cx)?)?.improved_item_object_names(cx)? {
                charges_remaining -= 1;
                mes(
                    cx,
                    &[format!("You rub your amulet and teleport to {}", jstr(&menu_options.get(menu_option)?))
                        .as_str()],
                )?;
                delay_none(cx).await?;
                if charges_remaining > 1 {
                    mes(cx, &[format!("Your amulet now has {} charges remaining", charges_remaining).as_str()])?;
                } else if charges_remaining == 1 {
                    mes(cx, &["Your amulet now has 1 charge remaining"])?;
                } else {
                    mes(cx, &["You feel the power leave your amulet as it reverts to its uncharged state."])?;
                }
                delay_none(cx).await?;
            }
            if !player.get_cache(cx)?.has_key(cx, Some("charged_ds_amulet"))? {
                player.get_cache(cx)?.set(cx, "charged_ds_amulet", 1)?;
                return Ok(());
            }
            let rub_count: i32 = player.get_cache(cx)?.get_int(cx, "charged_ds_amulet")? + 1;
            if rub_count < 4 {
                player.get_cache(cx)?.put(cx, "charged_ds_amulet", Obj::from(rub_count))?;
                return Ok(());
            }
            player.get_cache(cx)?.remove(cx, Some("charged_ds_amulet"))?;
            let item_def: Option<ItemDefinition> = item.get_def(cx, player.get_world(cx)?)?;
            if player.get_config(cx)?.want_equipment_tab(cx)? {
                if carried_items.get_equipment(cx)?.has_equipped(cx, item.get_catalog_id(cx)?)? {
                    let equipment: Equipment = carried_items.get_equipment(cx)?;
                    let neck_item: Option<Item> = equipment.get_neck_item(cx)?;
                    if neck_item.is_some()
                        && (nn(&neck_item)?.get_catalog_id(cx)? == ItemId::CHARGED_DRAGONSTONE_AMULET.id())
                    {
                        if equipment.remove(cx, neck_item, 1)? != (-1) {
                            let _ = equipment.add(cx, Item::new(cx, ItemId::DRAGONSTONE_AMULET.id())?)?;
                            player.update_worn_items_i32_i32_i32_bool(
                                cx,
                                nn(&item_def)?.get_wield_position(cx)?,
                                nn(&item_def)?.get_appearance_id(cx)?,
                                nn(&item_def)?.get_wearable_id(cx)?,
                                true,
                            )?;
                        }
                    }
                } else if carried_items.remove(cx, Some(Item::new(cx, ItemId::CHARGED_DRAGONSTONE_AMULET.id())?))?
                    != ((-1) as i64)
                {
                    let _ = carried_items
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::DRAGONSTONE_AMULET.id())?))?;
                }
            } else {
                if item.is_wielded(cx)? {
                    item.set_wielded(cx, false)?;
                    player.update_worn_items_i32_i32(
                        cx,
                        nn(&item_def)?.get_wield_position(cx)?,
                        player
                            .get_settings(cx)?
                            .get_appearance(cx)?
                            .get_sprite(cx, nn(&item_def)?.get_wield_position(cx)?)?,
                    )?;
                }
                if carried_items.remove(cx, Some(Item::new(cx, ItemId::CHARGED_DRAGONSTONE_AMULET.id())?))?
                    != ((-1) as i64)
                {
                    let _ = carried_items
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::DRAGONSTONE_AMULET.id())?))?;
                }
            }
            action_sender::send_equipment_stats_player_i32(cx, player, nn(&item_def)?.get_wield_position(cx)?)?;
            player.get_update_flags(cx)?.set_appearance_changed(cx, true)?;
            Ok(())
        })
    }
}
impl UseLocTrigger for DragonstoneAmulet {
    fn block_use_loc(&self, cx: &Cx, player: Player, obj: GameObject, item: Item) -> Result<bool> {
        return Ok((obj.get_id(cx)? == DragonstoneAmulet::FOUNTAIN_OF_HEROES)
            && (item.get_catalog_id(cx)? == ItemId::DRAGONSTONE_AMULET.id()));
    }
    fn on_use_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, item: Item) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if (obj.get_id(cx)? == DragonstoneAmulet::FOUNTAIN_OF_HEROES)
                && (item.get_catalog_id(cx)? == ItemId::DRAGONSTONE_AMULET.id())
            {
                let mut repeat: i32 = 1;
                if player.get_config(cx)?.batch_progression(cx)? {
                    repeat =
                        player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, item.get_catalog_id(cx)?)?;
                }
                startbatch(cx, repeat)?;
                self.batch_amulet_charge(cx, player, Some(item)).await?;
            }
            Ok(())
        })
    }
}
