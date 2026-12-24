use crate::api::model::entity::player::player::Player;
#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.net.DiscordService`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct DiscordService(pub Handle);
handle!(DiscordService);
impl DiscordService {
    pub fn error_log_stack_trace(self, cx: &Cx, _ex: Fault) -> Result<()> {
        crate::eng::api::net::discord_service::discord_service_error_log_stack_trace(cx, self, _ex)
    }
    pub fn monitoring_send_server_behind(self, cx: &Cx, _message: &str, _show_event_data: bool) -> Result<()> {
        crate::eng::api::net::discord_service::discord_service_monitoring_send_server_behind(
            cx,
            self,
            _message,
            _show_event_data,
        )
    }
    pub fn report_baby_mode_change_to_discord(self, cx: &Cx, _sender: Player) -> Result<()> {
        crate::eng::api::net::discord_service::discord_service_report_baby_mode_change_to_discord(cx, self, _sender)
    }
    pub fn report_naughty_word_changed_to_discord(
        self,
        cx: &Cx,
        _sender: Player,
        _word: &str,
        _word_type: i32,
        _added: bool,
    ) -> Result<()> {
        crate::eng::api::net::discord_service::discord_service_report_naughty_word_changed_to_discord(
            cx, self, _sender, _word, _word_type, _added,
        )
    }
    pub fn report_space_filtering_config_change_to_discord(self, cx: &Cx, _sender: Player) -> Result<()> {
        crate::eng::api::net::discord_service::discord_service_report_space_filtering_config_change_to_discord(
            cx, self, _sender,
        )
    }
    pub fn send_message(self, cx: &Cx, _message: &str) -> Result<()> {
        crate::eng::api::net::discord_service::discord_service_send_message(cx, self, _message)
    }
    pub fn staff_action_log(self, cx: &Cx, _player: Player, _message: &str) -> Result<()> {
        crate::eng::api::net::discord_service::discord_service_staff_action_log(cx, self, _player, _message)
    }
}
