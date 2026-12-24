use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.WineFermentTrigger`.
pub trait WineFermentTrigger {
    ///
    /// Called when a player has accumulated sufficient progress for a step in wine fermentation
    ///
    fn on_wine_ferment<'a>(&'a self, cx: &'a Cx, _player: Player) -> ScriptFuture<'a, ()>;
    ///
    /// Called when a player has accumulated sufficient progress for a step in wine fermentation
    ///
    /// @return
    ///
    fn block_wine_ferment(&self, cx: &Cx, _player: Player) -> Result<bool>;
}
