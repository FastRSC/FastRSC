// Translated from fastrsc/content/plugins/retro/tasks/WineFermentation.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::triggers::wine_ferment_trigger::WineFermentTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct WineFermentation {
    me: Weak<WineFermentation>,
}
impl WineFermentation {
    pub fn new(cx: &Cx) -> Result<Rc<WineFermentation>> {
        Ok(Rc::new_cyclic(|me| WineFermentation { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<WineFermentation> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn wine_ferment_step(&self, cx: &Cx, player: Player) -> Result<()> {
        // To ferment wine needs 18 zone changes
        if !player.get_cache(cx)?.has_key(cx, Some("part_wine_ferment"))? {
            player.get_cache(cx)?.set(cx, "part_wine_ferment", 1)?;
        } else {
            let parts: i32 = player.get_cache(cx)?.get_int(cx, "part_wine_ferment")?;
            if parts >= 17 {
                player.get_cache(cx)?.remove(cx, Some("part_wine_ferment"))?;
                let _ = player
                    .get_carried_items(cx)?
                    .remove(cx, Some(Item::new(cx, ItemId::BAD_OR_UNFERMENTED_WINE.id())?))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::WINE.id())?))?;
            } else {
                player.get_cache(cx)?.put(cx, "part_wine_ferment", Obj::from(parts + 1))?;
            }
        }
        Ok(())
    }
}
impl WineFermentTrigger for WineFermentation {
    fn on_wine_ferment<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BAD_OR_UNFERMENTED_WINE.id())? {
                self.wine_ferment_step(cx, player)?;
            }
            Ok(())
        })
    }
    fn block_wine_ferment(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::BAD_OR_UNFERMENTED_WINE.id())?);
    }
}
