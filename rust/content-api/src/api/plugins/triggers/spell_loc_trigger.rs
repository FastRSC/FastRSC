use crate::api::external::spell_def::SpellDef;
use crate::api::model::entity::game_object::GameObject;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.SpellLocTrigger`.
pub trait SpellLocTrigger {
    fn on_spell_loc<'a>(
        &'a self,
        cx: &'a Cx,
        _player: Player,
        _game_object: GameObject,
        _spell: SpellDef,
    ) -> ScriptFuture<'a, ()>;
    fn block_spell_loc(&self, cx: &Cx, _player: Player, _game_object: GameObject, _spell: SpellDef) -> Result<bool>;
}
