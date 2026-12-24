// Translated from fastrsc/content/plugins/custom/itemactions/CustomInvUseOnItem.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::ifinterrupted;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::isbatchcomplete;
use fastrsc_content_api::api::plugins::functions::startbatch;
use fastrsc_content_api::api::plugins::functions::updatebatch;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct CustomInvUseOnItem {
    me: Weak<CustomInvUseOnItem>,
}
impl CustomInvUseOnItem {
    pub fn new(cx: &Cx) -> Result<Rc<CustomInvUseOnItem>> {
        Ok(Rc::new_cyclic(|me| CustomInvUseOnItem { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CustomInvUseOnItem> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn batch_slice(
        &self,
        cx: &Cx,
        player: Player,
        to_slice: Item,
        tool: Item,
        slice_id: i32,
        slice_string: String,
    ) -> Result<()> {
        // Make sure they still have the tool
        if !player.get_carried_items(cx)?.get_inventory(cx)?.has_catalog_id_i32_bool(
            cx,
            tool.get_catalog_id(cx)?,
            false,
        )? {
            return Ok(());
        }
        // Make sure they still have the item to be sliced
        if player.get_carried_items(cx)?.remove(cx, Some(to_slice))? > ((-1) as i64) {
            player.message(cx, Some(&slice_string))?;
            let _ = player.get_carried_items(cx)?.get_inventory(cx)?.add(cx, Some(Item::new(cx, slice_id)?))?;
        }
        // Repeat
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            delay_none(cx).await?;
            Box::pin(self.batch_slice(cx, player, to_slice, tool, slice_id, slice_string.clone())).await?;
        }
        Ok(())
    }
    pub async fn batch_sweeten(
        &self,
        cx: &Cx,
        player: Player,
        mut item1: Option<Item>,
        mut item2: Option<Item>,
        sweetened_id: i32,
        process_string: String,
    ) -> Result<()> {
        item1 = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&item1)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        item2 = player.get_carried_items(cx)?.get_inventory(cx)?.get(
            cx,
            player.get_carried_items(cx)?.get_inventory(cx)?.get_last_index_by_id(
                cx,
                nn(&item2)?.get_catalog_id(cx)?,
                Some(false),
            )?,
        )?;
        if item1.is_none() || item2.is_none() {
            return Ok(());
        }
        player.message(cx, Some(&process_string))?;
        let _ = player.get_carried_items(cx)?.remove(cx, item1)?;
        let _ = player.get_carried_items(cx)?.remove(cx, item2)?;
        give(cx, Some(player), sweetened_id, 1)?;
        delay_none(cx).await?;
        updatebatch(cx)?;
        if (!ifinterrupted(cx)?) && (!isbatchcomplete(cx)?) {
            Box::pin(self.batch_sweeten(cx, player, item1, item2, sweetened_id, process_string.clone())).await?;
        }
        Ok(())
    }
}
impl UseInvTrigger for CustomInvUseOnItem {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item1.get_item_status(cx)?.get_noted(cx)? || item2.get_item_status(cx)?.get_noted(cx)? {
                return Ok(());
            }
            if compare_items_ids(cx, item1, item2, ItemId::COCONUT.id(), ItemId::MACHETTE.id())? {
                let mut repeat: i32 = 1;
                if nn(&config(cx)?)?.batch_progression(cx)? {
                    repeat = player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::COCONUT.id())?;
                }
                startbatch(cx, repeat)?;
                self.batch_slice(
                    cx,
                    player,
                    Item::new(cx, ItemId::COCONUT.id())?,
                    Item::new(cx, ItemId::MACHETTE.id())?,
                    ItemId::HALF_COCONUT.id(),
                    "You slice open the coconut with the machette".to_string(),
                )
                .await?;
                return Ok(());
            } else if compare_items_ids(cx, item1, item2, ItemId::DRAGONFRUIT.id(), ItemId::KNIFE.id())? {
                let mut repeat: i32 = 1;
                if nn(&config(cx)?)?.batch_progression(cx)? {
                    repeat =
                        player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::DRAGONFRUIT.id())?;
                }
                startbatch(cx, repeat)?;
                self.batch_slice(
                    cx,
                    player,
                    Item::new(cx, ItemId::DRAGONFRUIT.id())?,
                    Item::new(cx, ItemId::KNIFE.id())?,
                    ItemId::SLICED_DRAGONFRUIT.id(),
                    "You peel the dragonfruit with the knife".to_string(),
                )
                .await?;
                return Ok(());
            } else if ((item1.get_catalog_id(cx)? == ItemId::SUGARCANE.id())
                && in_array_object_objects(
                    cx,
                    Obj::from(item2.get_catalog_id(cx)?),
                    &[
                        Obj::from(ItemId::LIME_CHUNKS.id()),
                        Obj::from(ItemId::DICED_LEMON.id()),
                        Obj::from(ItemId::DICED_ORANGE.id()),
                        Obj::from(ItemId::DICED_GRAPEFRUIT.id()),
                        Obj::from(ItemId::PINEAPPLE_CHUNKS.id()),
                    ],
                )?)
                || ((item2.get_catalog_id(cx)? == ItemId::SUGARCANE.id())
                    && in_array_object_objects(
                        cx,
                        Obj::from(item1.get_catalog_id(cx)?),
                        &[
                            Obj::from(ItemId::LIME_CHUNKS.id()),
                            Obj::from(ItemId::DICED_LEMON.id()),
                            Obj::from(ItemId::DICED_ORANGE.id()),
                            Obj::from(ItemId::DICED_GRAPEFRUIT.id()),
                            Obj::from(ItemId::PINEAPPLE_CHUNKS.id()),
                        ],
                    )?)
            {
                let mut repeat: i32 = 1;
                if nn(&config(cx)?)?.batch_progression(cx)? {
                    repeat = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .count_id_i32(cx, item1.get_catalog_id(cx)?)?
                        .min(
                            player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .count_id_i32(cx, item2.get_catalog_id(cx)?)?,
                        );
                }
                startbatch(cx, repeat)?;
                self.batch_sweeten(
                    cx,
                    player,
                    Some(item1),
                    Some(item2),
                    ItemId::SWEETENED_CHUNKS.id(),
                    "You sweeten the fruit chunks".to_string(),
                )
                .await?;
                return Ok(());
            } else if ((item1.get_catalog_id(cx)? == ItemId::SUGARCANE.id())
                && in_array_object_objects(
                    cx,
                    Obj::from(item2.get_catalog_id(cx)?),
                    &[
                        Obj::from(ItemId::LIME_SLICES.id()),
                        Obj::from(ItemId::LEMON_SLICES.id()),
                        Obj::from(ItemId::ORANGE_SLICES.id()),
                        Obj::from(ItemId::GRAPEFRUIT_SLICES.id()),
                        Obj::from(ItemId::PINEAPPLE_RING.id()),
                    ],
                )?)
                || ((item2.get_catalog_id(cx)? == ItemId::SUGARCANE.id())
                    && in_array_object_objects(
                        cx,
                        Obj::from(item1.get_catalog_id(cx)?),
                        &[
                            Obj::from(ItemId::LIME_SLICES.id()),
                            Obj::from(ItemId::LEMON_SLICES.id()),
                            Obj::from(ItemId::ORANGE_SLICES.id()),
                            Obj::from(ItemId::GRAPEFRUIT_SLICES.id()),
                            Obj::from(ItemId::PINEAPPLE_RING.id()),
                        ],
                    )?)
            {
                let mut repeat: i32 = 1;
                if nn(&config(cx)?)?.batch_progression(cx)? {
                    repeat = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .count_id_i32(cx, item1.get_catalog_id(cx)?)?
                        .min(
                            player
                                .get_carried_items(cx)?
                                .get_inventory(cx)?
                                .count_id_i32(cx, item2.get_catalog_id(cx)?)?,
                        );
                }
                startbatch(cx, repeat)?;
                self.batch_sweeten(
                    cx,
                    player,
                    Some(item1),
                    Some(item2),
                    ItemId::SWEETENED_SLICES.id(),
                    "You sweeten the fruit slices".to_string(),
                )
                .await?;
                return Ok(());
            }
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        if compare_items_ids(cx, item1, item2, ItemId::COCONUT.id(), ItemId::MACHETTE.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::DRAGONFRUIT.id(), ItemId::KNIFE.id())? {
            return Ok(true);
        } else if ((item1.get_catalog_id(cx)? == ItemId::SUGARCANE.id())
            && in_array_object_objects(
                cx,
                Obj::from(item2.get_catalog_id(cx)?),
                &[
                    Obj::from(ItemId::LIME_CHUNKS.id()),
                    Obj::from(ItemId::DICED_LEMON.id()),
                    Obj::from(ItemId::DICED_ORANGE.id()),
                    Obj::from(ItemId::DICED_GRAPEFRUIT.id()),
                    Obj::from(ItemId::PINEAPPLE_CHUNKS.id()),
                ],
            )?)
            || ((item2.get_catalog_id(cx)? == ItemId::SUGARCANE.id())
                && in_array_object_objects(
                    cx,
                    Obj::from(item1.get_catalog_id(cx)?),
                    &[
                        Obj::from(ItemId::LIME_CHUNKS.id()),
                        Obj::from(ItemId::DICED_LEMON.id()),
                        Obj::from(ItemId::DICED_ORANGE.id()),
                        Obj::from(ItemId::DICED_GRAPEFRUIT.id()),
                        Obj::from(ItemId::PINEAPPLE_CHUNKS.id()),
                    ],
                )?)
        {
            return Ok(true);
        } else if ((item1.get_catalog_id(cx)? == ItemId::SUGARCANE.id())
            && in_array_object_objects(
                cx,
                Obj::from(item2.get_catalog_id(cx)?),
                &[
                    Obj::from(ItemId::LIME_SLICES.id()),
                    Obj::from(ItemId::LEMON_SLICES.id()),
                    Obj::from(ItemId::ORANGE_SLICES.id()),
                    Obj::from(ItemId::GRAPEFRUIT_SLICES.id()),
                    Obj::from(ItemId::PINEAPPLE_RING.id()),
                ],
            )?)
            || ((item2.get_catalog_id(cx)? == ItemId::SUGARCANE.id())
                && in_array_object_objects(
                    cx,
                    Obj::from(item1.get_catalog_id(cx)?),
                    &[
                        Obj::from(ItemId::LIME_SLICES.id()),
                        Obj::from(ItemId::LEMON_SLICES.id()),
                        Obj::from(ItemId::ORANGE_SLICES.id()),
                        Obj::from(ItemId::GRAPEFRUIT_SLICES.id()),
                        Obj::from(ItemId::PINEAPPLE_RING.id()),
                    ],
                )?)
        {
            return Ok(true);
        }
        return Ok(false);
    }
}
