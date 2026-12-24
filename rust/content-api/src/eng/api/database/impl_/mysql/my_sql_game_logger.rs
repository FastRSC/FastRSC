//! `MySqlGameLogger` (database/impl/mysql/MySqlGameLogger.java): the game log as content writes to it.

use crate::api::database::impl_::mysql::my_sql_game_logger::MySqlGameLogger;
use crate::api::database::impl_::mysql::queries::query::Query;
use crate::cx::Cx;
use crate::eng::objects::LogQuery;
use crate::eng::world;
use crate::fault::Result;

/// `addQuery` (MySqlGameLogger.java:26-28): the query's row queued for the writer, which a world without a store
/// has none of.
pub fn my_sql_game_logger_add_query(cx: &Cx, _this: MySqlGameLogger, query: Query) -> Result<()> {
    let row = cx.content().heap.get::<LogQuery>(query.0)?.row.clone();
    world(cx, |w| {
        if let Some(logs) = w.social.game_logs.as_mut() {
            logs.add(row);
        }
    });
    Ok(())
}
