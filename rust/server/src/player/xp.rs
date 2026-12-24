//! A player's experience in quarter points, as a world holds it (`fastrsc.server.player.Xp`; `Player.xp`).
//!
//! Upstream holds an int (model/Skills.java:25), added to with int arithmetic (:212) and read unsigned against the
//! limit (:214); its clients are sent the int's bits (Payload235Generator.java:207-224). A world with
//! `want_experience_cap` holds that int itself, signed, held at `experience_limit`. A world without it holds the
//! true count, 0 to `i64::MAX`, additions held at the top, where upstream's int goes negative past 2^31 and wraps
//! past 2^32: a deliberate deviation (design §2, D-uncapped-experience). Since the first's values are all ints and the second's are never negative, every
//! view below but the stores is one formula under either.

use fastrsc_world::config::ServerConfig;

/// The most an unsigned int holds: the custom client's ceiling.
pub const UNSIGNED_INT_MAX: i64 = 0xFFFF_FFFF;

/// Whether a world of `config` holds experience uncapped: without `want_experience_cap`.
pub fn uncapped(config: &ServerConfig) -> bool {
    !config.game.want_experience_cap
}

/// `xp` plus `delta`: upstream's int sum without the switch, else the true sum within 0 and the top.
pub fn add(uncapped: bool, xp: i64, delta: i64) -> i64 {
    let sum = xp.wrapping_add(delta);
    if !uncapped {
        return i64::from(sum as i32);
    }
    if ((xp ^ sum) & (delta ^ sum)) < 0 {
        return if delta > 0 { i64::MAX } else { 0 };
    }
    sum.max(0)
}

/// A value set: upstream's int without the switch (a long narrowed as upstream's int arithmetic wraps), else floored
/// at 0.
pub fn set(uncapped: bool, value: i64) -> i64 {
    if uncapped { value.max(0) } else { i64::from(value as i32) }
}

/// Upstream's int of content's API: unsigned with the switch, as upstream compares it against the limit
/// (Skills.java:214).
pub fn from_int(uncapped: bool, value: i32) -> i64 {
    if uncapped { i64::from(value as u32) } else { i64::from(value) }
}

/// The int content reads (`Skills.getExperience`): the value itself without the switch; with it, held at
/// `i32::MAX`.
pub fn as_int(xp: i64) -> i32 {
    xp.min(i64::from(i32::MAX)) as i32
}

/// The int an authentic client (177, 203, 235) is sent: each reads it signed and shows a quarter of it (mudclient177
/// `mudclient.java:10741`, rscplus `Client.java:3650`, rsc-c `stats-tab.c:380-382`), so with the switch the largest
/// it shows rightly, `i32::MAX`, past it; without, the int's bits.
pub fn authentic_wire(xp: i64) -> i32 {
    xp.min(i64::from(i32::MAX)) as i32
}

/// The int the custom client is sent: it reads it unsigned and keeps a quarter of it (PacketHandler.java:1990,
/// :2214, :2317), so with the switch [`UNSIGNED_INT_MAX`] past it; without, the int's bits.
pub fn custom_wire(xp: i64) -> i32 {
    xp.min(UNSIGNED_INT_MAX) as i32
}

/// The count a store keeps, never negative: a capped world's int past 2^31 (a limit past it) negative, read
/// unsigned.
pub fn stored(xp: i64) -> i64 {
    if xp < 0 { xp & UNSIGNED_INT_MAX } else { xp }
}

/// A stored count as the world holds it: with the switch, itself; without, upstream's int, a count past what an
/// unsigned int holds held at its top.
pub fn loaded(uncapped: bool, stored_count: i64) -> i64 {
    let xp = stored(stored_count);
    if uncapped { xp } else { i64::from(xp.min(UNSIGNED_INT_MAX) as i32) }
}
