// Translated from fastrsc/content/plugins/authentic/minigames/gnomerestaurant/GnomeSlice.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct GnomeSlice {
    me: Weak<GnomeSlice>,
}
impl GnomeSlice {
    pub fn new(cx: &Cx) -> Result<Rc<GnomeSlice>> {
        Ok(Rc::new_cyclic(|me| GnomeSlice { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GnomeSlice> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl UseInvTrigger for GnomeSlice {
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        if compare_items_ids(cx, item1, item2, ItemId::KNIFE.id(), ItemId::ORANGE.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::KNIFE.id(), ItemId::LIME.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::KNIFE.id(), ItemId::PINEAPPLE.id())?
            || compare_items_ids(cx, item1, item2, ItemId::KNIFE.id(), ItemId::FRESH_PINEAPPLE.id())?
        {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::KNIFE.id(), ItemId::LEMON.id())? {
            return Ok(true);
        } else if compare_items_ids(cx, item1, item2, ItemId::KNIFE.id(), ItemId::GRAPEFRUIT.id())? {
            return Ok(true);
        }
        return Ok(false);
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
            if compare_items_ids(cx, item1, item2, ItemId::KNIFE.id(), ItemId::ORANGE.id())? {
                player.message(cx, Some("you can slice or dice the orange"))?;
                let menu: i32 = multi_player_strs(cx, player, &["slice orange", "dice orange"]).await?;
                if menu == 0 {
                    player.message(cx, Some("you slice the orange"))?;
                    // The orange may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ORANGE.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::ORANGE_SLICES.id())?))?;
                } else if menu == 1 {
                    player.message(cx, Some("you cut the orange into chunks"))?;
                    // The orange may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::ORANGE.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::DICED_ORANGE.id())?))?;
                }
            } else if compare_items_ids(cx, item1, item2, ItemId::KNIFE.id(), ItemId::LIME.id())? {
                player.message(cx, Some("you can slice or dice the lime"))?;
                let menu: i32 = multi_player_strs(cx, player, &["slice lime", "dice lime"]).await?;
                if menu == 0 {
                    player.message(cx, Some("you slice the lime"))?;
                    // The lime may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::LIME.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::LIME_SLICES.id())?))?;
                } else if menu == 1 {
                    player.message(cx, Some("you cut the lime into chunks"))?;
                    // The lime may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::LIME.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::LIME_CHUNKS.id())?))?;
                }
            } else if compare_items_ids(cx, item1, item2, ItemId::KNIFE.id(), ItemId::PINEAPPLE.id())?
                || compare_items_ids(cx, item1, item2, ItemId::KNIFE.id(), ItemId::FRESH_PINEAPPLE.id())?
            {
                let mut pineapple_id: i32 = 0;
                if compare_items_ids(cx, item1, item2, ItemId::KNIFE.id(), ItemId::PINEAPPLE.id())? {
                    pineapple_id = ItemId::PINEAPPLE.id();
                } else {
                    pineapple_id = ItemId::FRESH_PINEAPPLE.id();
                }
                player.message(cx, Some("you can slice or dice the pineapple"))?;
                let menu: i32 = multi_player_strs(cx, player, &["slice pineapple", "dice pineapple"]).await?;
                if menu == 0 {
                    player.message(cx, Some("you slice the pineapple into rings"))?;
                    // The pineapple may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, pineapple_id)?))? == ((-1) as i64) {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::PINEAPPLE_RING.id())?))?;
                    give(cx, Some(player), ItemId::PINEAPPLE_RING.id(), 3)?;
                } else if menu == 1 {
                    player.message(cx, Some("you cut the pineapple into chunks"))?;
                    // The pineapple may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, pineapple_id)?))? == ((-1) as i64) {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::PINEAPPLE_CHUNKS.id())?))?;
                }
            } else if compare_items_ids(cx, item1, item2, ItemId::KNIFE.id(), ItemId::LEMON.id())? {
                player.message(cx, Some("you can slice or dice the lemon"))?;
                let menu: i32 = multi_player_strs(cx, player, &["slice lemon", "dice lemon"]).await?;
                if menu == 0 {
                    player.message(cx, Some("you slice the lemon"))?;
                    // The lemon may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::LEMON.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::LEMON_SLICES.id())?))?;
                } else if menu == 1 {
                    player.message(cx, Some("you cut the lemon into chunks"))?;
                    // The lemon may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::LEMON.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::DICED_LEMON.id())?))?;
                }
            } else if compare_items_ids(cx, item1, item2, ItemId::KNIFE.id(), ItemId::GRAPEFRUIT.id())? {
                player.message(cx, Some("you can slice or dice the grapefruit"))?;
                let menu: i32 = multi_player_strs(cx, player, &["slice grapefruit", "dice grapefruit"]).await?;
                if menu == 0 {
                    player.message(cx, Some("you slice the grapefruit"))?;
                    // The grapefruit may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GRAPEFRUIT.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::GRAPEFRUIT_SLICES.id())?))?;
                } else if menu == 1 {
                    player.message(cx, Some("you cut the grapefruit into chunks"))?;
                    // The grapefruit may be gone by the answer to the menu, a deliberate deviation (design §2, U179).
                    if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::GRAPEFRUIT.id())?))?
                        == ((-1) as i64)
                    {
                        return Ok(());
                    }
                    let _ = player
                        .get_carried_items(cx)?
                        .get_inventory(cx)?
                        .add(cx, Some(Item::new(cx, ItemId::DICED_GRAPEFRUIT.id())?))?;
                }
            }
            Ok(())
        })
    }
}
