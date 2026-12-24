use crate::api::database::impl_::mysql::queries::query::Query;
use crate::api::model::entity::player::player::Player;
use crate::ext::fastrsc::server::persist::character_store::CharacterStoreChangeOutcome;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.database.impl.mysql.queries.logging.StaffLog`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct StaffLog(pub Handle);
handle!(StaffLog);
impl StaffLog {
    pub fn new(cx: &Cx, _staff_member: Player, _action: i32, _extra: Option<&str>) -> Result<StaffLog> {
        crate::eng::api::database::impl_::mysql::queries::logging::staff_log::staff_log_new(
            cx,
            _staff_member,
            _action,
            _extra,
        )
    }
    pub fn new_player_i32_player(
        cx: &Cx,
        _staff_member: Player,
        _action: i32,
        _affected_player: Option<Player>,
    ) -> Result<StaffLog> {
        crate::eng::api::database::impl_::mysql::queries::logging::staff_log::staff_log_new_player_i32_player(
            cx,
            _staff_member,
            _action,
            _affected_player,
        )
    }
    pub fn new_player_i32_player_str(
        cx: &Cx,
        _staff_member: Player,
        _action: i32,
        _affected_player: Option<Player>,
        _extra: Option<&str>,
    ) -> Result<StaffLog> {
        crate::eng::api::database::impl_::mysql::queries::logging::staff_log::staff_log_new_player_i32_player_str(
            cx,
            _staff_member,
            _action,
            _affected_player,
            _extra,
        )
    }
}
pub fn elsewhere(
    cx: &Cx,
    _staff_member: Player,
    _action: i32,
    _o: CharacterStoreChangeOutcome,
    _extra: Option<&str>,
) -> Result<StaffLog> {
    crate::eng::api::database::impl_::mysql::queries::logging::staff_log::elsewhere(
        cx,
        _staff_member,
        _action,
        _o,
        _extra,
    )
}
impl From<StaffLog> for Query {
    fn from(x: StaffLog) -> Query {
        Query(x.0)
    }
}
