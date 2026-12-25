//! `Server`, as content reaches it: the world's config, definitions and handlers.

use crate::api::constants::constants::Constants;
use crate::api::content::achievement::achievement_system::AchievementSystem;
use crate::api::database::game_database::GameDatabase;
use crate::api::database::impl_::mysql::my_sql_game_logger::MySqlGameLogger;
use crate::api::event::rsc::handler::game_event_handler::GameEventHandler;
use crate::api::external::entity_handler::EntityHandler;
use crate::api::game_state_updater::GameStateUpdater;
use crate::api::net::discord_service::DiscordService;
use crate::api::net::rsc_packet_filter::RSCPacketFilter;
use crate::api::server::Server;
use crate::api::server_configuration::ServerConfiguration;
use crate::api::service::i_player_service::IPlayerService;
use crate::api::util::pid_shuffler::PidShuffler;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};

pub(crate) fn handle() -> Server {
    Server(handles::make(Tag::Server, 0))
}

fn server(this: Server) -> Result<()> {
    if handles::is(this.0, Tag::Server) { Ok(()) } else { Err(Fault::null()) }
}

pub fn server_get_config(_cx: &Cx, this: Server) -> Result<ServerConfiguration> {
    server(this)?;
    Ok(crate::eng::api::server_configuration::handle())
}

pub fn server_get_entity_handler(_cx: &Cx, this: Server) -> Result<EntityHandler> {
    server(this)?;
    Ok(EntityHandler(handles::make(Tag::EntityHandler, 0)))
}

pub fn server_get_game_event_handler(_cx: &Cx, this: Server) -> Result<GameEventHandler> {
    server(this)?;
    Ok(GameEventHandler(handles::make(Tag::GameEventHandler, 0)))
}

pub fn server_get_constants(_cx: &Cx, this: Server) -> Result<Constants> {
    server(this)?;
    Ok(Constants(handles::make(Tag::Constants, 0)))
}

/// `Server.gameTime`: the engine's game time.
pub fn server_game_time(cx: &Cx, this: Server) -> Result<i64> {
    server(this)?;
    Ok(world(cx, |w| w.game_time()))
}

/// `getGameEpoch` (Server.java:194-196).
pub fn server_get_game_epoch(_cx: &Cx, this: Server) -> Result<i64> {
    server(this)?;
    Ok(fastrsc_server::tick::game_clock::GAME_EPOCH)
}

/// `Server.getName` (Server.java:256, :1187-1189): `server_name`.
pub fn server_get_name(cx: &Cx, this: Server) -> Result<Option<String>> {
    server(this)?;
    Ok(Some(world(cx, |w| w.config.game.server_name.clone())))
}

/// One of the server's parts, each made with the server (ContentModule.java:36-41).
fn part<T: crate::handle::HandleType>(this: Server, tag: Tag) -> Result<T> {
    server(this)?;
    Ok(T::of(handles::make(tag, 0)))
}

pub fn server_get_pid_shuffler(_cx: &Cx, this: Server) -> Result<Option<PidShuffler>> {
    part(this, Tag::PidShuffler).map(Some)
}

pub fn server_get_game_logger(_cx: &Cx, this: Server) -> Result<MySqlGameLogger> {
    part(this, Tag::GameLogger)
}

pub fn server_get_database(_cx: &Cx, this: Server) -> Result<GameDatabase> {
    part(this, Tag::Database)
}

pub fn server_get_game_updater(_cx: &Cx, this: Server) -> Result<Option<GameStateUpdater>> {
    part(this, Tag::GameUpdater).map(Some)
}

pub fn server_get_packet_filter(_cx: &Cx, this: Server) -> Result<Option<RSCPacketFilter>> {
    part(this, Tag::PacketFilter).map(Some)
}

pub fn server_get_player_service(_cx: &Cx, this: Server) -> Result<Option<IPlayerService>> {
    part(this, Tag::PlayerService).map(Some)
}

pub fn server_get_achievement_system(_cx: &Cx, this: Server) -> Result<AchievementSystem> {
    part(this, Tag::AchievementSystem)
}

/// `getDiscordService` (Server.java:276-285, :1067-1069): none unless the config wants one of its webhooks or its
/// bot; the service is over the world's sink for them (ContentModule.java:42-45).
pub fn server_get_discord_service(cx: &Cx, this: Server) -> Result<Option<DiscordService>> {
    server(this)?;
    Ok(world(cx, |w| fastrsc_server::ops::ops_event::wanted(&w.config.discord))
        .then(crate::eng::api::net::discord_service::handle))
}

/// `shutdown` (Server.java:981-1010), the engine's countdown; false while one runs.
pub fn server_shutdown(cx: &Cx, this: Server, seconds: i32) -> Result<bool> {
    server(this)?;
    Ok(world(cx, |w| w.countdown.clone().shutdown(w, seconds)))
}

/// `restart` (Server.java:1012-1042), the engine's countdown, after which the world's host boots it again.
pub fn server_restart(cx: &Cx, this: Server, seconds: i32) -> Result<bool> {
    server(this)?;
    Ok(world(cx, |w| w.countdown.clone().restart(w, seconds)))
}

/// `closeProcess` (Server.java:169-194), the engine's countdown: every world of the process shown the message and
/// its shutdown started, unless one already counts down.
pub fn server_close_process(cx: &Cx, this: Server, seconds: i32, message: &str) -> Result<bool> {
    server(this)?;
    Ok(world(cx, |w| w.countdown.clone().close_process(w, seconds, Some(message))))
}

/// `refreshWebsocketSSLContext` (Server.java:1342-1398): the world's WebSocket certificate and key read again and put
/// in use, the player told until when it is valid, and the reload logged. A world whose port does not listen throws
/// `IllegalStateException`; a certificate out of its validity, its `CertificateException`; any other failure an
/// `Exception`.
pub fn server_refresh_websocket_ssl_context(
    cx: &Cx,
    _this: Server,
    player: crate::api::model::entity::player::player::Player,
) -> Result<()> {
    use fastrsc_server::model::game_world::TlsReload;
    let reloaded = world(cx, |w| w.tls_reload.as_ref().map(|reload| reload()));
    let not_after = match reloaded {
        None => return Err(Fault::not_built("Server.refreshWebsocketSSLContext: the world has no host")),
        Some(Ok(not_after)) => not_after,
        Some(Err(TlsReload::NotListening)) => {
            return Err(Fault::with(crate::fault::Throwable::IllegalStateException, "no WebSocket port listens"));
        }
        Some(Err(TlsReload::Expired(m))) => {
            return Err(Fault::with(crate::fault::Throwable::CertificateExpiredException, m));
        }
        Some(Err(TlsReload::NotYetValid(m))) => {
            return Err(Fault::with(crate::fault::Throwable::CertificateNotYetValidException, m));
        }
        Some(Err(TlsReload::Failed(m))) => return Err(Fault::with(crate::fault::Throwable::Exception, m)),
    };
    player.message(cx, Some("Successfully reloaded websocket certificate files!"))?;
    let until = crate::eng::ext::java::util::date::text(cx, not_after);
    player.message(cx, Some(&format!("Valid until {until}")))?;
    let username = player.get_username(cx)?;
    world(cx, |w| w.log(&format!("Websockets Certificate reloaded by {username}")));
    Ok(())
}

/// Server.java:1103-1105, the packet filter's.
pub fn server_clear_all_ip_bans(cx: &Cx, this: Server) -> Result<i32> {
    server(this)?;
    crate::eng::api::net::rsc_packet_filter::clear_all_ip_bans(cx, crate::eng::api::net::rsc_packet_filter::of_server())
}

/// Server.java:1107-1109, the packet filter's.
pub fn server_clear_all_ip_mutes(cx: &Cx, this: Server) -> Result<i32> {
    server(this)?;
    crate::eng::api::net::rsc_packet_filter::clear_all_ip_mutes(
        cx,
        crate::eng::api::net::rsc_packet_filter::of_server(),
    )
}

/// Server.java:1111-1113.
pub fn server_recalculate_logged_in_counts(cx: &Cx, this: Server) -> Result<i32> {
    server(this)?;
    crate::eng::api::net::rsc_packet_filter::recalculate_logged_in_counts(
        cx,
        crate::eng::api::net::rsc_packet_filter::of_server(),
    )
}

/// Server.java:1115-1117.
pub fn server_get_players_count(cx: &Cx, this: Server, host_address: Option<&str>) -> Result<i32> {
    server(this)?;
    crate::eng::api::net::rsc_packet_filter::rsc_packet_filter_get_players_count(
        cx,
        crate::eng::api::net::rsc_packet_filter::of_server(),
        host_address,
    )
}

/// `Server.serverStartedTime` (Server.java:574): the boot's monotonic clock, in ns, as the world keeps it.
pub fn server_get_server_started_time(cx: &Cx, this: Server) -> Result<i64> {
    server(this)?;
    Ok(world(cx, |w| w.started_nanos))
}

/// `submitSql` (Server.java:1087-1093): the work for the SQL lane, which runs it at the next tick boundary
/// ([`fastrsc_server::sql_lane`]). The pool's future is no one's to read: none.
pub fn server_submit_sql(
    cx: &Cx,
    this: Server,
    runnable: impl Fn(&Cx) -> Result<()> + 'static,
) -> Result<Option<crate::ext::com::google::common::util::concurrent::listenable_future::ListenableFuture>> {
    server(this)?;
    let content = cx.content().clone();
    let regions = crate::regions::held();
    world(cx, |w| {
        // A world on its own has no lane (ContentModule.java:39 hands over a null one).
        if w.sql.is_null() {
            return Err(Fault::null());
        }
        w.sql.submit(Box::new(move |w: &mut fastrsc_server::model::GameWorld| {
            let _in = crate::regions::enter_held(&regions);
            let cx = Cx::new(content.clone());
            cx.lend(w, || runnable(&cx)).map_err(|f| f.to_engine())
        }));
        Ok(())
    })?;
    Ok(None)
}
