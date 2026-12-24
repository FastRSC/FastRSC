// Translated from fastrsc/content/plugins/custom/misc/AgilityCape.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct AgilityCape {
    me: Weak<AgilityCape>,
}
impl AgilityCape {
    pub fn new(cx: &Cx) -> Result<Rc<AgilityCape>> {
        Ok(Rc::new_cyclic(|me| AgilityCape { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<AgilityCape> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub async fn can_teleport(&self, cx: &Cx, player: Player) -> Result<bool> {
        if (((nn(&player.get_location(cx)?)?.wilderness_level(cx)? >= 30)
            || nn(&player.get_location(cx)?)?.is_in_fisher_king_realm(cx)?)
            || nn(&player.get_location(cx)?)?.is_inside_grand_tree_ground(cx)?)
            || (nn(&player.get_location(cx)?)?.in_mod_room(cx)? && (!player.is_admin(cx)?))
        {
            mes(cx, &["A mysterious force blocks your teleport!"])?;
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
}
impl OpInvTrigger for AgilityCape {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if item.get_catalog_id(cx)? != ItemId::AGILITY_CAPE.id() {
                return Ok(());
            }
            if self.can_teleport(cx, player).await? {
                mes(cx, &["You turn on the spot"])?;
                delay(cx, 3).await?;
                if rune_script::ifrandom(cx, 2)? {
                    mes(cx, &["And trip!"])?;
                    player.damage(cx, 1)?;
                    rune_script::say(cx, &["ouch"]).await?;
                    mes(cx, &["Aren't you supposed to be good at balancing?"])?;
                    return Ok(());
                }
                player.teleport_i32_i32_bool(cx, 591, 765, true)?;
                mes(cx, &["You teleport to the Yanille agility dungeon"])?;
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::AGILITY_CAPE.id());
    }
}
