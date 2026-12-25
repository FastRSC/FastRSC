//! `SessionKey`.

use std::cmp::Ordering;
use std::fmt;

use fastrsc_java::string;

/// One connection of an account: its username plus an epoch that tells this login apart from the account's earlier
/// ones. Ticks are counted per connection, so a tick number means something only together with the key of the
/// connection that counted it ([`SessionTick`](crate::SessionTick)).
///
/// The username is never empty. Keys order by epoch, so connections sort in the order they were made, with ties broken
/// by username. Its display is `username#epoch`, or the bare username for epoch 0; there is no parser for it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SessionKey {
    username: String,
    epoch: i64,
}

impl SessionKey {
    /// Panics on an empty username, where Java throws: a session always knows its account.
    pub fn new(username: &str, epoch: i64) -> SessionKey {
        assert!(!username.is_empty(), "a session always knows its account");
        SessionKey { username: username.to_string(), epoch }
    }

    /// A key for a new connection of `username`, with the wall-clock millisecond as its epoch. Unique per account as
    /// long as the account connects at most once per millisecond.
    pub fn next(username: &str) -> SessionKey {
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
        SessionKey::new(username, millis)
    }

    /// The account itself rather than one of its connections: epoch 0, which no real connection has.
    pub fn of_account(username: &str) -> SessionKey {
        SessionKey::new(username, 0)
    }

    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn epoch(&self) -> i64 {
        self.epoch
    }
}

impl Ord for SessionKey {
    fn cmp(&self, o: &SessionKey) -> Ordering {
        self.epoch.cmp(&o.epoch).then_with(|| string::compare_to(&self.username, &o.username).cmp(&0))
    }
}

impl PartialOrd for SessionKey {
    fn partial_cmp(&self, o: &SessionKey) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl fmt::Display for SessionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.epoch == 0 { write!(f, "{}", self.username) } else { write!(f, "{}#{}", self.username, self.epoch) }
    }
}
