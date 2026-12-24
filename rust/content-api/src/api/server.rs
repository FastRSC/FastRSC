use crate::api::constants::constants::Constants;
use crate::api::content::achievement::achievement_system::AchievementSystem;
use crate::api::database::game_database::GameDatabase;
use crate::api::database::impl_::mysql::my_sql_game_logger::MySqlGameLogger;
use crate::api::event::rsc::handler::game_event_handler::GameEventHandler;
use crate::api::external::entity_handler::EntityHandler;
use crate::api::game_state_updater::GameStateUpdater;
use crate::api::model::entity::player::player::Player;
use crate::api::net::discord_service::DiscordService;
use crate::api::net::rsc_packet_filter::RSCPacketFilter;
use crate::api::server_configuration::ServerConfiguration;
use crate::api::service::i_player_service::IPlayerService;
use crate::api::util::pid_shuffler::PidShuffler;
use crate::ext::com::google::common::util::concurrent::listenable_future::ListenableFuture;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.Server`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Server(pub Handle);
handle!(Server);
impl Server {
    pub fn clear_all_ip_bans(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server::server_clear_all_ip_bans(cx, self)
    }
    pub fn clear_all_ip_mutes(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server::server_clear_all_ip_mutes(cx, self)
    }
    pub fn close_process(self, cx: &Cx, _seconds: i32, _message: &str) -> Result<bool> {
        crate::eng::api::server::server_close_process(cx, self, _seconds, _message)
    }
    pub fn game_time(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::server::server_game_time(cx, self)
    }
    pub fn get_achievement_system(self, cx: &Cx) -> Result<AchievementSystem> {
        crate::eng::api::server::server_get_achievement_system(cx, self)
    }
    pub fn get_config(self, cx: &Cx) -> Result<ServerConfiguration> {
        crate::eng::api::server::server_get_config(cx, self)
    }
    pub fn get_constants(self, cx: &Cx) -> Result<Constants> {
        crate::eng::api::server::server_get_constants(cx, self)
    }
    pub fn get_database(self, cx: &Cx) -> Result<GameDatabase> {
        crate::eng::api::server::server_get_database(cx, self)
    }
    pub fn get_discord_service(self, cx: &Cx) -> Result<Option<DiscordService>> {
        crate::eng::api::server::server_get_discord_service(cx, self)
    }
    pub fn get_entity_handler(self, cx: &Cx) -> Result<EntityHandler> {
        crate::eng::api::server::server_get_entity_handler(cx, self)
    }
    pub fn get_game_epoch(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::server::server_get_game_epoch(cx, self)
    }
    pub fn get_game_event_handler(self, cx: &Cx) -> Result<GameEventHandler> {
        crate::eng::api::server::server_get_game_event_handler(cx, self)
    }
    pub fn get_game_logger(self, cx: &Cx) -> Result<MySqlGameLogger> {
        crate::eng::api::server::server_get_game_logger(cx, self)
    }
    pub fn get_game_updater(self, cx: &Cx) -> Result<Option<GameStateUpdater>> {
        crate::eng::api::server::server_get_game_updater(cx, self)
    }
    pub fn get_name(self, cx: &Cx) -> Result<Option<String>> {
        crate::eng::api::server::server_get_name(cx, self)
    }
    pub fn get_packet_filter(self, cx: &Cx) -> Result<Option<RSCPacketFilter>> {
        crate::eng::api::server::server_get_packet_filter(cx, self)
    }
    pub fn get_pid_shuffler(self, cx: &Cx) -> Result<Option<PidShuffler>> {
        crate::eng::api::server::server_get_pid_shuffler(cx, self)
    }
    pub fn get_player_service(self, cx: &Cx) -> Result<Option<IPlayerService>> {
        crate::eng::api::server::server_get_player_service(cx, self)
    }
    pub fn get_players_count(self, cx: &Cx, _host_address: Option<&str>) -> Result<i32> {
        crate::eng::api::server::server_get_players_count(cx, self, _host_address)
    }
    pub fn get_server_started_time(self, cx: &Cx) -> Result<i64> {
        crate::eng::api::server::server_get_server_started_time(cx, self)
    }
    pub fn recalculate_logged_in_counts(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::server::server_recalculate_logged_in_counts(cx, self)
    }
    pub fn refresh_websocket_ssl_context(self, cx: &Cx, _player: Player) -> Result<()> {
        crate::eng::api::server::server_refresh_websocket_ssl_context(cx, self, _player)
    }
    pub fn restart(self, cx: &Cx, _seconds: i32) -> Result<bool> {
        crate::eng::api::server::server_restart(cx, self, _seconds)
    }
    pub fn shutdown(self, cx: &Cx, _seconds: i32) -> Result<bool> {
        crate::eng::api::server::server_shutdown(cx, self, _seconds)
    }
    pub fn submit_sql(
        self,
        cx: &Cx,
        _runnable: impl Fn(&Cx) -> Result<()> + 'static,
    ) -> Result<Option<ListenableFuture>> {
        crate::eng::api::server::server_submit_sql(cx, self, _runnable)
    }
}
