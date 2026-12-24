//! `RSCPacketFilter`, as content reaches it: the engine's packet filter (`PacketFilter`), which the server makes as it
//! boots and the world holds (`GameWorld.packet_filter`). A world on its own has none, and each member then throws
//! as the Java facade's read of the world's null filter throws.

use crate::api::net::rsc_packet_filter::RSCPacketFilter;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use crate::lang::Map;
use fastrsc_server::model::GameWorld;
use fastrsc_server::net::packet_filter::{self, PacketFilter};

fn filter(this: RSCPacketFilter) -> Result<()> {
    if handles::is(this.0, Tag::PacketFilter) { Ok(()) } else { Err(Fault::null()) }
}

/// Runs `f` on the world and its filter.
fn with<R>(cx: &Cx, this: RSCPacketFilter, f: impl FnOnce(&mut GameWorld, &mut PacketFilter) -> R) -> Result<R> {
    filter(this)?;
    world(cx, |w| {
        let shared = w.packet_filter.clone().ok_or_else(Fault::null)?;
        let mut held = shared.try_borrow_mut().map_err(|_| {
            Fault::from(fastrsc_server::not_built::unreachable("content runs outside the packet filter's own passes"))
        })?;
        Ok(f(w, &mut held))
    })
}

fn host(h: Option<&str>) -> Result<&str> {
    h.ok_or_else(Fault::null)
}

/// RSCPacketFilter.java:142-147, the engine's: every ban forgotten, `ipbans.txt` read again.
pub fn rsc_packet_filter_reload_ip_bans(cx: &Cx, this: RSCPacketFilter) -> Result<()> {
    with(cx, this, |w, f| f.reload_ip_bans(&*w))
}

/// RSCPacketFilter.java:149-154, the engine's.
pub fn rsc_packet_filter_reload_ip_mutes(cx: &Cx, this: RSCPacketFilter) -> Result<()> {
    with(cx, this, |w, f| f.reload_ip_mutes(&*w))
}

/// RSCPacketFilter.java:198-259, the engine's: `until` in wall ms, -1 for good, 0 lifted.
pub fn rsc_packet_filter_ip_ban_host(
    cx: &Cx,
    this: RSCPacketFilter,
    host_address: Option<&str>,
    until: i64,
    reason: &str,
) -> Result<()> {
    let host = host(host_address)?;
    with(cx, this, |w, f| f.ip_ban_host(&*w, host, until, reason))
}

/// RSCPacketFilter.java:261-323, the engine's.
pub fn rsc_packet_filter_ip_mute_host(
    cx: &Cx,
    this: RSCPacketFilter,
    host_address: Option<&str>,
    until: i64,
    reason: &str,
) -> Result<()> {
    let host = host(host_address)?;
    with(cx, this, |w, f| f.ip_mute_host(&*w, host, until, reason))
}

/// RSCPacketFilter.java:519-531: switched off upstream, so it cleans nothing.
pub fn rsc_packet_filter_clean_idle_connections(_cx: &Cx, this: RSCPacketFilter) -> Result<i32> {
    filter(this)?;
    Ok(0)
}

/// RSCPacketFilter.java:533-560, the engine's: the host's connections that no player online from it holds
/// forgotten, and how many.
pub fn rsc_packet_filter_clean_idle_connections_str(
    cx: &Cx,
    this: RSCPacketFilter,
    host_address: Option<&str>,
) -> Result<i32> {
    let host = host(host_address)?;
    with(cx, this, |_, f| f.clean_idle_connections(host) as i32)
}

/// RSCPacketFilter.java:623-643: the host's connections in the last second, the engine's.
pub fn rsc_packet_filter_get_connections_per_second(
    cx: &Cx,
    this: RSCPacketFilter,
    host_address: Option<&str>,
) -> Result<i32> {
    let host = host(host_address)?;
    with(cx, this, |w, f| f.connections_per_second(&*w, host))
}

/// RSCPacketFilter.java:668-672: the host's open connections, the engine's.
pub fn rsc_packet_filter_get_connection_count(
    cx: &Cx,
    this: RSCPacketFilter,
    host_address: Option<&str>,
) -> Result<i32> {
    let host = host(host_address)?;
    with(cx, this, |_, f| f.connection_count(host))
}

/// RSCPacketFilter.java:702-710: the players logged in from the host, the engine's.
pub fn rsc_packet_filter_get_players_count(cx: &Cx, this: RSCPacketFilter, host_address: Option<&str>) -> Result<i32> {
    let host = host(host_address)?;
    with(cx, this, |_, f| f.players_count(host) as i32)
}

/// RSCPacketFilter.java:712-714: the bans as the engine's map holds them, each host by its key. Content only reads
/// the map it is handed, at once, so it is handed the map as it is now.
pub fn rsc_packet_filter_get_ip_bans(cx: &Cx, this: RSCPacketFilter) -> Result<Map<String, i64>> {
    with(cx, this, |_, f| held(f.ip_bans()))
}

/// RSCPacketFilter.java:728-730: the mutes, as [`rsc_packet_filter_get_ip_bans`].
pub fn rsc_packet_filter_get_ip_mutes(cx: &Cx, this: RSCPacketFilter) -> Result<Map<String, i64>> {
    with(cx, this, |_, f| held(f.ip_mutes()))
}

fn held(h: &packet_filter::Holds) -> Map<String, i64> {
    Map::keyed(h.iter().map(|(k, v)| (k.clone(), *v)).collect(), |k| packet_filter::key(k))
}

/// RSCPacketFilter.java:716-726, the engine's: every IP ban forgotten, the file left as it is; how many there were.
pub(crate) fn clear_all_ip_bans(cx: &Cx, this: RSCPacketFilter) -> Result<i32> {
    with(cx, this, |_, f| f.clear_all_ip_bans() as i32)
}

/// RSCPacketFilter.java:732-742, the engine's.
pub(crate) fn clear_all_ip_mutes(cx: &Cx, this: RSCPacketFilter) -> Result<i32> {
    with(cx, this, |_, f| f.clear_all_ip_mutes() as i32)
}

/// RSCPacketFilter.java:744-774: each host's tracked players dropped that are not online from it, the engine's; the
/// number of hosts any was dropped from. A tracked player is the first online by its hash, in join order.
pub(crate) fn recalculate_logged_in_counts(cx: &Cx, this: RSCPacketFilter) -> Result<i32> {
    with(cx, this, |w, f| {
        let online: Vec<(i64, Option<String>)> =
            w.roster.players().iter().map(|&p| (w.player(p).username_hash, w.player(p).login_ip.clone())).collect();
        f.recalculate_logged_in(&|hash, host| {
            online.iter().find(|(h, _)| *h == hash).is_some_and(|(_, ip)| ip.as_deref() == Some(host))
        }) as i32
    })
}

/// The server's filter, as `Server`'s own members reach it.
pub(crate) fn of_server() -> RSCPacketFilter {
    RSCPacketFilter(handles::make(Tag::PacketFilter, 0))
}
