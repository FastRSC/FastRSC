use crate::api::database::impl_::mysql::queries::query::Query;
use crate::api::model::entity::player::player::Player;
use crate::api::model::world::world::World;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.database.impl.mysql.queries.logging.GenericLog`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GenericLog(pub Handle);
handle!(GenericLog);
impl GenericLog {
    pub fn new(cx: &Cx, _world: World, _player: Option<Player>, _message: &str) -> Result<GenericLog> {
        crate::eng::api::database::impl_::mysql::queries::logging::generic_log::generic_log_new(
            cx, _world, _player, _message,
        )
    }
}
impl From<GenericLog> for Query {
    fn from(x: GenericLog) -> Query {
        Query(x.0)
    }
}
