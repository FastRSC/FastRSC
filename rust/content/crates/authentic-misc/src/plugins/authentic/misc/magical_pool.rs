// Translated from fastrsc/content/plugins/authentic/misc/MagicalPool.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::teleport;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct MagicalPool {
    me: Weak<MagicalPool>,
}
impl MagicalPool {
    pub fn new(cx: &Cx) -> Result<Rc<MagicalPool>> {
        Ok(Rc::new_cyclic(|me| MagicalPool { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MagicalPool> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for MagicalPool {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok((!player.get_config(cx)?.want_openpk_points(cx)?)
            && ((obj.get_id(cx)? == 1166) || (obj.get_id(cx)? == 1155)));
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            if obj.get_id(cx)? == 1155 {
                if player.get_cache(cx)?.has_key(cx, Some("mage_arena"))?
                    && (player.get_cache(cx)?.get_int(cx, "mage_arena")? >= 2)
                {
                    teleport(cx, player, 471, 3385)?;
                    player.message(cx, Some("you are teleported further under ground"))?;
                } else {
                    mes(cx, &["you step into the pool"])?;
                    delay(cx, 2).await?;
                    mes(cx, &["you wet your boots"])?;
                    delay(cx, 2).await?;
                }
            }
            if obj.get_id(cx)? == 1166 {
                mes(cx, &["you step into the sparkling water"])?;
                delay(cx, 2).await?;
                mes(cx, &["you feel energy rush through your veins"])?;
                delay(cx, 2).await?;
                teleport(cx, player, 447, 3373)?;
                player.message(cx, Some("you are teleported to kolodions cave"))?;
            }
            Ok(())
        })
    }
}
