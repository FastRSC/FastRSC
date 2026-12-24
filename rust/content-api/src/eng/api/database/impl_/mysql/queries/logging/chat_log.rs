//! `ChatLog` (database/impl/mysql/queries/logging/ChatLog.java): a `chat_logs` row, made as the query is.

use crate::api::database::impl_::mysql::queries::logging::chat_log::ChatLog;
use crate::api::model::world::world::World;
use crate::cx::Cx;
use crate::eng::engine;
use crate::eng::objects::LogQuery;
use crate::fault::Result;
use fastrsc_server::persist::game_log_row::{GameLogRow, Table, Value};

/// `new ChatLog(world, sender, message)` (ChatLog.java:21-28): the sender's character where a player by the name is
/// online here, else 0 and the name alone.
pub fn chat_log_new(cx: &Cx, _world: World, sender: &str, message: &str) -> Result<ChatLog> {
    let row = engine(cx, |w| {
        let sender_id = w.online_by_name(sender).map_or(0, |p| w.player(p).database_id());
        GameLogRow::of(
            Table::ChatLogs,
            w.wall_time().wrapping_div(1000),
            sender_id,
            0,
            vec![Value::Text(sender.to_string()), Value::Text(message.to_string())],
        )
    })?;
    Ok(cx.content().heap.alloc(LogQuery { row }))
}
