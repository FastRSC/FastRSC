//! `Market` (content/market/Market.java): a view of the engine's market, which queues each task and runs them
//! between ticks.

use crate::api::content::market::market::Market;
use crate::api::model::entity::player::player::Player;
use crate::cx::Cx;
use crate::eng::{engine, handles};
use crate::fault::Result;

/// `addPlayerCollectItemsTask` (Market.java:19-22): the engine's.
pub fn market_add_player_collect_items_task(cx: &Cx, _this: Market, player: Player) -> Result<()> {
    let p = handles::player_id(player)?;
    engine(cx, |w| fastrsc_server::market::add_player_collect_items_task(w, p))
}
