use crate::api::database::struct_::linked_player::LinkedPlayer;
use crate::api::database::struct_::player_data::PlayerData;
use crate::api::database::struct_::player_friend::PlayerFriend;
use crate::api::database::struct_::player_ips::PlayerIps;
use crate::api::database::struct_::player_login_data::PlayerLoginData;
use crate::api::external::item_loc::ItemLoc;
use crate::api::model::container::item::Item;
use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.database.GameDatabase`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GameDatabase(pub Handle);
handle!(GameDatabase);
impl GameDatabase {
    pub fn add_item_spawn(self, cx: &Cx, _loc: ItemLoc) -> Result<()> {
        crate::eng::api::database::game_database::game_database_add_item_spawn(cx, self, _loc)
    }
    pub fn ban_player(
        self,
        cx: &Cx,
        _user_name_to_ban: &str,
        _banned_by: Player,
        _banned_for_minutes: i64,
        _reply: impl Fn(&Cx, String) -> Result<()> + 'static,
    ) -> Result<()> {
        crate::eng::api::database::game_database::game_database_ban_player(
            cx,
            self,
            _user_name_to_ban,
            _banned_by,
            _banned_for_minutes,
            _reply,
        )
    }
    pub fn ban_players_by_usernames(
        self,
        cx: &Cx,
        _usernames: Option<List<String>>,
        _banned_by: Player,
        _minutes: i32,
    ) -> Result<()> {
        crate::eng::api::database::game_database::game_database_ban_players_by_usernames(
            cx, self, _usernames, _banned_by, _minutes,
        )
    }
    pub fn bank_remove(self, cx: &Cx, _player_database_id: i32, _item: Item) -> Result<()> {
        crate::eng::api::database::game_database::game_database_bank_remove(cx, self, _player_database_id, _item)
    }
    pub fn bank_remove_partial_stack(
        self,
        cx: &Cx,
        _player_database_id: i32,
        _item: Item,
        _amount_to_remove: i32,
    ) -> Result<()> {
        crate::eng::api::database::game_database::game_database_bank_remove_partial_stack(
            cx,
            self,
            _player_database_id,
            _item,
            _amount_to_remove,
        )
    }
    pub fn batch_update_player_mutes(
        self,
        cx: &Cx,
        _usernames: Option<List<String>>,
        _mute_expire_timestamp: i64,
        _mute_type: i32,
    ) -> Result<()> {
        crate::eng::api::database::game_database::game_database_batch_update_player_mutes(
            cx,
            self,
            _usernames,
            _mute_expire_timestamp,
            _mute_type,
        )
    }
    pub fn check_player_mute(self, cx: &Cx, _player_id: i32, _mute_type: i32) -> Result<i64> {
        crate::eng::api::database::game_database::game_database_check_player_mute(cx, self, _player_id, _mute_type)
    }
    pub fn get_player_login_data(self, cx: &Cx, _username: &str) -> Result<Option<PlayerLoginData>> {
        crate::eng::api::database::game_database::game_database_get_player_login_data(cx, self, _username)
    }
    pub fn get_proper_username_capitalization(self, cx: &Cx, _username: &str) -> Result<Option<PlayerFriend>> {
        crate::eng::api::database::game_database::game_database_get_proper_username_capitalization(cx, self, _username)
    }
    pub fn insert_player_mute(self, cx: &Cx, _player_id: i32, _duration: i64, _mute_type: i32) -> Result<()> {
        crate::eng::api::database::game_database::game_database_insert_player_mute(
            cx, self, _player_id, _duration, _mute_type,
        )
    }
    pub fn inventory_remove(self, cx: &Cx, _player_database_id: i32, _item: Item) -> Result<()> {
        crate::eng::api::database::game_database::game_database_inventory_remove(cx, self, _player_database_id, _item)
    }
    pub fn item_purge(self, cx: &Cx, _item: Item) -> Result<()> {
        crate::eng::api::database::game_database::game_database_item_purge(cx, self, _item)
    }
    pub fn linked_players(
        self,
        cx: &Cx,
        _login_ip: Option<&str>,
        _creation_ip: Option<&str>,
    ) -> Result<Arr<Option<LinkedPlayer>>> {
        crate::eng::api::database::game_database::game_database_linked_players(cx, self, _login_ip, _creation_ip)
    }
    pub fn player_id_from_username(self, cx: &Cx, _username: Option<&str>) -> Result<i32> {
        crate::eng::api::database::game_database::game_database_player_id_from_username(cx, self, _username)
    }
    pub fn player_ips(self, cx: &Cx, _username: &str) -> Result<Option<PlayerIps>> {
        crate::eng::api::database::game_database::game_database_player_ips(cx, self, _username)
    }
    pub fn query_batch_insert_player_mutes(
        self,
        cx: &Cx,
        _usernames: Option<List<String>>,
        _mute_expire_timestamp: i64,
        _mute_type: i32,
    ) -> Result<()> {
        crate::eng::api::database::game_database::game_database_query_batch_insert_player_mutes(
            cx,
            self,
            _usernames,
            _mute_expire_timestamp,
            _mute_type,
        )
    }
    pub fn query_check_player_mute(self, cx: &Cx, _player_id: i32, _mute_type: i32) -> Result<i64> {
        crate::eng::api::database::game_database::game_database_query_check_player_mute(
            cx, self, _player_id, _mute_type,
        )
    }
    pub fn query_check_player_mutes_by_usernames(
        self,
        cx: &Cx,
        _usernames: Option<List<String>>,
        _mute_type: i32,
    ) -> Result<Map<String, i64>> {
        crate::eng::api::database::game_database::game_database_query_check_player_mutes_by_usernames(
            cx, self, _usernames, _mute_type,
        )
    }
    pub fn query_copy_password(self, cx: &Cx, _username: &str, _hash: Option<&str>, _salt: Option<&str>) -> Result<()> {
        crate::eng::api::database::game_database::game_database_query_copy_password(cx, self, _username, _hash, _salt)
    }
    pub fn query_load_player_data(self, cx: &Cx, _username: &str) -> Result<Option<PlayerData>> {
        crate::eng::api::database::game_database::game_database_query_load_player_data(cx, self, _username)
    }
    pub fn query_load_player_data_player(self, cx: &Cx, _player: Player) -> Result<PlayerData> {
        crate::eng::api::database::game_database::game_database_query_load_player_data_player(cx, self, _player)
    }
    pub fn remove_item_spawn(self, cx: &Cx, _loc: Option<ItemLoc>) -> Result<()> {
        crate::eng::api::database::game_database::game_database_remove_item_spawn(cx, self, _loc)
    }
    pub fn unmute_players_by_login_ip(self, cx: &Cx, _ip: Option<&str>) -> Result<String> {
        crate::eng::api::database::game_database::game_database_unmute_players_by_login_ip(cx, self, _ip)
    }
    pub fn update_player_mute(self, cx: &Cx, _player_id: i32, _duration: i64, _mute_type: i32) -> Result<()> {
        crate::eng::api::database::game_database::game_database_update_player_mute(
            cx, self, _player_id, _duration, _mute_type,
        )
    }
}
