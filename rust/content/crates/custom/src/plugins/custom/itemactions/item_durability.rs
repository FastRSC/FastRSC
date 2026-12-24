// Translated from fastrsc/content/plugins/custom/itemactions/ItemDurability.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::util::rsc::math_util;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ItemDurability {
    me: Weak<ItemDurability>,
}
impl ItemDurability {
    pub fn new(cx: &Cx) -> Result<Rc<ItemDurability>> {
        Ok(Rc::new_cyclic(|me| ItemDurability { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ItemDurability> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn action(&self, cx: &Cx, type_: String, number: i32, bit: i32) -> Result<String> {
        let is_set: bool = math_util::is_kth_bit_set(cx, number, bit)?;
        return Ok(format!("{} {}", (if !is_set { "destroy".to_string() } else { "keep".to_string() }), type_));
    }
}
impl OpInvTrigger for ItemDurability {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok((in_array_object_objects(
            cx,
            Obj::from(item.get_catalog_id(cx)?),
            &[
                Obj::from(ItemId::RING_OF_RECOIL.id()),
                Obj::from(ItemId::RING_OF_FORGING.id()),
                Obj::from(ItemId::DWARVEN_RING.id()),
                Obj::from(ItemId::CROWN_OF_DEW.id()),
                Obj::from(ItemId::CROWN_OF_MIMICRY.id()),
                Obj::from(ItemId::CROWN_OF_THE_ARTISAN.id()),
                Obj::from(ItemId::CROWN_OF_THE_ITEMS.id()),
                Obj::from(ItemId::CROWN_OF_THE_HERBALIST.id()),
                Obj::from(ItemId::CROWN_OF_THE_OCCULT.id()),
            ],
        )? && ((fastrsc_java::string::equals_ignore_case(&command, "check")
            || fastrsc_java::string::equals_ignore_case(&command, "break"))
            || fastrsc_java::string::equals_ignore_case(&command, "configure"))));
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
            if fastrsc_java::string::equals_ignore_case(&command, "check") {
                let mut charges: i32 = 0;
                let mut total_charges: i32 = 0;
                if item.get_catalog_id(cx)? == ItemId::RING_OF_RECOIL.id() {
                    total_charges = nn(&config(cx)?)?.ring_of_recoil_limit(cx)?;
                    charges = if player.get_cache(cx)?.has_key(cx, Some("ringofrecoil"))? {
                        total_charges - player.get_cache(cx)?.get_int(cx, "ringofrecoil")?
                    } else {
                        total_charges
                    };
                    player.message(
                        cx,
                        Some(&format!("Your Ring of Recoil has {}/{} charges remaining.", charges, total_charges)),
                    )?;
                } else if item.get_catalog_id(cx)? == ItemId::RING_OF_FORGING.id() {
                    total_charges = nn(&config(cx)?)?.ring_of_forging_uses(cx)?;
                    charges = if player.get_cache(cx)?.has_key(cx, Some("ringofforging"))? {
                        total_charges - player.get_cache(cx)?.get_int(cx, "ringofforging")?
                    } else {
                        total_charges
                    };
                    player.message(
                        cx,
                        Some(&format!("Your Ring of Forging has {}/{} charges remaining.", charges, total_charges)),
                    )?;
                } else if item.get_catalog_id(cx)? == ItemId::DWARVEN_RING.id() {
                    total_charges = nn(&config(cx)?)?.dwarven_ring_uses(cx)?;
                    charges = if player.get_cache(cx)?.has_key(cx, Some("dwarvenring"))? {
                        total_charges - player.get_cache(cx)?.get_int(cx, "dwarvenring")?
                    } else {
                        total_charges
                    };
                    player.message(
                        cx,
                        Some(&format!("Your Dwarven Ring has {}/{} charges remaining.", charges, total_charges)),
                    )?;
                } else if item.get_catalog_id(cx)? == ItemId::CROWN_OF_DEW.id() {
                    total_charges = fastrsc_content_api::api::content::enchanted_crowns::DEW_CROWN_USES;
                    charges = if player.get_cache(cx)?.has_key(cx, Some("dewcrown"))? {
                        total_charges - player.get_cache(cx)?.get_int(cx, "dewcrown")?
                    } else {
                        total_charges
                    };
                    player.message(
                        cx,
                        Some(&format!("Your Crown of Dew has {}/{} charges remaining.", charges, total_charges)),
                    )?;
                } else if item.get_catalog_id(cx)? == ItemId::CROWN_OF_MIMICRY.id() {
                    total_charges = fastrsc_content_api::api::content::enchanted_crowns::MIMICRY_CROWN_USES;
                    charges = if player.get_cache(cx)?.has_key(cx, Some("mimicrycrown"))? {
                        total_charges - player.get_cache(cx)?.get_int(cx, "mimicrycrown")?
                    } else {
                        total_charges
                    };
                    player.message(
                        cx,
                        Some(&format!("Your Crown of Mimicry has {}/{} charges remaining.", charges, total_charges)),
                    )?;
                } else if item.get_catalog_id(cx)? == ItemId::CROWN_OF_THE_ARTISAN.id() {
                    total_charges = fastrsc_content_api::api::content::enchanted_crowns::ARTISAN_CROWN_USES;
                    charges = if player.get_cache(cx)?.has_key(cx, Some("artisancrown"))? {
                        total_charges - player.get_cache(cx)?.get_int(cx, "artisancrown")?
                    } else {
                        total_charges
                    };
                    player.message(
                        cx,
                        Some(&format!(
                            "Your Crown of the Artisan has {}/{} charges remaining.",
                            charges, total_charges
                        )),
                    )?;
                } else if item.get_catalog_id(cx)? == ItemId::CROWN_OF_THE_ITEMS.id() {
                    total_charges = fastrsc_content_api::api::content::enchanted_crowns::ITEMS_CROWN_USES;
                    charges = if player.get_cache(cx)?.has_key(cx, Some("itemscrown"))? {
                        total_charges - player.get_cache(cx)?.get_int(cx, "itemscrown")?
                    } else {
                        total_charges
                    };
                    player.message(
                        cx,
                        Some(&format!("Your Crown of the Items has {}/{} charges remaining.", charges, total_charges)),
                    )?;
                } else if item.get_catalog_id(cx)? == ItemId::CROWN_OF_THE_HERBALIST.id() {
                    total_charges = fastrsc_content_api::api::content::enchanted_crowns::HERBALIST_CROWN_USES;
                    charges = if player.get_cache(cx)?.has_key(cx, Some("herbalistcrown"))? {
                        total_charges - player.get_cache(cx)?.get_int(cx, "herbalistcrown")?
                    } else {
                        0
                    };
                    player.message(
                        cx,
                        Some(&format!(
                            "Your Crown of the Herbalist has {}/{} charges remaining.",
                            charges, total_charges
                        )),
                    )?;
                } else if item.get_catalog_id(cx)? == ItemId::CROWN_OF_THE_OCCULT.id() {
                    total_charges = fastrsc_content_api::api::content::enchanted_crowns::OCCULT_CROWN_USES;
                    charges = if player.get_cache(cx)?.has_key(cx, Some("occultcrown"))? {
                        total_charges - player.get_cache(cx)?.get_int(cx, "occultcrown")?
                    } else {
                        0
                    };
                    player.message(
                        cx,
                        Some(&format!("Your Crown of the Occult has {}/{} charges remaining.", charges, total_charges)),
                    )?;
                }
            } else if fastrsc_java::string::equals_ignore_case(&command, "break") {
                player.message(
                    cx,
                    Some(&format!(
                        "Are you sure you want to break your {}?",
                        nn(&item.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                    )),
                )?;
                delay_none(cx).await?;
                let mut choice: i32 = multi_player_strs(cx, player, &["Yes", "No"]).await?;
                if choice != 0 {
                    return Ok(());
                }
                if item.get_catalog_id(cx)? == ItemId::RING_OF_RECOIL.id() {
                    player.get_cache(cx)?.remove(cx, Some("ringofrecoil"))?;
                    player.get_carried_items(cx)?.shatter(cx, item)?;
                } else if item.get_catalog_id(cx)? == ItemId::RING_OF_FORGING.id() {
                    player.get_cache(cx)?.remove(cx, Some("ringofforging"))?;
                    player.get_carried_items(cx)?.shatter(cx, item)?;
                } else if item.get_catalog_id(cx)? == ItemId::DWARVEN_RING.id() {
                    player.get_cache(cx)?.remove(cx, Some("dwarvenring"))?;
                    player.get_carried_items(cx)?.shatter(cx, item)?;
                } else if item.get_catalog_id(cx)? == ItemId::CROWN_OF_DEW.id() {
                    player.get_cache(cx)?.remove(cx, Some("dewcrown"))?;
                    player.get_carried_items(cx)?.shatter(cx, item)?;
                } else if item.get_catalog_id(cx)? == ItemId::CROWN_OF_MIMICRY.id() {
                    player.get_cache(cx)?.remove(cx, Some("mimicrycrown"))?;
                    player.get_carried_items(cx)?.shatter(cx, item)?;
                } else if item.get_catalog_id(cx)? == ItemId::CROWN_OF_THE_ARTISAN.id() {
                    player.get_cache(cx)?.remove(cx, Some("artisancrown"))?;
                    player.get_carried_items(cx)?.shatter(cx, item)?;
                } else if item.get_catalog_id(cx)? == ItemId::CROWN_OF_THE_ITEMS.id() {
                    player.get_cache(cx)?.remove(cx, Some("itemscrown"))?;
                    player.get_carried_items(cx)?.shatter(cx, item)?;
                } else if item.get_catalog_id(cx)? == ItemId::CROWN_OF_THE_HERBALIST.id() {
                    player.get_cache(cx)?.remove(cx, Some("herbalistcrown"))?;
                    player.message(cx, Some("The power of the crown prevents you from breaking it"))?;
                    player.message(cx, Some("but you manage to clear its charges"))?;
                } else if item.get_catalog_id(cx)? == ItemId::CROWN_OF_THE_OCCULT.id() {
                    player.get_cache(cx)?.remove(cx, Some("occultcrown"))?;
                    player.message(cx, Some("The power of the crown prevents you from breaking it"))?;
                    player.message(cx, Some("but you manage to clear its charges"))?;
                }
            } else if fastrsc_java::string::equals_ignore_case(&command, "configure") {
                if item.get_catalog_id(cx)? == ItemId::CROWN_OF_DEW.id() {
                    player.message(cx, Some("Select which dough your crown should make when activated"))?;
                    delay_none(cx).await?;
                    let mut choice: i32 =
                        multi_player_strs(cx, player, &["bread dough", "pastry dough", "pizza dough", "pitta dough"])
                            .await?;
                    if (choice < 0) || (choice > 3) {
                        return Ok(());
                    }
                    player.message(cx, Some("Dough selection set successfully"))?;
                    player.get_cache(cx)?.set(cx, "dough_conf", choice)?;
                } else if item.get_catalog_id(cx)? == ItemId::CROWN_OF_THE_HERBALIST.id() {
                    let mut conf: i32 = if player.get_cache(cx)?.has_key(cx, Some("herb_conf"))? {
                        player.get_cache(cx)?.get_int(cx, "herb_conf")?
                    } else {
                        7
                    };
                    player.message(
                        cx,
                        Some("Select which herb tiers your crown should keep or destroy when activated"),
                    )?;
                    delay_none(cx).await?;
                    let mut choice: i32 = 0;
                    loop {
                        choice = multi_player_strs(
                            cx,
                            player,
                            &[
                                Some(self.action(cx, "low tier".to_string(), conf, 1)?),
                                Some(self.action(cx, "medium tier".to_string(), conf, 2)?),
                                Some(self.action(cx, "high tier".to_string(), conf, 3)?),
                                Some("cancel".to_string()),
                            ],
                        )
                        .await?;
                        if (choice >= 0) && (choice <= 2) {
                            conf = math_util::toggle_kth_bit(cx, conf, choice + 1)?;
                            player.get_cache(cx)?.set(cx, "herb_conf", conf)?;
                        }
                        if !((choice >= 0) && (choice <= 2)) {
                            break;
                        }
                    }
                } else if item.get_catalog_id(cx)? == ItemId::CROWN_OF_THE_OCCULT.id() {
                    let mut conf: i32 = if player.get_cache(cx)?.has_key(cx, Some("bone_conf"))? {
                        player.get_cache(cx)?.get_int(cx, "bone_conf")?
                    } else {
                        7
                    };
                    player.message(
                        cx,
                        Some("Select which bone tiers your crown should keep or destroy when activated"),
                    )?;
                    delay_none(cx).await?;
                    let mut choice: i32 = 0;
                    loop {
                        choice = multi_player_strs(
                            cx,
                            player,
                            &[
                                Some(self.action(cx, "low tier".to_string(), conf, 1)?),
                                Some(self.action(cx, "medium tier".to_string(), conf, 2)?),
                                Some(self.action(cx, "high tier".to_string(), conf, 3)?),
                                Some("cancel".to_string()),
                            ],
                        )
                        .await?;
                        if (choice >= 0) && (choice <= 2) {
                            conf = math_util::toggle_kth_bit(cx, conf, choice + 1)?;
                            player.get_cache(cx)?.set(cx, "bone_conf", conf)?;
                        }
                        if !((choice >= 0) && (choice <= 2)) {
                            break;
                        }
                    }
                }
            }
            Ok(())
        })
    }
}
