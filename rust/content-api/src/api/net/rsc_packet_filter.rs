#[allow(unused_imports)]
use crate::handle::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `fastrsc.content.api.net.RSCPacketFilter`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct RSCPacketFilter(pub Handle);
handle!(RSCPacketFilter);
impl RSCPacketFilter {
    pub fn clean_idle_connections(self, cx: &Cx) -> Result<i32> {
        crate::eng::api::net::rsc_packet_filter::rsc_packet_filter_clean_idle_connections(cx, self)
    }
    pub fn clean_idle_connections_str(self, cx: &Cx, _host_address: Option<&str>) -> Result<i32> {
        crate::eng::api::net::rsc_packet_filter::rsc_packet_filter_clean_idle_connections_str(cx, self, _host_address)
    }
    pub fn get_connection_count(self, cx: &Cx, _host_address: Option<&str>) -> Result<i32> {
        crate::eng::api::net::rsc_packet_filter::rsc_packet_filter_get_connection_count(cx, self, _host_address)
    }
    pub fn get_connections_per_second(self, cx: &Cx, _host_address: Option<&str>) -> Result<i32> {
        crate::eng::api::net::rsc_packet_filter::rsc_packet_filter_get_connections_per_second(cx, self, _host_address)
    }
    pub fn get_ip_bans(self, cx: &Cx) -> Result<Map<String, i64>> {
        crate::eng::api::net::rsc_packet_filter::rsc_packet_filter_get_ip_bans(cx, self)
    }
    pub fn get_ip_mutes(self, cx: &Cx) -> Result<Map<String, i64>> {
        crate::eng::api::net::rsc_packet_filter::rsc_packet_filter_get_ip_mutes(cx, self)
    }
    pub fn get_players_count(self, cx: &Cx, _host_address: Option<&str>) -> Result<i32> {
        crate::eng::api::net::rsc_packet_filter::rsc_packet_filter_get_players_count(cx, self, _host_address)
    }
    pub fn ip_ban_host(self, cx: &Cx, _host_address: Option<&str>, _until: i64, _reason: &str) -> Result<()> {
        crate::eng::api::net::rsc_packet_filter::rsc_packet_filter_ip_ban_host(cx, self, _host_address, _until, _reason)
    }
    pub fn ip_mute_host(self, cx: &Cx, _host_address: Option<&str>, _until: i64, _reason: &str) -> Result<()> {
        crate::eng::api::net::rsc_packet_filter::rsc_packet_filter_ip_mute_host(
            cx,
            self,
            _host_address,
            _until,
            _reason,
        )
    }
    pub fn reload_ip_bans(self, cx: &Cx) -> Result<()> {
        crate::eng::api::net::rsc_packet_filter::rsc_packet_filter_reload_ip_bans(cx, self)
    }
    pub fn reload_ip_mutes(self, cx: &Cx) -> Result<()> {
        crate::eng::api::net::rsc_packet_filter::rsc_packet_filter_reload_ip_mutes(cx, self)
    }
}
