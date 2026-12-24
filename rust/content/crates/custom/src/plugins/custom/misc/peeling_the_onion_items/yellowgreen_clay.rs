// Translated from fastrsc/content/plugins/custom/misc/PeelingTheOnionItems/YellowgreenClay.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::rune_script;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct YellowgreenClay {
    me: Weak<YellowgreenClay>,
}
impl YellowgreenClay {
    pub fn new(cx: &Cx) -> Result<Rc<YellowgreenClay>> {
        Ok(Rc::new_cyclic(|me| YellowgreenClay { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<YellowgreenClay> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpInvTrigger for YellowgreenClay {
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            rune_script::mes(cx, &["Would you like to shape the clay?"])?;
            let multi: i32 = functions::multi_player_strs(cx, player, &["Yes", "No"]).await?;
            if multi == 0 {
                if player.get_level(cx, skill::crafting(cx)?.id(cx)?)? < 5 {
                    rune_script::mes(
                        cx,
                        &["You must have at least level 5 crafting to successfully sculpt Ogre Ears"],
                    )?;
                    return Ok(());
                }
                if player.get_carried_items(cx)?.remove(cx, Some(item))? != ((-1) as i64) {
                    give(cx, Some(player), ItemId::OGRE_EARS.id(), 1)?;
                    player.inc_exp(cx, skill::crafting(cx)?.id(cx)?, 40, true)?;
                    rune_script::mes(cx, &["You sculpt the clay into a beautiful pair of ogre ears"])?;
                }
            }
            Ok(())
        })
    }
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(item.get_catalog_id(cx)? == ItemId::YELLOWGREEN_CLAY.id());
    }
}
