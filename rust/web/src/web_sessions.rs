//! `WebSessions`: the website's sessions in its own process, every user's (any group, a banned one too, whose
//! session is a player's with no staff capability; staff alone if the operator turns `admin.map_player_logins` off):
//! the admin module's sessions ([`Accounts::user_login`], [`Accounts::map_resolve`],
//! [`Accounts::map_logout_by_token`], rows of `website_sessions`). What a session may see is its group's staff
//! capabilities (`StaffRules`) and its own characters, never whether it may sign in. A session is revoked, or loses
//! its staff view, only by a write to the database these read (a ban, a change of group, an unlink, a logout), so
//! while the database cannot be reached none can have been, and the map holds each session it answered for just
//! before to its end ([`UNTIL_ITS_END`]).
//!
//! [`Accounts::user_login`]: fastrsc_admin::accounts::Accounts::user_login
//! [`Accounts::map_resolve`]: fastrsc_admin::accounts::Accounts::map_resolve
//! [`Accounts::map_logout_by_token`]: fastrsc_admin::accounts::Accounts::map_logout_by_token

use std::sync::Arc;
use std::time::Duration;

use fastrsc_admin::accounts::{self, MapPolicy, MapSession, VIEW_AS_VIA};
use fastrsc_server::staff::staff_rules::Capability;

use crate::backend::{Backend, CallError};
use crate::map::staff_logins::{Live, Login, Reads, StaffLogins, Started, UNTIL_ITS_END, Unreachable};

pub struct WebSessions {
    backend: Arc<Backend>,
    policy: MapPolicy,
}

impl WebSessions {
    pub fn new(backend: Arc<Backend>, policy: MapPolicy) -> WebSessions {
        WebSessions { backend, policy }
    }

    /// A session of the user `user`'s provider login `login`, which a grant has just proved; none when the logins
    /// refuse it (the login no longer the user's, or staff alone signing in).
    pub fn start_user(
        &self,
        user: i64,
        login: i64,
        peer: &str,
        user_agent: Option<&str>,
    ) -> Result<Option<Started>, CallError<accounts::Error>> {
        let s =
            match self.backend.call(|op| op.accounts().user_login(user, login, Some(peer), user_agent, &self.policy)) {
                Ok(s) => s,
                Err(CallError::Failed(accounts::Error::Refused(_))) => return Ok(None),
                Err(e) => return Err(e),
            };
        Ok(Some(Started { token: s.token.clone().unwrap_or_default(), live: live(&s) }))
    }
}

impl StaffLogins for WebSessions {
    fn resolve(&self, token: &str) -> Result<Option<Live>, Unreachable> {
        let s = self.backend.call(|op| op.accounts().map_resolve(Some(token), &self.policy)).map_err(|e| failed(&e))?;
        Ok(s.as_ref().map(live))
    }

    fn logout(&self, token: &str) -> Result<(), Unreachable> {
        self.backend
            .call(|op| op.accounts().map_logout_by_token(Some(token), Some("logout")))
            .map_err(|e| failed(&e))?;
        Ok(())
    }

    fn held_while_unreachable(&self) -> Duration {
        UNTIL_ITS_END
    }
}

/// A call that failed, as [`StaffLogins`] reports one: the database out of reach, or any other failure, which the
/// map answers as one it cannot tell (a login 503, a session held or unchecked, a logout offered again).
fn failed(e: &CallError<accounts::Error>) -> Unreachable {
    Unreachable(message(e))
}

/// `getMessage()` of what a call threw; `null` for none.
pub fn message(e: &CallError<accounts::Error>) -> String {
    match e {
        CallError::Unavailable(u) => u.message.to_string(),
        CallError::Failed(accounts::Error::Refused(r)) => r.message().to_string(),
        CallError::Failed(accounts::Error::Sql(s)) => s.message.clone(),
        CallError::Failed(accounts::Error::Store(s)) => s.message(),
        CallError::Failed(accounts::Error::Thrown(f)) => f.message.clone().unwrap_or_else(|| "null".to_string()),
        CallError::Failed(accounts::Error::Hosted(h)) => h.message().to_string(),
    }
}

/// `s` as the map holds it: sent the staff's view while its group holds [`Capability::Worlds`], and of it what its
/// other capabilities let it read.
pub fn live(s: &MapSession) -> Live {
    let held = &s.capabilities;
    let reads = Reads {
        chat: held.contains(&Capability::LogsChat),
        pms: held.contains(&Capability::SeePrivate),
        details: held.contains(&Capability::Character),
    };
    Live {
        login: Login::new(
            s.id.clone(),
            s.username.clone(),
            s.group,
            s.group_name.clone(),
            s.staff && held.contains(&Capability::Worlds),
            s.characters.clone(),
            reads,
            s.via == VIEW_AS_VIA,
            s.banned,
        ),
        expires_ms: s.expires_ms,
    }
}
