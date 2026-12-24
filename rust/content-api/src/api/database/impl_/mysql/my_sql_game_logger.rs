use crate::api::database::impl_::mysql::queries::query::Query;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.database.impl.mysql.MySqlGameLogger`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct MySqlGameLogger(pub Handle);
handle!(MySqlGameLogger);
impl MySqlGameLogger {
    pub fn add_query(self, cx: &Cx, _query: Query) -> Result<()> {
        crate::eng::api::database::impl_::mysql::my_sql_game_logger::my_sql_game_logger_add_query(cx, self, _query)
    }
}
