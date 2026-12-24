//! What a login's admission does around `sendLogin` that is the login's own: where a first login lands, the
//! explanation of a name taken from the account, and the IP mute a player takes.

use crate::fault::Fault;
use crate::model::{GameWorld, PlayerId};
use crate::net::packet_filter::PacketFilter;
use crate::protocol::outbound::{Outbound, ServerMessage};

/// A first login lands on tutorial island, or where players respawn with arrive_lumbridge, and opens the appearance
/// screen (LoginPacketHandler.java:95-100, :565-568).
pub fn first_login(world: &mut GameWorld, p: PlayerId) {
    let config = world.config.clone();
    let player = world.player_mut(p);
    if player.last_login != 0 {
        return;
    }
    if config.retro.arrive_lumbridge {
        player.mob.x = config.custom.respawn_location_x;
        player.mob.y = config.custom.respawn_location_y;
    } else {
        player.mob.x = 216;
        player.mob.y = 744;
    }
    player.changing_appearance = true;
}

/// `sendReleasedNameExplanation` (ActionSender.java:2171-2182), after the login's own lines (LoginRequest.java:149):
/// a login by a name taken from the account, released or inappropriate, is told the name it has now.
pub fn released_name_explanation(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let player = world.player_mut(p);
    let why = match player.username_change_type {
        3 => "@cya@Your account was deemed inactive and the name claimed by someone else.",
        1 => "@cya@Your account name was deemed inappropriate and has been changed.",
        _ => return Ok(()),
    };
    let now = format!("@cya@Your username is now @ora@{}@cya@ but can be changed with @mag@::rename", player.username);
    let stop = "@cya@Log in with your new username to stop receiving this message.";
    for message in [why.to_string(), now, stop.to_string()] {
        player.send(&Outbound::ServerMessage(ServerMessage { icon: 0, r#type: 3, message }))?;
    }
    Ok(())
}

/// The "Login Player" event's last step (LoginRequest.java:150-156): a player unmuted whose current or last IP is
/// muted takes that mute's end, the current IP's first, as `setMuteExpires` stores it in both
/// (Player.java:1358-1361).
pub fn ip_mute(world: &mut GameWorld, filter: &PacketFilter, p: PlayerId, current_ip: &str) {
    let current = filter.is_host_ip_muted(world, current_ip);
    let last = filter.is_host_ip_muted(world, &world.player(p).last_ip);
    // Mutes.muteExpires: the mute's end, 0 without one.
    if (current || last) && world.player(p).flags.mute_expires.unwrap_or(0) == 0 {
        let until = filter.ip_mute_of(if current { current_ip } else { &world.player(p).last_ip });
        let flags = &mut world.player_mut(p).flags;
        flags.mute_expires = until;
        flags.global_mute = until;
    }
}
