// Translated from fastrsc/content/plugins/shared/PlayerLogin.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::triggers::player_login_trigger::PlayerLoginTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct PlayerLogin {
    me: Weak<PlayerLogin>,
}
impl PlayerLogin {
    pub fn new(cx: &Cx) -> Result<Rc<PlayerLogin>> {
        Ok(Rc::new_cyclic(|me| PlayerLogin { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<PlayerLogin> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl PlayerLoginTrigger for PlayerLogin {
    fn on_player_login<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // nothing to do
        })
    }
    fn block_player_login(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(false);
    }
}
