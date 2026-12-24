// Translated from fastrsc/content/plugins/custom/misc/FishingCape.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct FishingCape {
    me: Weak<FishingCape>,
}
impl FishingCape {
    pub const MAX_CHARGES: i32 = 10;
    pub fn new(cx: &Cx) -> Result<Rc<FishingCape>> {
        Ok(Rc::new_cyclic(|me| FishingCape { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<FishingCape> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpInvTrigger for FishingCape {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::FISHING_CAPE.id());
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
            if item.get_catalog_id(cx)? == ItemId::FISHING_CAPE.id() {
                mes(cx, &["@dcy@You think deeply of your experiences with the fish..."])?;
                delay(cx, 3).await?;
                if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::ANA_IN_A_BARREL.id())? > 0
                {
                    mes(cx, &["@yel@Ana: stop thinking about fish!!!!"])?;
                    delay(cx, 3).await?;
                    mes(cx, &["It's too difficult to concentrate on fish rn lol"])?;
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
                if !player.get_cache(cx)?.has_key(cx, Some("fishing_cape_charges"))? {
                    // free fully charged cape first time using it.
                    player.get_cache(cx)?.set(cx, "fishing_cape_charges", FishingCape::MAX_CHARGES)?;
                }
                let mut charges: i32 = player.get_cache(cx)?.get_int(cx, "fishing_cape_charges")?;
                if charges >= 1 {
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::KARAMJA_RUM.id())?
                        && (nn(&player.get_location(cx)?)?.in_karamja(cx)?)
                    {
                        let _ =
                            player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::KARAMJA_RUM.id())?))?;
                    }
                    if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::PLAGUE_SAMPLE.id())? {
                        player.message(cx, Some("the plague sample is too delicate..."))?;
                        player.message(cx, Some("it disintegrates in the crossing"))?;
                        while player
                            .get_carried_items(cx)?
                            .get_inventory(cx)?
                            .count_id_i32(cx, ItemId::PLAGUE_SAMPLE.id())?
                            > 0
                        {
                            let _ = player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::PLAGUE_SAMPLE.id())?))?;
                        }
                    }
                    charges -= 1;
                    player.get_cache(cx)?.put(cx, "fishing_cape_charges", Obj::from(charges))?;
                    if charges > 0 {
                        mes(
                            cx,
                            &[format!("one of the sharks falls out of your cape, but there's still {} left.", charges)
                                .as_str()],
                        )?;
                    } else {
                        mes(cx, &["one of the sharks falls out of your cape"])?;
                    }
                    delay(cx, 3).await?;
                    player.teleport_i32_i32_bool(cx, 586, 522, true)?;
                    if charges == 0 {
                        mes(cx, &["@red@Ah!! that was the last shark!!"])?;
                    } else {
                        mes(cx, &["@dcy@so many fish..."])?;
                    }
                } else {
                    player
                        .message(cx, Some("You can't seem to concentrate enough on fish for anything to happen..."))?;
                    player.message(cx, Some("Maybe if you stored some sharks in your cape, your bond with the fish would be stronger..."))?;
                }
            }
            Ok(())
        })
    }
}
impl UseInvTrigger for FishingCape {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        used_with: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if !player.get_cache(cx)?.has_key(cx, Some("fishing_cape_charges"))? {
                // free 10 charges first time using cape
                player.get_cache(cx)?.set(cx, "fishing_cape_charges", FishingCape::MAX_CHARGES)?;
            }
            let charges: i32 = player.get_cache(cx)?.get_int(cx, "fishing_cape_charges")?;
            if charges >= FishingCape::MAX_CHARGES {
                player.message(cx, Some("Your cape is already fully charged."))?;
                return Ok(());
            }
            if (item.get_catalog_id(cx)? == ItemId::RAW_SHARK.id())
                || (used_with.get_catalog_id(cx)? == ItemId::RAW_SHARK.id())
            {
                let mut remove_shark: Option<Item> = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                    cx,
                    player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                        cx,
                        ItemId::RAW_SHARK.id(),
                        Some(false),
                    )?,
                )?;
                if remove_shark.is_none() {
                    return Ok(());
                }
                // Use all sharks eligible to be used
                let max_sharks: i32 =
                    player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::RAW_SHARK.id())?;
                if max_sharks == 1 {
                    let _ = player.get_carried_items(cx)?.remove(cx, remove_shark)?;
                    if charges > 0 {
                        mes(
                            cx,
                            &[format!("You add 1 charge to your cape for a total of {} sharks.", (charges + 1))
                                .as_str()],
                        )?;
                    } else {
                        mes(cx, &["You now have 1 shark in your cape. Enjoy that."])?;
                    }
                    player.get_cache(cx)?.set(cx, "fishing_cape_charges", charges + 1)?;
                } else {
                    let mut sharks: i32 = 1;
                    let _ = player.get_carried_items(cx)?.remove(cx, remove_shark)?;
                    while ((sharks + charges) < FishingCape::MAX_CHARGES) && (sharks < max_sharks) {
                        remove_shark = player.get_carried_items(cx)?.get_inventory(cx)?.get(
                            cx,
                            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                                cx,
                                ItemId::RAW_SHARK.id(),
                                Some(false),
                            )?,
                        )?;
                        if remove_shark.is_none() {
                            break;
                        }
                        let _ = player.get_carried_items(cx)?.remove(cx, remove_shark)?;
                        sharks += 1;
                    }
                    if charges > 0 {
                        mes(
                            cx,
                            &[format!(
                                "You add {} charges to your cape for a total of {} sharks.",
                                sharks,
                                (charges + sharks)
                            )
                            .as_str()],
                        )?;
                    } else {
                        mes(cx, &[format!("Your cape now has {} sharks in it.", (charges + sharks)).as_str()])?;
                    }
                    player.get_cache(cx)?.set(cx, "fishing_cape_charges", charges + sharks)?;
                }
            }
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, used_with: Item) -> Result<bool> {
        return Ok((item.get_catalog_id(cx)? == ItemId::FISHING_CAPE.id())
            || (used_with.get_catalog_id(cx)? == ItemId::FISHING_CAPE.id()));
    }
}
