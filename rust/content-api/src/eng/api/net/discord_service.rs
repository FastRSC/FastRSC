//! `DiscordService` (content-api's net/DiscordService.java): upstream's `DiscordService`
//! (com/openrsc/server/net/DiscordService.java) as ported content calls it: each call made into an
//! [`OpsEvent`] for the world's sink, which posts it to Discord's webhooks where the conf wants them
//! (`fastrsc_server::host::discord_webhooks`). A world has one only when its conf wants a webhook or the bot
//! (Server.java:276-285), so content's `getDiscordService() != null` reads as upstream's.

use crate::api::model::entity::player::player::Player;
use crate::api::net::discord_service::DiscordService;
use crate::api::util::message_filter_type;
use crate::cx::Cx;
use crate::eng::handles::{self, Tag};
use crate::eng::world;
use crate::fault::{Fault, Result};
use fastrsc_server::model::GameWorld;
use fastrsc_server::ops::ops_event::OpsEvent;

pub(crate) fn handle() -> DiscordService {
    DiscordService(handles::make(Tag::DiscordService, 0))
}

fn service(this: DiscordService) -> Result<()> {
    if handles::is(this.0, Tag::DiscordService) { Ok(()) } else { Err(Fault::null()) }
}

/// The event `make` makes of the world, at the wall clock and with the world's `server_name`, to the world's sink.
fn send(cx: &Cx, make: impl FnOnce(&GameWorld, i64, String) -> Option<OpsEvent>) {
    world(cx, |w| {
        if let Some(event) = make(w, w.wall_time(), w.config.game.server_name.clone()) {
            w.ops_events.accept(event);
        }
    });
}

/// DiscordService.java:350-360: the bot's chat channel.
pub fn discord_service_send_message(cx: &Cx, this: DiscordService, message: &str) -> Result<()> {
    service(this)?;
    send(cx, |_, at, world| Some(OpsEvent::CrossChat { at, world, text: message.to_string() }));
    Ok(())
}

/// DiscordService.java:471-501.
pub fn discord_service_staff_action_log(cx: &Cx, this: DiscordService, player: Player, message: &str) -> Result<()> {
    service(this)?;
    let p = handles::player_id(player)?;
    send(cx, |w, at, world| {
        let player = w.player(p);
        Some(OpsEvent::StaffAction {
            at,
            world,
            group: player.group_id,
            player: player.username.clone(),
            text: message.to_string(),
        })
    });
    Ok(())
}

/// DiscordService.java:529-540: the exception as `Throwable.toString` prints it; content's faults carry no stack, so
/// its trace is `Arrays.toString` of none.
pub fn discord_service_error_log_stack_trace(cx: &Cx, this: DiscordService, ex: Fault) -> Result<()> {
    service(this)?;
    let error = match &ex.message {
        Some(m) => format!("{}: {m}", ex.kind.java_name()),
        None => ex.kind.java_name().to_string(),
    };
    send(cx, |_, at, world| Some(OpsEvent::Failure { at, world, error, trace: "[]".to_string() }));
    Ok(())
}

/// DiscordService.java:548-550. The event handler's profile it adds with `showEventData` is the core's tick
/// monitor's; content never asks for it (Development.java:209).
pub fn discord_service_monitoring_send_server_behind(
    cx: &Cx,
    this: DiscordService,
    message: &str,
    show_event_data: bool,
) -> Result<()> {
    service(this)?;
    if show_event_data {
        return Err(Fault::from(fastrsc_server::not_built::unreachable(
            "content sends a monitoring line without the event handler's profile (Development.java:209)",
        )));
    }
    send(cx, |_, at, world| Some(OpsEvent::Monitoring { at, world, text: message.to_string() }));
    Ok(())
}

/// DiscordService.java:879-937.
pub fn discord_service_report_naughty_word_changed_to_discord(
    cx: &Cx,
    this: DiscordService,
    sender: Player,
    word: &str,
    word_type: i32,
    added: bool,
) -> Result<()> {
    service(this)?;
    let p = handles::player_id(sender)?;
    let list = match word_type {
        message_filter_type::GOODWORD => "goodword",
        message_filter_type::BADWORD => "badword",
        _ => "alertword",
    };
    send(cx, |w, at, world| {
        Some(OpsEvent::FilterWordChanged {
            at,
            world,
            player: w.player(p).username.clone(),
            list: list.to_string(),
            word: word.to_string(),
            added,
        })
    });
    Ok(())
}

/// DiscordService.java:977-1005: only where chat is filtered.
pub fn discord_service_report_space_filtering_config_change_to_discord(
    cx: &Cx,
    this: DiscordService,
    sender: Player,
) -> Result<()> {
    service(this)?;
    let p = handles::player_id(sender)?;
    send(cx, |w, at, world| {
        w.config.game.server_sided_word_filtering.then(|| OpsEvent::SpaceFilteringChanged {
            at,
            world,
            player: w.player(p).username.clone(),
            on: w.social.word_filter.space_filtering.unwrap_or(w.config.game.server_sided_word_space_filtering),
        })
    });
    Ok(())
}

/// DiscordService.java:1007-1035: only where chat is filtered.
pub fn discord_service_report_baby_mode_change_to_discord(cx: &Cx, this: DiscordService, sender: Player) -> Result<()> {
    service(this)?;
    let p = handles::player_id(sender)?;
    send(cx, |w, at, world| {
        w.config.game.server_sided_word_filtering.then(|| OpsEvent::BabyModeChanged {
            at,
            world,
            player: w.player(p).username.clone(),
            threshold: w.social.baby_mode_level_threshold(&w.config),
        })
    });
    Ok(())
}
