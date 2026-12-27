//! Why a hosted bot whose seat is gone waits to log in again rather than stop (docs/hosted-engine.md §12.5), one rule
//! both sides read: the engine parks such a bot, its script and its memory kept, and the server's hub wakes it as what
//! holds it clears. A bot stops for good only where its owner, its script or the game ended it, or where it can never
//! usefully log in: its owner's stop, its script's own logout, end or fault, a ban, a kick. Everything else is the
//! server's trouble, or passes, and the bot waits; the game's idle logout too, after a back-off its row keeps.

use crate::{END_CLOSED, END_REFUSED, STATE_FAULTED, STATE_STOPPED};

/// A CLOSED code (`link::frames`' `CLOSED_*`, the server's `closed_code`) as this rule names them.
const CLOSED_LOGOUT: u8 = 1;
const CLOSED_IDLE: u8 = 2;
const CLOSED_KICKED: u8 = 5;
const CLOSED_BANNED: u8 = 6;
/// A login answer a REFUSED carries (the server's `logins` constants).
const ANSWER_ONLINE_LIMIT: u8 = 6;
const ANSWER_TEMP_BANNED: u8 = 11;
const ANSWER_PERM_BANNED: u8 = 12;
const ANSWER_WORLD_FULL: u8 = 14;
/// Every world a hosted bot is assigned is a members' world: this refusal is its world's conf at fault, which the hub
/// logs as such, and the bot waits as for any of the server's trouble.
pub const ANSWER_MEMBERS_ONLY: u8 = 15;

/// What a waiting bot waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hold {
    /// Its world is full: a slot freeing lets it in, the slots given round the owners in turn.
    Full,
    /// Its user has their online limit's characters in: one of theirs leaving lets it in.
    Limit,
    /// The server's own trouble, or one that passes (a time-out, a lost link, a restart, a refusal of the moment): it
    /// tries again after a while, longer each time, to a cap.
    Again,
    /// The game logged it out idle: it starts again once a back-off has passed, doubling with each idle logout in a
    /// row, which its row keeps and its realm's reader waits out (backbone's `hosted_desired`); its engine lets it go.
    Idle,
}

/// What holds back a bot whose STATUS is `state`, `end`, `code` and `why`; None where it stops for good, or is not
/// stopped.
pub fn hold(state: u8, end: u8, code: u8, why: &str) -> Option<Hold> {
    match state {
        STATE_FAULTED => engine_fault(why).then_some(Hold::Again),
        STATE_STOPPED => match end {
            END_CLOSED => match code {
                CLOSED_LOGOUT | CLOSED_KICKED | CLOSED_BANNED => None,
                CLOSED_IDLE => Some(Hold::Idle),
                _ => Some(Hold::Again),
            },
            END_REFUSED => match code {
                ANSWER_TEMP_BANNED | ANSWER_PERM_BANNED => None,
                ANSWER_WORLD_FULL => Some(Hold::Full),
                ANSWER_ONLINE_LIMIT => Some(Hold::Limit),
                _ => Some(Hold::Again),
            },
            // Let go of where its leaving's logout was refused: it was leaving, by its script or its owner's stop.
            _ => None,
        },
        _ => None,
    }
}

/// The longest back-off of a bot logged out idle.
pub const IDLE_MOST_MS: i64 = 4 * 3_600_000;

/// The back-off after a bot's `n`th idle logout in a row, from 1, on a world whose `idle_timer` is `idle_ms`: the
/// idle period, twice as long with each, to [`IDLE_MOST_MS`] (`HostedDesired.idleWaitMs`).
pub fn idle_wait_ms(idle_ms: i64, n: i32) -> i64 {
    let shift = (n - 1).clamp(0, 30);
    (idle_ms.clamp(0, i64::from(i32::MAX)) << shift).min(IDLE_MOST_MS)
}

/// Which idle logout in a row this one is, from 1: the one after `last` (0 for none), unless the bot stayed in its
/// world `stayed_ms` of twice the world's `idle_timer`, `idle_ms`, or more since it logged in, which breaks the run.
pub fn idle_logouts(last: i32, stayed_ms: i64, idle_ms: i64) -> i32 {
    if stayed_ms < 2 * idle_ms.clamp(0, i64::from(i32::MAX)) { last.max(0).saturating_add(1) } else { 1 }
}

/// Whether a fault, `tick N: why` or the engine's words for a program, is the engine's own rather than the script's:
/// its error, a record it could not read, a program it could not load.
pub fn engine_fault(why: &str) -> bool {
    let s = why
        .strip_prefix("tick ")
        .and_then(|rest| {
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            if digits == 0 { None } else { rest[digits..].strip_prefix(": ") }
        })
        .unwrap_or(why);
    s.starts_with("engine error") || s.starts_with("a record not read") || s.starts_with("its program does not load")
}

/// Whether a bot of this STATUS is banned: its owner reads it as such.
pub fn banned(state: u8, end: u8, code: u8) -> bool {
    state == STATE_STOPPED
        && (end == END_CLOSED && code == CLOSED_BANNED
            || end == END_REFUSED && (code == ANSWER_TEMP_BANNED || code == ANSWER_PERM_BANNED))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{END_DETACHED, END_NONE, STATE_RUNNING};

    #[test]
    fn its_owner_its_script_and_the_game_stop_a_bot_for_good() {
        assert_eq!(hold(STATE_STOPPED, END_CLOSED, CLOSED_LOGOUT, "logged out"), None, "its logout, or a stop");
        assert_eq!(hold(STATE_STOPPED, END_CLOSED, CLOSED_KICKED, ""), None, "a kick");
        assert_eq!(hold(STATE_STOPPED, END_CLOSED, CLOSED_BANNED, ""), None, "a ban that kicks it");
        assert_eq!(hold(STATE_STOPPED, END_REFUSED, 11, ""), None, "a ban for a while");
        assert_eq!(hold(STATE_STOPPED, END_REFUSED, 12, ""), None, "a ban for good");
        assert_eq!(hold(STATE_STOPPED, END_DETACHED, 0, ""), None, "let go of in a fight as it left");
        assert_eq!(hold(STATE_STOPPED, END_NONE, 0, ""), None);
        assert_eq!(hold(STATE_FAULTED, END_NONE, 0, "tick 9: x is not defined"), None, "its script threw");
        assert_eq!(hold(STATE_FAULTED, END_CLOSED, 3, "tick 9: x is not defined"), None, "threw, then timed out");
        assert_eq!(hold(STATE_RUNNING, END_NONE, 0, ""), None);
        assert!(banned(STATE_STOPPED, END_CLOSED, CLOSED_BANNED) && banned(STATE_STOPPED, END_REFUSED, 11));
        assert!(!banned(STATE_STOPPED, END_REFUSED, 14));
    }

    #[test]
    fn an_idle_logout_backs_off_twice_as_long_each_in_a_row_until_a_long_stay_breaks_the_run() {
        let idle = 300_000;
        let waits: Vec<i64> = (1..=8).map(|n| idle_wait_ms(idle, n)).collect();
        assert_eq!(waits, [300_000, 600_000, 1_200_000, 2_400_000, 4_800_000, 9_600_000, IDLE_MOST_MS, IDLE_MOST_MS]);
        assert_eq!(idle_logouts(0, 0, idle), 1, "the first");
        assert_eq!(idle_logouts(3, 2 * idle - 1, idle), 4, "a stay shorter than twice the idle period keeps the run");
        assert_eq!(idle_logouts(3, 2 * idle, idle), 1, "one of twice the idle period breaks it");
    }

    #[test]
    fn the_servers_trouble_and_what_passes_hold_a_bot_back() {
        for code in [0, 3, 4, 7, 8, 9, 10, 11, 12, 13, 99] {
            assert_eq!(hold(STATE_STOPPED, END_CLOSED, code, ""), Some(Hold::Again), "closed {code}");
        }
        for code in [0, 3, 4, 5, 7, 8, 15, 16, 24, 99] {
            assert_eq!(hold(STATE_STOPPED, END_REFUSED, code, ""), Some(Hold::Again), "refused {code}");
        }
        assert_eq!(hold(STATE_STOPPED, END_REFUSED, 14, ""), Some(Hold::Full));
        assert_eq!(hold(STATE_STOPPED, END_REFUSED, 6, ""), Some(Hold::Limit));
        assert_eq!(hold(STATE_STOPPED, END_CLOSED, CLOSED_IDLE, ""), Some(Hold::Idle), "the game's idle logout");
        assert_eq!(hold(STATE_FAULTED, END_NONE, 0, "tick 12: engine error: index out of bounds"), Some(Hold::Again));
        assert_eq!(hold(STATE_FAULTED, END_CLOSED, 1, "tick 3: a record not read: short"), Some(Hold::Again));
        assert_eq!(hold(STATE_FAULTED, END_NONE, 0, "its program does not load: bad IR"), Some(Hold::Again));
    }
}
