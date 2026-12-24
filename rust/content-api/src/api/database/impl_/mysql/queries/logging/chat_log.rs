use crate::api::database::impl_::mysql::queries::query::Query;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.database.impl.mysql.queries.logging.ChatLog`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ChatLog(pub Handle);
handle!(ChatLog);
impl ChatLog {
    pub fn new(cx: &Cx, _world: World, _sender: &str, _message: &str) -> Result<ChatLog> {
        crate::eng::api::database::impl_::mysql::queries::logging::chat_log::chat_log_new(cx, _world, _sender, _message)
    }
}
impl From<ChatLog> for Query {
    fn from(x: ChatLog) -> Query {
        Query(x.0)
    }
}
