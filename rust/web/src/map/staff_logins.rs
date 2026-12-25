//! `StaffLogins`: where the map's sessions are kept: the website's users, in its process (`WebSessions`), whose
//! sessions a provider's sign-in starts. Which users it takes is its own setting (staff's, or every one's), and so is
//! how long a session lasts: it keeps each session, by a hash of its token, from its sign-in to its logout, its expiry
//! or its revocation, so a session outlives the map service. Each call fails ([`Unreachable`]) when the store cannot
//! be reached or answers what it never should. Its methods may be called from any thread.

use std::time::Duration;

/// A session the API started, and the account it is of: whether it is sent the staff's view, and then what of it its
/// group's capabilities let it read (`reads`), and the names of the characters it owns, which a session that is not
/// staff's is sent in full; whether it is a View as session, which a staff member started to use the website as this
/// account, in a tab of their own; and whether its user is banned now, whose session plays no character from the map
/// (docs/2026-11-24-world-map.md §7.8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Login {
    pub session: String,
    pub username: String,
    pub group: i32,
    pub group_name: String,
    pub staff: bool,
    pub characters: Vec<String>,
    pub reads: Reads,
    pub view_as: bool,
    pub banned: bool,
}

impl Login {
    /// A session that is not staff's reads [`Reads::NONE`], whatever `reads` says.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        session: String,
        username: String,
        group: i32,
        group_name: String,
        staff: bool,
        characters: Vec<String>,
        reads: Reads,
        view_as: bool,
        banned: bool,
    ) -> Login {
        let reads = if staff { reads } else { Reads::NONE };
        Login { session, username, group, group_name, staff, characters, reads, view_as, banned }
    }

    /// A session a sign-in started, of a user not banned.
    pub fn signed_in(
        session: String,
        username: String,
        group: i32,
        group_name: String,
        staff: bool,
        characters: Vec<String>,
        reads: Reads,
    ) -> Login {
        Login::new(session, username, group, group_name, staff, characters, reads, false, false)
    }
}

/// What a staff session may read of the staff's view beyond the worlds' rows, by its group's capabilities
/// (`StaffRules`): the public, global and clan lines (`logs_chat`), the private ones (`see_private`), and each
/// player's inventory and bank (`character`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reads {
    pub chat: bool,
    pub pms: bool,
    pub details: bool,
}

impl Reads {
    /// None: a session that is not staff's.
    pub const NONE: Reads = Reads { chat: false, pms: false, details: false };
    /// Every one.
    pub const ALL: Reads = Reads { chat: true, pms: true, details: true };
}

/// A session as the API answered for it: its account as it stands, and when it ends unless used again (epoch ms).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Live {
    pub login: Login,
    pub expires_ms: i64,
}

/// A session a sign-in started: the token the browser's cookie holds, which the API hands out at the sign-in alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Started {
    pub token: String,
    pub live: Live,
}

/// `IOException`: the store cannot be reached, or answered what it never should.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreachable(pub String);

/// [`StaffLogins::held_while_unreachable`] of logins that hold a session to its end: `Duration.ofMillis(Long.MAX_VALUE)`.
pub const UNTIL_ITS_END: Duration = Duration::from_millis(i64::MAX as u64);

pub trait StaffLogins: Send + Sync {
    /// The live session whose token is `token`, renewed by the asking; none when it has none: a token no login handed
    /// out, or a session that expired, ended, or was revoked (its login unlinked, its user staff's when it was not or
    /// the other way).
    fn resolve(&self, token: &str) -> Result<Option<Live>, Unreachable>;

    /// Ends the session whose token is `token`; a token no session has is left as it is.
    fn logout(&self, token: &str) -> Result<(), Unreachable>;

    /// How long, after the last answer for it, a session is held to that answer while these logins cannot be asked:
    /// two minutes, since a change of group or an unlink may reach the users behind them meanwhile. Logins whose
    /// sessions change only through the store they cannot reach hold each to its end ([`UNTIL_ITS_END`]).
    fn held_while_unreachable(&self) -> Duration {
        Duration::from_secs(120)
    }
}
