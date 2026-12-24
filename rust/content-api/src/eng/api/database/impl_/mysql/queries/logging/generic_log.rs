//! `GenericLog` (database/impl/mysql/queries/logging/GenericLog.java): a `generic_logs` row, made as the query is.

use crate::api::database::impl_::mysql::queries::logging::generic_log::GenericLog;
use crate::api::model::entity::player::player::Player;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::objects::LogQuery;
use crate::eng::{engine, handles};
use crate::fault::Result;
use fastrsc_server::persist::game_log_row::{GameLogRow, Table, Value};

/// `new GenericLog(world, player, message)` (GenericLog.java:19-25): a line about a player names its character as
/// the row's actor.
pub fn generic_log_new(cx: &Cx, _world: World, player: Option<Player>, message: &str) -> Result<GenericLog> {
    let player = player.map(handles::player_id).transpose()?;
    let row = engine(cx, |w| {
        let actor = player.map_or(0, |p| w.player(p).database_id());
        GameLogRow::of(
            Table::GenericLogs,
            w.wall_time().wrapping_div(1000),
            actor,
            0,
            vec![Value::Text(message.to_string())],
        )
    })?;
    Ok(cx.content().heap.alloc(LogQuery { row }))
}
