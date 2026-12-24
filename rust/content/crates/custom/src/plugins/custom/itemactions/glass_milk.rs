// Translated from fastrsc/content/plugins/custom/itemactions/GlassMilk.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::healstat;
use fastrsc_content_api::api::plugins::functions::thinkbubble;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct GlassMilk {
    me: Weak<GlassMilk>,
}
impl GlassMilk {
    pub fn new(cx: &Cx) -> Result<Rc<GlassMilk>> {
        Ok(Rc::new_cyclic(|me| GlassMilk { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<GlassMilk> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn handle_glass_milk(cx: &Cx, player: Player, item: Item) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(item))? == ((-1) as i64) {
            return Ok(());
        }
        thinkbubble(cx, Some(item))?;
        player.message(cx, Some("You drink the cold milk"))?;
        give(cx, Some(player), ItemId::BEVERAGE_GLASS.id(), 1)?;
        // heal constant 4
        healstat(cx, player, skill::hits(cx)?.id(cx)?, 2, 0)?;
        Ok(())
    }
}
impl OpInvTrigger for GlassMilk {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        if !fastrsc_java::string::equals_ignore_case(&command, "drink") {
            return Ok(false);
        }
        let id: i32 = item.get_catalog_id(cx)?;
        if id == ItemId::GLASS_MILK.id() {
            return Ok(true);
        }
        return Ok(false);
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
            GlassMilk::handle_glass_milk(cx, player, item)?;
            Ok(())
        })
    }
}
