// Translated from fastrsc/content/plugins/shared/RangePlayer.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::shared::attack_player::AttackPlayer;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::triggers::player_range_player_trigger::PlayerRangePlayerTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct RangePlayer {
    me: Weak<RangePlayer>,
}
impl RangePlayer {
    pub fn new(cx: &Cx) -> Result<Rc<RangePlayer>> {
        Ok(Rc::new_cyclic(|me| RangePlayer { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<RangePlayer> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl PlayerRangePlayerTrigger for RangePlayer {
    fn on_player_range_player<'a>(&'a self, cx: &'a Cx, player: Player, affected_mob: Player) -> ScriptFuture<'a, ()> {
        Box::pin(async move { Ok(()) })
    }
    fn block_player_range_player(&self, cx: &Cx, player: Player, affected_mob: Player) -> Result<bool> {
        return Ok(detached(AttackPlayer::attack_prevented(&cx.detached(), player, affected_mob))?);
    }
}
