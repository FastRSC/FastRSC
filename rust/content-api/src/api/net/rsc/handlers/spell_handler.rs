use crate::api::external::spell_def::SpellDef;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.net.rsc.handlers.SpellHandler`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SpellHandler(pub Handle);
handle!(SpellHandler);
pub fn check_and_remove_runes(cx: &Cx, _player: Player, _spell: Option<SpellDef>) -> Result<bool> {
    crate::eng::api::net::rsc::handlers::spell_handler::check_and_remove_runes(cx, _player, _spell)
}
pub fn finalize_spell(cx: &Cx, _player: Player, _spell: Option<SpellDef>, _message: &str) -> Result<()> {
    crate::eng::api::net::rsc::handlers::spell_handler::finalize_spell(cx, _player, _spell, _message)
}
