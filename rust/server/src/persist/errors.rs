//! What a store's call fails with: `SessionLost`, `OnlineLimitReached`, `SessionHeld`, `HeldByMap`,
//! `SessionTokenRefused` and `Unreachable` of `fastrsc.server.persist`, and the database's own failures.

use crate::fault::{Fault, Kind};
use std::fmt;

/// A store's failure, as a completion carries it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    /// A write refused because this world no longer holds the character's session (design §8): another world
    /// claimed it after this one's heartbeat went stale, or this world was declared down. Nothing was written. The
    /// world must let the player go without saving.
    SessionLost(String),
    /// A session claim refused because the account's user has as many characters logged in in its realm as their
    /// online limit. Nothing was claimed.
    OnlineLimitReached(String),
    /// A stored character's rows were asked to change outside a save while a world holds its session.
    SessionHeld(String),
    /// A session claim refused because another world holds the character's session for a map login. Nothing was
    /// claimed. A deliberate deviation (design §2, D-map-control).
    HeldByMap { world: i32 },
    /// A session claim refused because the login token that opened the login's read was revoked or lapsed before
    /// the claim could name it the session's opener: the login is answered as a wrong password.
    SessionTokenRefused(String),
    /// A username another account already holds, by name or by its hash.
    NameTaken(String),
    /// This world instance is down: it may claim nothing.
    Fenced { world: i32 },
    /// The database's failure: its SQL state, none when the connection itself failed, and its message.
    Sql { state: Option<String>, message: String },
    /// A call made of a store that is closing: nothing was queued.
    Rejected(String),
    /// A store that does not do what was asked: a test's, where every world's does.
    Unreachable(String),
    /// A state the store's own rules exclude.
    IllegalState(String),
    /// An argument the store refuses: a realm not declared (Deployment.java:98-99).
    IllegalArgument(String),
    /// World `number`'s registration refused while it is up elsewhere with a fresh heartbeat (Deployment.java:81-85).
    WorldRunning { number: i32 },
    /// What a row's write fails with when the auction house operation it was asked with was refused
    /// (`AuctionStore.Refused`): nothing was written.
    AuctionRefused(String),
}

impl StoreError {
    pub fn sql(state: &str, message: impl Into<String>) -> StoreError {
        StoreError::Sql { state: Some(state.to_string()), message: message.into() }
    }

    /// The SQL state of a database failure.
    pub fn state(&self) -> Option<&str> {
        match self {
            StoreError::Sql { state, .. } => state.as_deref(),
            _ => None,
        }
    }

    /// `Unreachable.is`: whether the failure is the database out of reach, which passes, rather than the work's
    /// own, which trying again would only repeat: the connection failing (SQL state class 08, or none), the server
    /// shutting down or not yet taking connections (57P01 to 57P03), an idle session timed out (57P05), or out of
    /// resources (class 53, connections included). A dropped database (57P04) does not pass.
    pub fn out_of_reach(&self) -> bool {
        match self {
            StoreError::Sql { state: None, .. } => true,
            StoreError::Sql { state: Some(s), .. } => {
                s.starts_with("08") || s.starts_with("53") || s.starts_with("57P") && s != "57P04"
            }
            _ => false,
        }
    }

    /// The Java class this failure is.
    pub fn exception(&self) -> &'static str {
        match self {
            StoreError::SessionLost(_) => "fastrsc.server.persist.SessionLost",
            StoreError::OnlineLimitReached(_) => "fastrsc.server.persist.OnlineLimitReached",
            StoreError::SessionHeld(_) => "fastrsc.server.persist.SessionHeld",
            StoreError::HeldByMap { .. } => "fastrsc.server.persist.HeldByMap",
            StoreError::SessionTokenRefused(_) => "fastrsc.server.persist.SessionTokenRefused",
            StoreError::NameTaken(_) => "fastrsc.backbone.store.PgCharacterStore$NameTaken",
            StoreError::Fenced { .. } => "fastrsc.backbone.store.PgCharacterStore$Fenced",
            StoreError::Sql { .. } => "fastrsc.backbone.Database$DatabaseException",
            StoreError::Rejected(_) => "java.util.concurrent.RejectedExecutionException",
            StoreError::Unreachable(_) => "fastrsc.server.Unreachable",
            StoreError::IllegalState(_) => "java.lang.IllegalStateException",
            StoreError::IllegalArgument(_) => "java.lang.IllegalArgumentException",
            StoreError::WorldRunning { .. } => "fastrsc.backbone.Deployment$WorldRunning",
            StoreError::AuctionRefused(_) => "fastrsc.server.market.AuctionStore$Refused",
        }
    }

    pub fn message(&self) -> String {
        match self {
            StoreError::SessionLost(m)
            | StoreError::OnlineLimitReached(m)
            | StoreError::SessionHeld(m)
            | StoreError::SessionTokenRefused(m)
            | StoreError::Rejected(m)
            | StoreError::Unreachable(m)
            | StoreError::IllegalState(m)
            | StoreError::IllegalArgument(m)
            | StoreError::AuctionRefused(m) => m.clone(),
            StoreError::HeldByMap { world } => format!("held by a map login on world {world}"),
            StoreError::WorldRunning { number } => format!("world {number} is up elsewhere: its heartbeat is fresh"),
            StoreError::NameTaken(username) => format!("the username {username} is taken"),
            StoreError::Fenced { world } => format!("world {world}'s instance is down"),
            StoreError::Sql { message, .. } => message.clone(),
        }
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.exception(), self.message())
    }
}

impl From<StoreError> for Fault {
    fn from(e: StoreError) -> Fault {
        let kind = if matches!(e, StoreError::Unreachable(_)) { Kind::Unsupported } else { Kind::Runtime };
        Fault::new(kind, e.exception(), Some(e.message()))
    }
}
