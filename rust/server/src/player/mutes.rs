//! `fastrsc.server.player.Mutes`: a player's mutes, its user's (Player.java:1346-1376, :2120-2136), on wall time,
//! a mute's end being stored.

use crate::model::{GameWorld, Player};

/// `getMuteExpires`: the mute's end, 0 without one; -1 is permanent.
pub fn mute_expires(p: &Player) -> i64 {
    p.flags.mute_expires.unwrap_or(0)
}

/// `isMuted`.
pub fn is_muted(world: &GameWorld, p: &Player) -> bool {
    match mute_expires(p) {
        0 => false,
        -1 => true,
        expires => expires.wrapping_sub(world.wall_time()) > 0,
    }
}

/// `isGlobalMuted` (Player.java:2130-2136): a global mute stored that is for good or has not ended.
pub fn is_global_muted(world: &GameWorld, p: &Player) -> bool {
    p.flags.global_mute.is_some_and(|g| g.wrapping_sub(world.wall_time()) > 0 || g == -1)
}

/// `isShadowMuted`.
pub fn is_shadow_muted(p: &Player) -> bool {
    p.flags.shadow_mute == Some(true)
}
