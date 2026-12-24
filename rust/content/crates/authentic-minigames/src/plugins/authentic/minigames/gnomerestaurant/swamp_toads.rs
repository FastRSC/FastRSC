// Translated from fastrsc/content/plugins/authentic/minigames/gnomerestaurant/SwampToads.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::ground_item::GroundItem;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::plugins::triggers::take_obj_trigger::TakeObjTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct SwampToads {
    me: Weak<SwampToads>,
}
impl SwampToads {
    pub fn new(cx: &Cx) -> Result<Rc<SwampToads>> {
        Ok(Rc::new_cyclic(|me| SwampToads { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<SwampToads> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpInvTrigger for SwampToads {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::SWAMP_TOAD.id());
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
            if item.get_catalog_id(cx)? == ItemId::SWAMP_TOAD.id() {
                mes(cx, &["you pull the legs off the toad"])?;
                delay(cx, 3).await?;
                player.message(cx, Some("poor toad..at least they'll grow back"))?;
                // The toad may be gone by the end of the pull, a deliberate deviation (design §2, U179).
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::TOAD_LEGS.id())?))?;
            }
            Ok(())
        })
    }
}
impl TakeObjTrigger for SwampToads {
    fn block_take_obj(&self, cx: &Cx, player: Player, i: GroundItem) -> Result<bool> {
        return Ok(i.get_id(cx)? == ItemId::SWAMP_TOAD.id());
    }
    fn on_take_obj<'a>(&'a self, cx: &'a Cx, player: Player, i: GroundItem) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if i.get_id(cx)? == ItemId::SWAMP_TOAD.id() {
                player.message(cx, Some("you pick up the swamp toad"))?;
                if data_conversions::random(cx, 0, 10)? >= 3 {
                    mes(cx, &["but it jumps out of your hands.."])?;
                    delay(cx, 3).await?;
                    player.message(cx, Some("..slippery little blighters"))?;
                } else {
                    i.remove(cx)?;
                    give(cx, Some(player), ItemId::SWAMP_TOAD.id(), 1)?;
                    player.message(cx, Some("you just manage to hold onto it"))?;
                }
            }
            Ok(())
        })
    }
}
