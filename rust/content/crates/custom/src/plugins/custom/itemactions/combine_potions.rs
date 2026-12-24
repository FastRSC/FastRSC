// Translated from fastrsc/content/plugins/custom/itemactions/CombinePotions.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct CombinePotions {
    me: Weak<CombinePotions>,
    pub combine_potions: Field<Arr<Arr<i32>>>,
}
impl CombinePotions {
    pub fn new(cx: &Cx) -> Result<Rc<CombinePotions>> {
        #[allow(unused_mut)]
        let mut this_combine_potions: Arr<Arr<i32>> = arr![
            arr![ItemId::ONE_ATTACK_POTION.id(), ItemId::TWO_ATTACK_POTION.id(), ItemId::FULL_ATTACK_POTION.id(),],
            arr![
                ItemId::ONE_STAT_RESTORATION_POTION.id(),
                ItemId::TWO_STAT_RESTORATION_POTION.id(),
                ItemId::FULL_STAT_RESTORATION_POTION.id(),
            ],
            arr![ItemId::ONE_DEFENSE_POTION.id(), ItemId::TWO_DEFENSE_POTION.id(), ItemId::FULL_DEFENSE_POTION.id(),],
            arr![
                ItemId::ONE_RESTORE_PRAYER_POTION.id(),
                ItemId::TWO_RESTORE_PRAYER_POTION.id(),
                ItemId::FULL_RESTORE_PRAYER_POTION.id(),
            ],
            arr![
                ItemId::ONE_SUPER_ATTACK_POTION.id(),
                ItemId::TWO_SUPER_ATTACK_POTION.id(),
                ItemId::FULL_SUPER_ATTACK_POTION.id(),
            ],
            arr![ItemId::ONE_FISHING_POTION.id(), ItemId::TWO_FISHING_POTION.id(), ItemId::FULL_FISHING_POTION.id(),],
            arr![
                ItemId::ONE_SUPER_STRENGTH_POTION.id(),
                ItemId::TWO_SUPER_STRENGTH_POTION.id(),
                ItemId::FULL_SUPER_STRENGTH_POTION.id(),
            ],
            arr![
                ItemId::ONE_SUPER_DEFENSE_POTION.id(),
                ItemId::TWO_SUPER_DEFENSE_POTION.id(),
                ItemId::FULL_SUPER_DEFENSE_POTION.id(),
            ],
            arr![ItemId::ONE_RANGING_POTION.id(), ItemId::TWO_RANGING_POTION.id(), ItemId::FULL_RANGING_POTION.id(),],
            arr![
                ItemId::ONE_CURE_POISON_POTION.id(),
                ItemId::TWO_CURE_POISON_POTION.id(),
                ItemId::FULL_CURE_POISON_POTION.id(),
            ],
            arr![
                ItemId::ONE_POTION_OF_ZAMORAK.id(),
                ItemId::TWO_POTION_OF_ZAMORAK.id(),
                ItemId::FULL_POTION_OF_ZAMORAK.id(),
            ],
            arr![ItemId::ONE_MAGIC_POTION.id(), ItemId::TWO_MAGIC_POTION.id(), ItemId::FULL_MAGIC_POTION.id(),],
            arr![
                ItemId::ONE_POTION_OF_SARADOMIN.id(),
                ItemId::TWO_POTION_OF_SARADOMIN.id(),
                ItemId::FULL_POTION_OF_SARADOMIN.id(),
            ],
        ];
        Ok(Rc::new_cyclic(|me| CombinePotions { me: me.clone(), combine_potions: Field::new(this_combine_potions) }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CombinePotions> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl UseInvTrigger for CombinePotions {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            // No Decanting without the config set to true!
            if !nn(&config(cx)?)?.want_decanting(cx)? {
                player.message(cx, Some("Nothing interesting happens"))?;
                return Ok(());
            }
            if item1.get_item_status(cx)?.get_noted(cx)? || item2.get_item_status(cx)?.get_noted(cx)? {
                return Ok(());
            }
            /* Regular Strength Potions **/
            // 1 dose on 2 dose str = 3 dose
            if ((item1.get_catalog_id(cx)? == ItemId::ONE_STRENGTH_POTION.id())
                && (item2.get_catalog_id(cx)? == ItemId::TWO_STRENGTH_POTION.id()))
                || ((item1.get_catalog_id(cx)? == ItemId::TWO_STRENGTH_POTION.id())
                    && (item2.get_catalog_id(cx)? == ItemId::ONE_STRENGTH_POTION.id()))
            {
                if (player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ONE_STRENGTH_POTION.id())?))?
                    > ((-1) as i64))
                    && (player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::TWO_STRENGTH_POTION.id())?))?
                        > ((-1) as i64))
                {
                    give(cx, Some(player), ItemId::THREE_STRENGTH_POTION.id(), 1)?;
                    player.message(
                        cx,
                        Some(&format!(
                            "You combine 2 doses of {} with 1 dose of {}",
                            fastrsc_java::string::to_lower_case(
                                &nn(&item1.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            ),
                            fastrsc_java::string::to_lower_case(
                                &nn(&item2.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                            )
                        )),
                    )?;
                    give(cx, Some(player), ItemId::EMPTY_VIAL.id(), 1)?; // give 1 empty vial.
                }
            } else {
                // 1 dose on 3 dose = 4 dose
                if ((item1.get_catalog_id(cx)? == ItemId::ONE_STRENGTH_POTION.id())
                    && (item2.get_catalog_id(cx)? == ItemId::THREE_STRENGTH_POTION.id()))
                    || ((item1.get_catalog_id(cx)? == ItemId::THREE_STRENGTH_POTION.id())
                        && (item2.get_catalog_id(cx)? == ItemId::ONE_STRENGTH_POTION.id()))
                {
                    if (player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::ONE_STRENGTH_POTION.id())?))?
                        > ((-1) as i64))
                        && (player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::THREE_STRENGTH_POTION.id())?))?
                            > ((-1) as i64))
                    {
                        give(cx, Some(player), ItemId::FULL_STRENGTH_POTION.id(), 1)?;
                        player.message(
                            cx,
                            Some(&format!(
                                "You combine 3 doses of {} with 1 dose of {}",
                                fastrsc_java::string::to_lower_case(
                                    &nn(&item1.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                                ),
                                fastrsc_java::string::to_lower_case(
                                    &nn(&item2.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                                )
                            )),
                        )?;
                        give(cx, Some(player), ItemId::EMPTY_VIAL.id(), 1)?; // give 1 empty vial.
                    }
                } else {
                    // 2 dose on 2 dose = 4 dose
                    if (item1.get_catalog_id(cx)? == ItemId::TWO_STRENGTH_POTION.id())
                        && (item2.get_catalog_id(cx)? == ItemId::TWO_STRENGTH_POTION.id())
                    {
                        if (player
                            .get_carried_items(cx)?
                            .remove(cx, Some(Item::new(cx, ItemId::TWO_STRENGTH_POTION.id())?))?
                            > ((-1) as i64))
                            && (player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::TWO_STRENGTH_POTION.id())?))?
                                > ((-1) as i64))
                        {
                            give(cx, Some(player), ItemId::FULL_STRENGTH_POTION.id(), 1)?;
                            player.message(
                                cx,
                                Some(&format!(
                                    "You combine two 2 doses of {}",
                                    fastrsc_java::string::to_lower_case(
                                        &nn(&item1.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                                    )
                                )),
                            )?;
                            give(cx, Some(player), ItemId::EMPTY_VIAL.id(), 1)?; // give 1 empty vial.
                        }
                    } else {
                        // 1 dose on 1 dose = 2 dose
                        if (item1.get_catalog_id(cx)? == ItemId::ONE_STRENGTH_POTION.id())
                            && (item2.get_catalog_id(cx)? == ItemId::ONE_STRENGTH_POTION.id())
                        {
                            if (player
                                .get_carried_items(cx)?
                                .remove(cx, Some(Item::new(cx, ItemId::ONE_STRENGTH_POTION.id())?))?
                                > ((-1) as i64))
                                && (player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::ONE_STRENGTH_POTION.id())?))?
                                    > ((-1) as i64))
                            {
                                give(cx, Some(player), ItemId::TWO_STRENGTH_POTION.id(), 1)?;
                                player.message(
                                    cx,
                                    Some(&format!(
                                        "You combine 1 dose of {} with 1 dose of {}",
                                        fastrsc_java::string::to_lower_case(
                                            &nn(&item1.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                                        ),
                                        fastrsc_java::string::to_lower_case(
                                            &nn(&item2.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                                        )
                                    )),
                                )?;
                                give(cx, Some(player), ItemId::EMPTY_VIAL.id(), 1)?; // give 1 empty vial.
                            }
                        } else {
                            // 3 dose on 3 dose = 6 dose (one 4 dose full pot, one 2 dose pot)
                            if (item1.get_catalog_id(cx)? == ItemId::THREE_STRENGTH_POTION.id())
                                && (item2.get_catalog_id(cx)? == ItemId::THREE_STRENGTH_POTION.id())
                            {
                                if (player
                                    .get_carried_items(cx)?
                                    .remove(cx, Some(Item::new(cx, ItemId::THREE_STRENGTH_POTION.id())?))?
                                    > ((-1) as i64))
                                    && (player
                                        .get_carried_items(cx)?
                                        .remove(cx, Some(Item::new(cx, ItemId::THREE_STRENGTH_POTION.id())?))?
                                        > ((-1) as i64))
                                {
                                    give(cx, Some(player), ItemId::FULL_STRENGTH_POTION.id(), 1)?; // 4 dose
                                    give(cx, Some(player), ItemId::TWO_STRENGTH_POTION.id(), 1)?; // 2 dose
                                    player.message(
                                        cx,
                                        Some(&format!(
                                            "You combine two 3 doses of {}",
                                            fastrsc_java::string::to_lower_case(
                                                &nn(&item1.get_def(cx, player.get_world(cx)?)?)?.get_name(cx)?
                                            )
                                        )),
                                    )?;
                                }
                            } else {
                                /* Rest of the potions in the game **/
                                {
                                    let mut i: i32 = 0;
                                    while i < self.combine_potions.get().len() {
                                        /* 1 dose with 2 dose. **/
                                        if ((item1.get_catalog_id(cx)? == self.combine_potions.get().get(i)?.get(0)?)
                                            && (item2.get_catalog_id(cx)?
                                                == self.combine_potions.get().get(i)?.get(1)?))
                                            || ((item2.get_catalog_id(cx)?
                                                == self.combine_potions.get().get(i)?.get(0)?)
                                                && (item1.get_catalog_id(cx)?
                                                    == self.combine_potions.get().get(i)?.get(1)?))
                                        {
                                            if (player.get_carried_items(cx)?.remove(
                                                cx,
                                                Some(Item::new(cx, self.combine_potions.get().get(i)?.get(0)?)?),
                                            )? > ((-1) as i64))
                                                && (player.get_carried_items(cx)?.remove(
                                                    cx,
                                                    Some(Item::new(cx, self.combine_potions.get().get(i)?.get(1)?)?),
                                                )? > ((-1) as i64))
                                            {
                                                player.message(
                                                    cx,
                                                    Some(&format!(
                                                        "You combine 2 doses of {} with 1 dose of {}",
                                                        fastrsc_java::string::to_lower_case(
                                                            &nn(&item1.get_def(cx, player.get_world(cx)?)?)?
                                                                .get_name(cx)?
                                                        ),
                                                        fastrsc_java::string::to_lower_case(
                                                            &nn(&item2.get_def(cx, player.get_world(cx)?)?)?
                                                                .get_name(cx)?
                                                        )
                                                    )),
                                                )?;
                                                let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(
                                                    cx,
                                                    Some(Item::new(cx, self.combine_potions.get().get(i)?.get(2)?)?),
                                                )?; // 1 full pot
                                                player.message(
                                                    cx,
                                                    Some(&format!(
                                                        "to a full 3 doses of {}",
                                                        fastrsc_java::string::to_lower_case(
                                                            &nn(&item1.get_def(cx, player.get_world(cx)?)?)?
                                                                .get_name(cx)?
                                                        )
                                                    )),
                                                )?;
                                                give(cx, Some(player), ItemId::EMPTY_VIAL.id(), 1)?; // give 1 empty vial.
                                                player.message(cx, Some("you get an empty vial over"))?;
                                                return Ok(());
                                            }
                                        } else {
                                            /* 1 dose with 1 dose. **/
                                            if (item1.get_catalog_id(cx)?
                                                == self.combine_potions.get().get(i)?.get(0)?)
                                                && (item2.get_catalog_id(cx)?
                                                    == self.combine_potions.get().get(i)?.get(0)?)
                                            {
                                                if (player.get_carried_items(cx)?.remove(
                                                    cx,
                                                    Some(Item::new(cx, self.combine_potions.get().get(i)?.get(0)?)?),
                                                )? > ((-1) as i64))
                                                    && (player.get_carried_items(cx)?.remove(
                                                        cx,
                                                        Some(Item::new(
                                                            cx,
                                                            self.combine_potions.get().get(i)?.get(0)?,
                                                        )?),
                                                    )? > ((-1) as i64))
                                                {
                                                    player.message(
                                                        cx,
                                                        Some(&format!(
                                                            "You combine two 1 dose of {}",
                                                            fastrsc_java::string::to_lower_case(
                                                                &nn(&item1.get_def(cx, player.get_world(cx)?)?)?
                                                                    .get_name(cx)?
                                                            )
                                                        )),
                                                    )?;
                                                    let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(
                                                        cx,
                                                        Some(Item::new(
                                                            cx,
                                                            self.combine_potions.get().get(i)?.get(1)?,
                                                        )?),
                                                    )?; // 2 dose pot
                                                    player.message(
                                                        cx,
                                                        Some(&format!(
                                                            "to 2 doses of {}",
                                                            fastrsc_java::string::to_lower_case(
                                                                &nn(&item1.get_def(cx, player.get_world(cx)?)?)?
                                                                    .get_name(cx)?
                                                            )
                                                        )),
                                                    )?;
                                                    give(cx, Some(player), ItemId::EMPTY_VIAL.id(), 1)?; // give 1 empty vial.
                                                    player.message(cx, Some("you get an empty vial over"))?;
                                                    return Ok(());
                                                }
                                            } else {
                                                /* 2 dose with 2 dose. **/
                                                if (item1.get_catalog_id(cx)?
                                                    == self.combine_potions.get().get(i)?.get(1)?)
                                                    && (item2.get_catalog_id(cx)?
                                                        == self.combine_potions.get().get(i)?.get(1)?)
                                                {
                                                    if (player.get_carried_items(cx)?.remove(
                                                        cx,
                                                        Some(Item::new(
                                                            cx,
                                                            self.combine_potions.get().get(i)?.get(1)?,
                                                        )?),
                                                    )? > ((-1) as i64))
                                                        && (player.get_carried_items(cx)?.remove(
                                                            cx,
                                                            Some(Item::new(
                                                                cx,
                                                                self.combine_potions.get().get(i)?.get(1)?,
                                                            )?),
                                                        )? > ((-1) as i64))
                                                    {
                                                        player.message(
                                                            cx,
                                                            Some(&format!(
                                                                "You combine two 2 doses of {}",
                                                                fastrsc_java::string::to_lower_case(
                                                                    &nn(&item1.get_def(cx, player.get_world(cx)?)?)?
                                                                        .get_name(cx)?
                                                                )
                                                            )),
                                                        )?;
                                                        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(
                                                            cx,
                                                            Some(Item::new(
                                                                cx,
                                                                self.combine_potions.get().get(i)?.get(2)?,
                                                            )?),
                                                        )?; // 1 full pot
                                                        let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(
                                                            cx,
                                                            Some(Item::new(
                                                                cx,
                                                                self.combine_potions.get().get(i)?.get(0)?,
                                                            )?),
                                                        )?; // 1 dose pot
                                                        player.message(
                                                            cx,
                                                            Some(&format!(
                                                                "to a full 3 doses of {} and 1 dose of {}",
                                                                fastrsc_java::string::to_lower_case(
                                                                    &nn(&item1.get_def(cx, player.get_world(cx)?)?)?
                                                                        .get_name(cx)?
                                                                ),
                                                                fastrsc_java::string::to_lower_case(
                                                                    &nn(&item1.get_def(cx, player.get_world(cx)?)?)?
                                                                        .get_name(cx)?
                                                                )
                                                            )),
                                                        )?;
                                                        return Ok(());
                                                    }
                                                }
                                            }
                                        }
                                        i += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        // 1 dose on 2 dose str = 3 dose
        if ((item1.get_catalog_id(cx)? == ItemId::ONE_STRENGTH_POTION.id())
            && (item2.get_catalog_id(cx)? == ItemId::TWO_STRENGTH_POTION.id()))
            || ((item1.get_catalog_id(cx)? == ItemId::TWO_STRENGTH_POTION.id())
                && (item2.get_catalog_id(cx)? == ItemId::ONE_STRENGTH_POTION.id()))
        {
            return Ok(true);
        }
        // 1 dose on 3 dose = 4 dose
        if ((item1.get_catalog_id(cx)? == ItemId::ONE_STRENGTH_POTION.id())
            && (item2.get_catalog_id(cx)? == ItemId::THREE_STRENGTH_POTION.id()))
            || ((item1.get_catalog_id(cx)? == ItemId::THREE_STRENGTH_POTION.id())
                && (item2.get_catalog_id(cx)? == ItemId::ONE_STRENGTH_POTION.id()))
        {
            return Ok(true);
        }
        // 2 dose on 2 dose = 4 dose
        if (item1.get_catalog_id(cx)? == ItemId::TWO_STRENGTH_POTION.id())
            && (item2.get_catalog_id(cx)? == ItemId::TWO_STRENGTH_POTION.id())
        {
            return Ok(true);
        }
        // 1 dose on 1 dose = 2 dose
        if (item1.get_catalog_id(cx)? == ItemId::ONE_STRENGTH_POTION.id())
            && (item2.get_catalog_id(cx)? == ItemId::ONE_STRENGTH_POTION.id())
        {
            return Ok(true);
        }
        if (item1.get_catalog_id(cx)? == ItemId::THREE_STRENGTH_POTION.id())
            && (item2.get_catalog_id(cx)? == ItemId::THREE_STRENGTH_POTION.id())
        {
            return Ok(true);
        }
        {
            let mut i: i32 = 0;
            while i < self.combine_potions.get().len() {
                if ((item1.get_catalog_id(cx)? == self.combine_potions.get().get(i)?.get(0)?)
                    && (item2.get_catalog_id(cx)? == self.combine_potions.get().get(i)?.get(1)?))
                    || ((item2.get_catalog_id(cx)? == self.combine_potions.get().get(i)?.get(0)?)
                        && (item1.get_catalog_id(cx)? == self.combine_potions.get().get(i)?.get(1)?))
                {
                    return Ok(true);
                }
                if (item1.get_catalog_id(cx)? == self.combine_potions.get().get(i)?.get(1)?)
                    && (item2.get_catalog_id(cx)? == self.combine_potions.get().get(i)?.get(1)?)
                {
                    return Ok(true);
                }
                if (item1.get_catalog_id(cx)? == self.combine_potions.get().get(i)?.get(0)?)
                    && (item2.get_catalog_id(cx)? == self.combine_potions.get().get(i)?.get(0)?)
                {
                    return Ok(true);
                }
                i += 1;
            }
        }
        return Ok(false);
    }
}
