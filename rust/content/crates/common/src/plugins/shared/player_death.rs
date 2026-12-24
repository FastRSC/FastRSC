// Translated from fastrsc/content/plugins/shared/PlayerDeath.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::triggers::player_death_trigger::PlayerDeathTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct PlayerDeath {
    me: Weak<PlayerDeath>,
}
impl PlayerDeath {
    pub fn new(cx: &Cx) -> Result<Rc<PlayerDeath>> {
        Ok(Rc::new_cyclic(|me| PlayerDeath { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<PlayerDeath> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl PlayerDeathTrigger for PlayerDeath {
    fn on_player_death<'a>(&'a self, cx: &'a Cx, player: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            Ok(())
            // nothing to do
        })
    }
    fn block_player_death(&self, cx: &Cx, player: Player) -> Result<bool> {
        return Ok(false);
    }
}
