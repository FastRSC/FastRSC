// Translated from fastrsc/content/plugins/shared/PlayerLogout.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::triggers::player_logout_trigger::PlayerLogoutTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct PlayerLogout {
    me: Weak<PlayerLogout>,
}
impl PlayerLogout {
    pub fn new(cx: &Cx) -> Result<Rc<PlayerLogout>> {
        Ok(Rc::new_cyclic(|me| PlayerLogout { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<PlayerLogout> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl PlayerLogoutTrigger for PlayerLogout {
    fn on_player_logout<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // nothing to do
        })
    }
    fn block_player_logout(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(false);
    }
}
