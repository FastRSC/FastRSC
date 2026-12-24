// Translated from fastrsc/content/plugins/authentic/misc/DeadTree.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay_none;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct DeadTree {
    me: Weak<DeadTree>,
}
impl DeadTree {
    pub fn new(cx: &Cx) -> Result<Rc<DeadTree>> {
        Ok(Rc::new_cyclic(|me| DeadTree { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<DeadTree> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for DeadTree {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == 88);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            player.message(cx, Some("The tree seems to lash out at you!"))?;
            delay_none(cx).await?;
            player
                .damage(cx, ((player.get_skills(cx)?.get_level(cx, skill::hits(cx)?.id(cx)?)? as f64) * 0.2) as i32)?;
            player.message(cx, Some("You are badly scratched by the tree"))?;
            Ok(())
        })
    }
}
