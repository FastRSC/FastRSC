// Translated from fastrsc/content/plugins/authentic/misc/LeafyPalmTree.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::addobject;
use fastrsc_content_api::api::plugins::functions::changeloc;
use fastrsc_content_api::api::plugins::functions::config;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct LeafyPalmTree {
    me: Weak<LeafyPalmTree>,
}
impl LeafyPalmTree {
    pub fn new(cx: &Cx) -> Result<Rc<LeafyPalmTree>> {
        Ok(Rc::new_cyclic(|me| LeafyPalmTree { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<LeafyPalmTree> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for LeafyPalmTree {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == 1176);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 1176 {
                mes(cx, &["You give the palm tree a good shake."])?;
                delay(cx, 2).await?;
                mes(cx, &["A palm leaf falls down."])?;
                delay_none(cx).await?;
                addobject(cx, ItemId::PALM_TREE_LEAF.id(), 1, obj.get_x(cx)?, obj.get_y(cx)?, player)?;
                changeloc(cx, Some(obj), nn(&config(cx)?)?.scaled_game_ms(cx, 15000)? as i32, 33)?;
            }
            Ok(())
        })
    }
}
