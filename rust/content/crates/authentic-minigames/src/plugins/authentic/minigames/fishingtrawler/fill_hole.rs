// Translated from fastrsc/content/plugins/authentic/minigames/fishingtrawler/FillHole.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::delloc;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct FillHole {
    me: Weak<FillHole>,
}
impl FillHole {
    pub fn new(cx: &Cx) -> Result<Rc<FillHole>> {
        Ok(Rc::new_cyclic(|me| FillHole { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<FillHole> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for FillHole {
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SWAMP_PASTE.id())?))?
                != ((-1) as i64)
            {
                delloc(cx, Some(obj))?;
                player.message(cx, Some("you fill the hole with swamp paste"))?;
            } else {
                player.message(cx, Some("you'll need some swamp paste to fill that"))?;
            }
            delay_none(cx).await?;
            Ok(())
        })
    }
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((obj.get_id(cx)? == 1077) || (obj.get_id(cx)? == 1071));
    }
}
