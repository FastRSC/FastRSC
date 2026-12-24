use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.content.market.Market`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Market(pub Handle);
handle!(Market);
impl Market {
    pub fn add_player_collect_items_task(self, cx: &Cx, _player: Player) -> Result<()> {
        crate::eng::api::content::market::market::market_add_player_collect_items_task(cx, self, _player)
    }
}
