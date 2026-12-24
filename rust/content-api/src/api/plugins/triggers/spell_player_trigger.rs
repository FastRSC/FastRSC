use crate::api::constants::spells::Spells;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.SpellPlayerTrigger`.
pub trait SpellPlayerTrigger {
    ///
    /// Called when you mage a Player
    ///
    fn on_spell_player<'a>(
        &'a self,
        cx: &'a Cx,
        _player: Player,
        _affected_player: Player,
        _spell_enum: Spells,
    ) -> ScriptFuture<'a, ()>;
    ///
    /// Return true if you wish to prevent the cast
    ///
    /// @return
    ///
    fn block_spell_player(
        &self,
        cx: &Cx,
        _player: Player,
        _affected_player: Player,
        _spell_enum: Spells,
    ) -> Result<bool>;
}
