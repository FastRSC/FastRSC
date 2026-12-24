// Translated from fastrsc/content/plugins/authentic/misc/DiskOfReturning.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct DiskOfReturning {
    me: Weak<DiskOfReturning>,
}
impl DiskOfReturning {
    pub fn new(cx: &Cx) -> Result<Rc<DiskOfReturning>> {
        Ok(Rc::new_cyclic(|me| DiskOfReturning { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DiskOfReturning> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn inside_mines(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok((((player.get_x(cx)? >= 250) && (player.get_x(cx)? <= 315))
            && ((player.get_y(cx)? >= 3325) && (player.get_y(cx)? <= 3400))));
    }
}
impl OpInvTrigger for DiskOfReturning {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? == ItemId::DISK_OF_RETURNING.id() {
                if nn(&player.get_location(cx)?)?.on_black_hole(cx)? {
                    player.message(cx, Some("You spin your disk of returning"))?;
                    // A noted disk is no disk to take, a deliberate deviation (design §2, U182).
                    if !player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::DISK_OF_RETURNING.id(), Some(false))? {
                        return Ok(());
                    }
                    player.teleport_i32_i32_bool(cx, 311, 3348, true)?;
                    let _ = player
                        .get_carried_items(cx)?
                        .remove(cx, Some(Item::new(cx, ItemId::DISK_OF_RETURNING.id())?))?;
                } else {
                    player.message(cx, Some("The disk will only work from in Thordur's black hole"))?;
                }
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::DISK_OF_RETURNING.id());
    }
}
