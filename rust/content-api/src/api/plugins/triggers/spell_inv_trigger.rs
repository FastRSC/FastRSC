use crate::api::constants::spells::Spells;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.SpellInvTrigger`.
pub trait SpellInvTrigger {
    ///
    /// Called when you cast on an item
    ///
    fn on_spell_inv<'a>(
        &'a self,
        cx: &'a Cx,
        _player: Player,
        _inv_index: i32,
        _item_id: i32,
        _spell_enum: Spells,
    ) -> ScriptFuture<'a, ()>;
    ///
    /// Return true if you wish to prevent the cast
    ///
    /// @return
    ///
    fn block_spell_inv(
        &self,
        cx: &Cx,
        _player: Player,
        _inv_index: i32,
        _item_id: i32,
        _spell_enum: Spells,
    ) -> Result<bool>;
}
