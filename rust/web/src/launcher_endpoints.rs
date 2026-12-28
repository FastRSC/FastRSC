//! `LauncherEndpoints`: the launcher's and runners' routes (docs/launcher.md §4.5), served while `site.launcher` is on
//! and answering 404 `not_found` while it is off. A launcher or runner asks for a device code (`/device`) and polls
//! with it (`/token`); the signed-in user types its user code and approves (`/link`) or refuses (`/deny`) with the
//! session cookie; once approved the poll gets the session's token, which signs in the launcher's links
//! (docs/bot-transport.md §12.2) and, sent as `Authorization: Bearer`, opens this API's reads of the user's characters
//! and the worlds, its own label and its own sign-out, the user's script files under `/api/launcher/scripts`
//! ([`HostedEndpoints`](crate::hosted_endpoints::HostedEndpoints)'s), and nothing else of the website. The user lists their sessions
//! (`/api/me/sessions`) and revokes one with the cookie. Tokens travel in bodies and the header alone; every answer is
//! `no-store`.
//!
//! Java's `Map.of` answers iterate in an order each JVM draws at its start: written here in the order given.

use std::sync::Arc;

use fastrsc_admin::accounts::{MapPolicy, MapSession, Refusal, Refused};
use fastrsc_admin::launchers::{Poll, Resolved, SignedIn};
use fastrsc_map::json::Value;

use crate::backend::Backend;
use crate::http::{Failure, Reply, Request, Site, bind, date};
use crate::logger::Logger;
use crate::map::game_site::GameSite;
use crate::map::map_settings::MapSettings;
use crate::map::staff_auth::StaffAuth;
use crate::site_boot;
use crate::site_endpoints::{self, not_view_as, ok};
use crate::site_settings::{Launcher, SiteSettings};
use crate::staff_errors::{self, Error};

const BEARER: &str = "Bearer ";

pub struct LauncherEndpoints {
    site: Arc<SiteSettings>,
    backend: Arc<Backend>,
    auth: Arc<StaffAuth>,
    map: Arc<MapSettings>,
    policy: MapPolicy,
    listing: Arc<GameSite>,
    /// `StaffErrors`' log.
    errors_log: Logger,
}

impl LauncherEndpoints {
    pub fn new(
        site: Arc<SiteSettings>,
        backend: Arc<Backend>,
        auth: Arc<StaffAuth>,
        map: Arc<MapSettings>,
        policy: MapPolicy,
        listing: Arc<GameSite>,
        errors_log: Logger,
    ) -> LauncherEndpoints {
        LauncherEndpoints { site, backend, auth, map, policy, listing, errors_log }
    }

    /// The routes, in the class's order.
    pub fn routes(self: &Arc<Self>, site: &mut Site) -> Result<(), String> {
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/launcher/device"], move |req, _| me.device(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/launcher/link"], move |req, _| me.link(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/launcher/deny"], move |req, _| me.deny(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/launcher/token"], move |req, _| me.token(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/launcher/me"], move |req, _| me.me(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/launcher/worlds"], move |req, _| me.worlds(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/launcher/label"], move |req, _| me.label(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/launcher/signout"], move |req, _| me.sign_out(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/me/launchers/{id}/revoke"], move |req, _| me.revoke(req))
    }

    fn fail(&self, e: Error) -> Failure {
        staff_errors::answer(&e, date::now_ms(), &self.errors_log)
    }

    /// A launcher's or runner's device code (RFC 8628 §3.2): `{"label", "kind"}` (`launcher` or `runner`, the
    /// runner's when left out) answers `{"deviceCode", "userCode", "verificationUri", "expiresIn", "interval"}`; it
    /// shows the page's address and the user code apart, never one address carrying the code, and polls
    /// `/api/launcher/token` with the device code.
    fn device(&self, request: &mut Request) -> Result<Reply, Failure> {
        let raw = bind::json_body(request)?;
        let body = match bind::record(raw.as_ref())? {
            Some(p) => Some((p.string("label")?, p.string("kind")?)),
            None => None,
        };
        (|| {
            self.on()?;
            let peer = self.map.client_address.recorded_request(request);
            let (label, kind) = body.unwrap_or_default();
            let kind = kind.unwrap_or_else(|| "runner".to_string());
            let d = self.backend.call(|op| {
                op.accounts().launchers().device(
                    &kind,
                    label.as_deref(),
                    Some(&peer),
                    i64::from(Launcher::DEVICE_SECONDS) * 1000,
                )
            })?;
            let base = self.site.public_url.as_ref().map_or_else(String::new, |u| strip(&u.to_string()).to_string());
            Ok(ok(Value::object(vec![
                ("deviceCode", Value::str(d.device_code)),
                ("userCode", Value::str(d.user_code)),
                ("verificationUri", Value::str(format!("{base}{}", site_boot::LINK))),
                ("expiresIn", Value::Int(Launcher::DEVICE_SECONDS.into())),
                ("interval", Value::Int(Launcher::POLL_SECONDS.into())),
            ])))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The signed-in user's look at, then approval of, a sign-in's user code, which they typed: `{"userCode",
    /// "approve"}` answers `{"label", "ip", "ageSeconds"}`: the runner's label, the address it asked from, and how long
    /// ago it asked; 404 alike for every code no sign-in waits with; 429 after too many of those.
    fn link(&self, request: &mut Request) -> Result<Reply, Failure> {
        let raw = bind::json_body(request)?;
        let body = match bind::record(raw.as_ref())? {
            Some(p) => Some((p.string("userCode")?, p.boolean("approve")?)),
            None => None,
        };
        (|| {
            self.on()?;
            let s = not_view_as(self.session(request)?)?;
            let (code, approve) = body.unwrap_or_default();
            let approve = approve == Some(true);
            let p = self.backend.call(|op| op.accounts().launchers().link(s.user_id, code.as_deref(), approve))?;
            Ok(ok(Value::object(vec![
                ("label", Value::str(p.label)),
                ("ip", Value::str(p.ip)),
                ("ageSeconds", Value::Int(p.age_ms / 1000)),
            ])))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The signed-in user's refusal of a sign-in's user code, which they typed: `{"userCode"}` answers `{}` and
    /// spends the code, whose poll then answers 400 `access_denied`; 404 and 429 as `/link`'s.
    fn deny(&self, request: &mut Request) -> Result<Reply, Failure> {
        let raw = bind::json_body(request)?;
        let code = bind::record(raw.as_ref())?.map(|p| p.string("userCode")).transpose()?.flatten();
        (|| {
            self.on()?;
            let s = not_view_as(self.session(request)?)?;
            self.backend.call(|op| op.accounts().launchers().deny(s.user_id, code.as_deref()))?;
            Ok(ok(Value::Object(Vec::new())))
        })()
        .map_err(|e| self.fail(e))
    }

    /// A device code's poll: `{"deviceCode"}` answers, once approved, `{"token", "session": {"label"}}`, the session's
    /// token, which no other answer carries; before, 400 `authorization_pending`, `slow_down` or `expired_token` (RFC
    /// 8628 §3.5).
    fn token(&self, request: &mut Request) -> Result<Reply, Failure> {
        let raw = bind::json_body(request)?;
        let code = bind::record(raw.as_ref())?.map(|p| p.string("deviceCode")).transpose()?.flatten();
        (|| {
            self.on()?;
            let peer = self.map.client_address.recorded_request(request);
            let p = self.backend.call(|op| {
                op.accounts().launchers().poll(
                    code.as_deref(),
                    Some(&peer),
                    i64::from(Launcher::POLL_SECONDS) * 1000,
                    self.site.launcher.idle_ms(),
                )
            })?;
            Ok(match p {
                Poll::Approved(a) => signed_in(&a),
                Poll::Pending => Reply::Entity(staff_errors::error(400, "authorization_pending", "not approved yet")),
                Poll::SlowDown => Reply::Entity(staff_errors::error(400, "slow_down", "poll less often")),
                Poll::Expired => {
                    Reply::Entity(staff_errors::error(400, "expired_token", "the code is unknown, lapsed or used"))
                }
                Poll::Denied => Reply::Entity(staff_errors::error(400, "access_denied", "the sign-in was refused")),
            })
        })()
        .map_err(|e| self.fail(e))
    }

    /// What a launcher or runner shows: the user (its label, and its name as the website shows it: the first provider
    /// login's display name, else its username, else the label, so a sign-in approved into another's account shows),
    /// its session, the user's characters in every realm, each named by its account and realm, and the worlds as
    /// `/api/launcher/worlds` gives them.
    fn me(&self, request: &mut Request) -> Result<Reply, Failure> {
        (|| {
            self.on()?;
            let m = self.bearer(request)?;
            let u = self.backend.call(|op| op.accounts().users().user(m.user))?;
            let mut characters = Vec::new();
            for a in &u.accounts {
                for c in &a.characters {
                    characters.push(Value::object(vec![
                        ("account", Value::str(a.name.as_str())),
                        ("realm", Value::str(c.realm.as_str())),
                        ("combatLevel", Value::Int(c.combat_level.into())),
                        ("totalLevel", Value::Int(c.total_level.into())),
                        ("online", c.online.as_ref().map_or(Value::Null, |o| Value::Int(o.world.into()))),
                        ("lastSeenMs", Value::Int(c.last_seen_ms)),
                    ]));
                }
            }
            let first = u.logins.first();
            let name =
                [first.map(|l| l.display_name.as_str()), first.map(|l| l.username.as_str()), Some(u.label.as_str())]
                    .into_iter()
                    .flatten()
                    .find(|s| !s.is_empty())
                    .unwrap_or("?");
            Ok(ok(Value::object(vec![
                ("user", Value::object(vec![("label", Value::str(u.label.as_str())), ("name", Value::str(name))])),
                ("session", Value::object(vec![("kind", Value::str(m.kind)), ("label", Value::str(m.label))])),
                ("characters", Value::Array(characters)),
                ("worlds", Value::Array(self.worlds_of())),
            ])))
        })()
        .map_err(|e| self.fail(e))
    }

    /// Every world the launcher may reach, as the launcher polls them: its number, realm, population (`players`, null
    /// while it is down), whether it is full and `link`, the URL of its JVM's link, as `/api/worlds` gives them; the
    /// worlds of one JVM share a link. A world with none is left out.
    fn worlds(&self, request: &mut Request) -> Result<Reply, Failure> {
        (|| {
            self.on()?;
            self.bearer(request)?;
            Ok(ok(Value::Array(self.worlds_of())))
        })()
        .map_err(|e| self.fail(e))
    }

    fn worlds_of(&self) -> Vec<Value> {
        let mut out = Vec::new();
        for l in self.listing.listing() {
            let field = |k: &str| l.get(k).cloned().unwrap_or(Value::Null);
            if matches!(field("link"), Value::Null) {
                continue;
            }
            out.push(Value::object(vec![
                ("world", field("world")),
                ("realm", field("realm")),
                ("players", field("players")),
                ("full", Value::Bool(matches!(field("full"), Value::Bool(true)))),
                ("link", field("link")),
            ]));
        }
        out
    }

    /// The launcher's or runner's own session called `{"label"}` from now, checked as a sign-in's label: answers
    /// `{"label"}`, the label kept; 400 a label out of shape.
    fn label(&self, request: &mut Request) -> Result<Reply, Failure> {
        let raw = bind::json_body(request)?;
        let label = bind::record(raw.as_ref())?.map(|p| p.string("label")).transpose()?.flatten();
        (|| {
            self.on()?;
            let m = self.bearer(request)?;
            let kept =
                self.backend.call(|op| op.accounts().launchers().relabel(m.user, &m.handle, label.as_deref()))?;
            let Some(kept) = kept else { return Err(Error::Unauthorized) };
            Ok(ok(Value::object(vec![("label", Value::str(kept))])))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The launcher's or runner's own sign-out: its session revoked, the characters it logged in logged out
    /// (Accounts#logOut).
    fn sign_out(&self, request: &mut Request) -> Result<Reply, Failure> {
        (|| {
            self.on()?;
            let m = self.bearer(request)?;
            let revoked = self.backend.call(|op| op.accounts().launchers().revoke(m.user, &m.handle))?;
            Ok(ok(Value::object(vec![("revoked", Value::Bool(revoked))])))
        })()
        .map_err(|e| self.fail(e))
    }

    /// One of the signed-in user's launcher or runner sessions, by its handle, revoked, the characters it logged in
    /// logged out; 404 for none.
    fn revoke(&self, request: &mut Request) -> Result<Reply, Failure> {
        let id = request.var("id").unwrap_or_default().to_string();
        (|| {
            self.on()?;
            let s = not_view_as(self.session(request)?)?;
            if !self.backend.call(|op| op.accounts().launchers().revoke(s.user_id, &id))? {
                return Err(Refused::new(Refusal::NotFound, "no such session of yours").into());
            }
            Ok(ok(Value::object(vec![("revoked", Value::Bool(true))])))
        })()
        .map_err(|e| self.fail(e))
    }

    fn on(&self) -> Result<(), Error> {
        if !self.site.launcher.enabled {
            return Err(Refused::new(Refusal::NotFound, "no launcher here").into());
        }
        Ok(())
    }

    /// The session the request's bearer token names; [`Error::Unauthorized`] for none.
    fn bearer(&self, request: &Request) -> Result<Resolved, Error> {
        bearer(&self.backend, &self.map, request)
    }

    /// The request's website session as the database answers for it now; [`Error::Unauthorized`] for none.
    fn session(&self, request: &Request) -> Result<MapSession, Error> {
        site_endpoints::session(&self.backend, &self.auth, &self.policy, request)
    }
}

/// The launcher's or runner's session the request's bearer token names, its use recorded from the request's address;
/// [`Error::Unauthorized`] for none.
pub fn bearer(backend: &Backend, map: &MapSettings, request: &Request) -> Result<Resolved, Error> {
    let Some(token) = request.header("Authorization").and_then(|h| h.strip_prefix(BEARER)) else {
        return Err(Error::Unauthorized);
    };
    let token = fastrsc_java::string::strip(token).to_string();
    let peer = map.client_address.recorded_request(request);
    backend.call(|op| op.accounts().launchers().resolve(Some(&token), Some(&peer)))?.ok_or(Error::Unauthorized)
}

fn signed_in(s: &SignedIn) -> Reply {
    ok(Value::object(vec![
        ("token", Value::str(s.token.as_str())),
        ("session", Value::object(vec![("label", Value::str(s.label.as_str()))])),
    ]))
}

fn strip(url: &str) -> &str {
    url.strip_suffix('/').unwrap_or(url)
}
