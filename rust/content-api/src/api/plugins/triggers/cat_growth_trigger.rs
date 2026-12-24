use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.plugins.triggers.CatGrowthTrigger`.
pub trait CatGrowthTrigger {
    ///
    /// Called when a player has accumulated sufficient activity to advance kitten growth
    ///
    fn on_cat_growth<'a>(&'a self, cx: &'a Cx, _player: Player) -> ScriptFuture<'a, ()>;
    ///
    /// Called when a player has accumulated sufficient activity to advance kitten growth
    ///
    /// @return
    ///
    fn block_cat_growth(&self, cx: &Cx, _player: Player) -> Result<bool>;
}
