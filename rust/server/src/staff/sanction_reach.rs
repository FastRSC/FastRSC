//! `fastrsc.server.staff.SanctionReach`: the reach of a staff member below a sanction's limits, shared by the
//! commands and the website: a ban, mute, IP ban or IP mute they could not give themselves (for good, or longer
//! than their limit) is neither lifted nor shortened by them, a deliberate deviation (design §2, D-sanction-reach).

use super::staff_rules;

/// A sanction, with its noun, the least group its limits spare, and the longest the groups below may give, in
/// minutes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Ban,
    Mute,
    IpBan,
    IpMute,
}

impl Kind {
    pub const VALUES: [Kind; 4] = [Kind::Ban, Kind::Mute, Kind::IpBan, Kind::IpMute];

    fn noun(self) -> &'static str {
        match self {
            Kind::Ban | Kind::IpBan => "ban",
            Kind::Mute | Kind::IpMute => "mute",
        }
    }

    fn spared(self) -> i32 {
        match self {
            Kind::Ban | Kind::Mute => staff_rules::MOD,
            Kind::IpBan | Kind::IpMute => staff_rules::ADMIN,
        }
    }

    fn minutes(self) -> i64 {
        match self {
            Kind::Ban | Kind::Mute => 10_080,
            Kind::IpBan | Kind::IpMute => 1_440,
        }
    }
}

/// Whether `group` may not change a stored sanction ending `stored` (-1 for good, 0 for none, else wall ms) to one
/// ending `end` (-1 for good, `now` or 0 for a lift): below the kind's limits, the stored one outlasts what they may
/// give, and the new one ends sooner.
pub fn refused(kind: Kind, group: i32, stored: i64, end: i64, now: i64) -> bool {
    if spares(kind, group) {
        return false;
    }
    let beyond = stored == -1 || stored > now.wrapping_add(kind.minutes() * 60_000);
    if !beyond {
        return false;
    }
    end != -1 && (stored == -1 || stored > end)
}

/// Whether `group` is at or above the kind's limits, so that nothing it holds is beyond their reach.
pub fn spares(kind: Kind, group: i32) -> bool {
    group >= 0 && group <= kind.spared()
}

/// Whether a staff member of `staff_group` may not sanction a target of `target_group`: staff of their rank or
/// above (a lower group is a higher rank), a player's group (10) aside. Upstream's test of a target its world holds
/// (`!targetPlayer.isDefaultUser() && player.getGroupID() >= targetPlayer.getGroupID()`, Moderator.java:1240-1245,
/// PlayerModerator.java:409-412, SuperModerator.java:555-558, :657-660), which the commands and the website both
/// ask here.
pub fn protects(staff_group: i32, target_group: i32) -> bool {
    target_group != staff_rules::USER && staff_group >= target_group
}

/// The line refusing it: `who` names the player or the host.
pub fn line(who: &str, kind: Kind) -> String {
    format!("{who} has a longer {} in force.", kind.noun())
}

/// The later of two ends, -1 (for good) the latest.
pub fn later(a: i64, b: i64) -> i64 {
    if a == -1 || b == -1 { -1 } else { a.max(b) }
}
