// Translated from fastrsc/content/plugins/custom/misc/CraftingCape.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct CraftingCape {
    me: Weak<CraftingCape>,
}
impl CraftingCape {
    pub fn new(cx: &Cx) -> Result<Rc<CraftingCape>> {
        Ok(Rc::new_cyclic(|me| CraftingCape { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<CraftingCape> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn can_teleport(&self, cx: &Cx, player: Player) -> Result<bool> {
        if (((nn(&player.get_location(cx)?)?.wilderness_level(cx)? >= 30)
            || nn(&player.get_location(cx)?)?.is_in_fisher_king_realm(cx)?)
            || nn(&player.get_location(cx)?)?.is_inside_grand_tree_ground(cx)?)
            || (nn(&player.get_location(cx)?)?.in_mod_room(cx)? && (!player.is_admin(cx)?))
        {
            mes(cx, &["A mysterious force blocks your teleport!"])?;
            delay(cx, 3).await?;
            mes(cx, &["You can't use this teleport after level 30 wilderness"])?;
            delay(cx, 3).await?;
            return Ok(false);
        }
        if player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::ANA_IN_A_BARREL.id())? > 0 {
            mes(cx, &["You can't teleport while holding Ana,"])?;
            delay(cx, 3).await?;
            mes(cx, &["It's just too difficult to concentrate."])?;
            delay(cx, 3).await?;
            return Ok(false);
        }
        return Ok(true);
    }
    pub async fn check_plague_sample(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.get_carried_items(cx)?.has_catalog_id_i32(cx, ItemId::PLAGUE_SAMPLE.id())? {
            mes(cx, &["the plague sample is too delicate..."])?;
            delay(cx, 3).await?;
            mes(cx, &["it disintegrates in the crossing"])?;
            delay(cx, 3).await?;
            while player.get_carried_items(cx)?.get_inventory(cx)?.count_id_i32(cx, ItemId::PLAGUE_SAMPLE.id())? > 0 {
                let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::PLAGUE_SAMPLE.id())?))?;
            }
        }
        Ok(())
    }
}
impl OpInvTrigger for CraftingCape {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if fastrsc_java::string::equals_ignore_case(&command, "Teleport") && self.can_teleport(cx, player).await? {
                mes(cx, &["With a swish of your cape"])?;
                delay(cx, 3).await?;
                self.check_plague_sample(cx, player).await?;
                if item.get_catalog_id(cx)? == ItemId::CRAFTING_CAPE.id() {
                    player.teleport_i32_i32_bool(cx, 347, 599, true)?;
                    mes(cx, &["You teleport to the Crafting Guild"])?;
                    delay(cx, 3).await?;
                }
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(((item.get_catalog_id(cx)? == ItemId::CRAFTING_CAPE.id())
            && fastrsc_java::string::equals_ignore_case(&command, "Teleport")));
    }
}
