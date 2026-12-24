// Translated from fastrsc/content/plugins/shared/MagePlayer.java by tools/content-tools (RustPort); not edited by hand.

use crate::plugins::shared::attack_player::AttackPlayer;
use fastrsc_content_api::api::constants::spells::Spells;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::plugins::triggers::spell_player_trigger::SpellPlayerTrigger;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct MagePlayer {
    me: Weak<MagePlayer>,
}
impl MagePlayer {
    pub fn new(cx: &Cx) -> Result<Rc<MagePlayer>> {
        Ok(Rc::new_cyclic(|me| MagePlayer { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<MagePlayer> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
impl SpellPlayerTrigger for MagePlayer {
    fn on_spell_player<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        affected_player: Player,
        spell_enum: Spells,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move { Ok(()) })
    }
    fn block_spell_player(&self, cx: &Cx, player: Player, affected_player: Player, spell_enum: Spells) -> Result<bool> {
        return Ok(detached(AttackPlayer::attack_prevented(&cx.detached(), player, affected_player))?);
    }
}
