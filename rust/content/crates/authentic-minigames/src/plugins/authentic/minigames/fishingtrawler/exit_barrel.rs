// Translated from fastrsc/content/plugins/authentic/minigames/fishingtrawler/ExitBarrel.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::model::entity::game_object::GameObject;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::triggers::op_loc_trigger::OpLocTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct ExitBarrel {
    me: Weak<ExitBarrel>,
}
impl ExitBarrel {
    pub fn new(cx: &Cx) -> Result<Rc<ExitBarrel>> {
        Ok(Rc::new_cyclic(|me| ExitBarrel { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<ExitBarrel> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl OpLocTrigger for ExitBarrel {
    fn block_op_loc(&self, cx: &Cx, player: Player, obj: GameObject, command: String) -> Result<bool> {
        return Ok(obj.get_id(cx)? == 1070);
    }
    fn on_op_loc<'a>(&'a self, cx: &'a Cx, player: Player, obj: GameObject, command: String) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            mes(cx, &["you climb onto the floating barrel"])?;
            delay(cx, 3).await?;
            mes(cx, &["and begin to kick your way to the shore"])?;
            delay(cx, 3).await?;
            mes(cx, &["you make it to the shore tired and weary"])?;
            delay(cx, 3).await?;
            player.teleport(cx, 550, 711)?;
            player.damage(cx, 3)?;
            Ok(())
        })
    }
}
