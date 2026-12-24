// Translated from fastrsc/content/plugins/custom/misc/PeelingTheOnionItems/LeatherVestCrafting.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::compare_items_ids;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::use_inv_trigger::UseInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LeatherVestCrafting {
    me: Weak<LeatherVestCrafting>,
}
impl LeatherVestCrafting {
    pub fn new(cx: &Cx) -> Result<Rc<LeatherVestCrafting>> {
        Ok(Rc::new_cyclic(|me| LeatherVestCrafting { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LeatherVestCrafting> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl UseInvTrigger for LeatherVestCrafting {
    fn on_use_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item1: Item,
        item2: Item,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new_i32_i32(cx, ItemId::LEATHER_ARMOUR.id(), 1)?))?
                != ((-1) as i64)
            {
                give(cx, Some(player), ItemId::LEATHER_VEST.id(), 1)?;
                rune_script::mes(cx, &["You slash the leather armour up into a fashionable vest"])?;
                player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 8, true)?;
            }
            Ok(())
        })
    }
    fn block_use_inv(&self, cx: &Cx, player: Player, inv_index: i32, item1: Item, item2: Item) -> Result<bool> {
        return Ok(player.get_config(cx)?.want_custom_quests(cx)?
            && compare_items_ids(cx, item1, item2, ItemId::KNIFE.id(), ItemId::LEATHER_ARMOUR.id())?);
    }
}
