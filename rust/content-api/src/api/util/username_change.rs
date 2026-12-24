use crate::api::database::struct_::username_change_type::UsernameChangeType;
use crate::api::model::entity::player::player::Player;
use crate::api::server::Server;
use crate::ext::fastrsc::server::model::game_world::GameWorld;
use crate::ext::fastrsc::server::persist::character_store::CharacterStoreRename;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.util.UsernameChange`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct UsernameChange(pub Handle);
handle!(UsernameChange);
impl UsernameChange {
    pub async fn do_change_username(self, cx: &Cx) -> Result<()> {
        crate::eng::api::util::username_change::username_change_do_change_username(cx, self).await
    }
    pub fn new(
        cx: &Cx,
        _command_user: Player,
        _server: Server,
        _target_player_database_id: i32,
        _former_former_name: Option<&str>,
        _former_name: Option<&str>,
        _new_username: Option<&str>,
        _change_type: UsernameChangeType,
        _reason: &str,
    ) -> Result<UsernameChange> {
        crate::eng::api::util::username_change::username_change_new(
            cx,
            _command_user,
            _server,
            _target_player_database_id,
            _former_former_name,
            _former_name,
            _new_username,
            _change_type,
            _reason,
        )
    }
}
pub fn rename(
    cx: &Cx,
    _character_id: i32,
    _former_former_name: Option<&str>,
    _former_name: Option<&str>,
    _new_username: Option<&str>,
    _change_type: UsernameChangeType,
    _time_sec: i64,
    _who_changed: &str,
    _reason: &str,
) -> Result<CharacterStoreRename> {
    crate::eng::api::util::username_change::rename(
        cx,
        _character_id,
        _former_former_name,
        _former_name,
        _new_username,
        _change_type,
        _time_sec,
        _who_changed,
        _reason,
    )
}
pub fn renamed_here(cx: &Cx, _engine: GameWorld, _r: CharacterStoreRename) -> Result<()> {
    crate::eng::api::util::username_change::renamed_here(cx, _engine, _r)
}
