//! `fastrsc.backbone.admin.StaffActor`: the staff member a read is made for, as their website session stands now:
//! the user, the name it is shown by, the user's group, the session's id, the address the request came from, and the
//! provider whose sign-in started the session and when. Only `Accounts::staff_actor` makes one, from a live session,
//! so a read's issuer is always a session's user and never a name the caller chose.

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaffActor {
    user_id: i64,
    name: String,
    group: i32,
    session: String,
    peer: String,
    provider: String,
    signed_in_ms: i64,
}

impl StaffActor {
    pub(crate) fn new(
        user_id: i64,
        name: &str,
        group: i32,
        session: &str,
        peer: &str,
        provider: &str,
        signed_in_ms: i64,
    ) -> StaffActor {
        StaffActor {
            user_id,
            name: name.to_string(),
            group,
            session: session.to_string(),
            peer: peer.to_string(),
            provider: provider.to_string(),
            signed_in_ms,
        }
    }

    pub fn user_id(&self) -> i64 {
        self.user_id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn group(&self) -> i32 {
        self.group
    }

    /// The world map session's id, as its staff rows name it.
    pub fn session(&self) -> &str {
        &self.session
    }

    /// The address the request came from.
    pub fn peer(&self) -> &str {
        &self.peer
    }

    /// The provider whose sign-in started the session.
    pub fn provider(&self) -> &str {
        &self.provider
    }

    /// When the session's sign-in was, epoch ms.
    pub fn signed_in_ms(&self) -> i64 {
        self.signed_in_ms
    }
}

impl fmt::Display for StaffActor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (group {}, session {})", self.name, self.group, self.session)
    }
}

/// `TestActors` (the Java tests' own): a staff member as a website session makes one, for the tests outside this
/// crate, which the `testing` feature builds.
#[cfg(any(test, feature = "testing"))]
pub mod test_actors {
    use super::StaffActor;

    pub fn of(user_id: i64, name: &str, group: i32) -> StaffActor {
        let now =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        signed_in(user_id, name, group, now)
    }

    /// `SteppedUp.of`: the same actor, as though a provider's sign-in had started its session.
    pub fn stepped_up(a: &StaffActor) -> StaffActor {
        StaffActor::new(a.user_id(), a.name(), a.group(), a.session(), a.peer(), "discord", a.signed_in_ms())
    }

    /// `a` with its sign-in at `signed_in_ms`, the rest of it kept.
    pub fn signed_in_at(a: &StaffActor, signed_in_ms: i64) -> StaffActor {
        StaffActor::new(a.user_id(), a.name(), a.group(), a.session(), a.peer(), a.provider(), signed_in_ms)
    }

    /// As [`of`], signed in at `signed_in_ms` (a test's clock).
    pub fn signed_in(user_id: i64, name: &str, group: i32, signed_in_ms: i64) -> StaffActor {
        StaffActor::new(user_id, name, group, &format!("s-{name}"), "10.0.0.1", "discord", signed_in_ms)
    }
}
