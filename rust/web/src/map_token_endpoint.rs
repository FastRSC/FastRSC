//! `MapTokenEndpoint`: `POST /api/map/token` `{"realm", "follow"?, "fresh"?}`: a token to read the realm's worlds with
//! over their JVMs' links (docs/2026-11-24-world-map.md §7.2), `{"token", "expires"}` (epoch s). A visitor signed out
//! is given the public's; a signed-in player its characters' (`owner`); staff the staff view their group's
//! capabilities allow (`staff`). A token of a session names it and when the logins last answered for it, which the
//! worlds hold it to; `"fresh": true` has the logins asked first, as a page does after a world ended its link for its
//! session's news. `follow` names a character whose live record the token may follow, a staff read authorised and
//! recorded by the admin module (`character_live`: 403 below `character`, 404 for a character the realm has not), asked
//! again at most each [`AUTHORISED_FOR_NANOS`] for one session, group and character, as the page renews its token
//! every minute. A token of a session the logins answered for within [`StaffAuth::current`], of a user not banned,
//! names in `ctl` the characters its link may play from the map (docs/2026-11-24-world-map.md §7.8): an owner's its
//! characters, a staff member's their own, never one they follow; a View as tab's session is the viewed login's, whose
//! characters it names. A deliberate deviation (design §2, D-map-control). 404 for a realm the map has not. At most
//! `MapTokenLimits::per_address` a minute of a client address and `MapTokenLimits::per_login` of a login
//! ([`RateLimit`]), then 429 `rate_limited`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use fastrsc_admin::accounts::{MapPolicy, Refusal, Refused};
use fastrsc_map::json::{Node, Value};
use fastrsc_map::map_token::Audience;

use crate::backend::Backend;
use crate::http::{Body, Entity, Failure, Reply, Request, Site, date};
use crate::logger::Logger;
use crate::map::map_settings::MapSettings;
use crate::map::map_tokens::MapTokens;
use crate::map::staff_auth::{Session, StaffAuth};
use crate::rate_limit::RateLimit;
use crate::site_settings::SiteSettings;
use crate::staff_errors::{self, Error};

/// How long a follow's authorising holds for the same session and group.
pub const AUTHORISED_FOR_NANOS: i64 = 30 * 60 * 1_000_000_000;

pub struct MapTokenEndpoint {
    backend: Arc<Backend>,
    auth: Arc<StaffAuth>,
    map: Arc<MapSettings>,
    policy: MapPolicy,
    tokens: Arc<MapTokens>,
    /// The tokens minted, counted by client address, and by login.
    per_address: RateLimit,
    per_login: RateLimit,
    /// Each follow authorised, by session, group, realm and name: when (ns).
    authorised: Mutex<HashMap<String, i64>>,
    started: Instant,
    /// `StaffErrors`' log.
    errors_log: Logger,
}

impl MapTokenEndpoint {
    pub fn new(
        backend: Arc<Backend>,
        auth: Arc<StaffAuth>,
        map: Arc<MapSettings>,
        policy: MapPolicy,
        tokens: Arc<MapTokens>,
        site: &SiteSettings,
        errors_log: Logger,
    ) -> MapTokenEndpoint {
        let l = &site.map_tokens;
        let per_address = RateLimit::new(map.client_address.clone(), date::now_ms, l.per_address, l.per_address);
        let per_login = RateLimit::new(map.client_address.clone(), date::now_ms, l.per_login, l.per_login);
        MapTokenEndpoint {
            backend,
            auth,
            map,
            policy,
            tokens,
            per_address,
            per_login,
            authorised: Mutex::new(HashMap::new()),
            started: Instant::now(),
            errors_log,
        }
    }

    pub fn routes(self: &Arc<Self>, site: &mut Site) -> Result<(), String> {
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/map/token"], move |req, _| me.token(req))
    }

    fn token(&self, request: &mut Request) -> Result<Reply, Failure> {
        let raw = request.body()?.to_vec();
        // `@RequestBody(required = false)`: no body is none; one that is no JSON a 400.
        let body = if raw.is_empty() { None } else { Some(Node::parse_bytes(&raw).map_err(|_| Failure::status(400))?) };
        let realm = body.as_ref().map_or(String::new(), |b| b.path("realm").as_string_or(""));
        let follow = body.as_ref().map_or(String::new(), |b| b.path("follow").as_string_or(""));
        let fresh = body.as_ref().is_some_and(|b| b.path("fresh").as_boolean_or(false));
        self.answer(request, &realm, &follow, fresh)
            .map_err(|e| staff_errors::answer(&e, date::now_ms(), &self.errors_log))
    }

    fn answer(&self, request: &Request, realm: &str, follow: &str, fresh: bool) -> Result<Reply, Error> {
        let wait = self.per_address.admit(&self.map.client_address.of_request(request), true);
        if wait > 0 {
            return Ok(limited(wait));
        }
        if !self.map.realms.iter().any(|r| r.key == realm) {
            return Err(Refused::new(Refusal::NotFound, format!("no realm {realm}")).into());
        }
        let session =
            if fresh { self.auth.checked(self.auth.token(request).as_deref()) } else { self.auth.session_of(request) };
        let login = session.as_ref().map(|s| s.login());
        if let Some(l) = &login {
            let wait = self.per_login.admit(&l.username, true);
            if wait > 0 {
                return Ok(limited(wait));
            }
        }
        let minted = match (&login, &session) {
            (Some(login), Some(s)) if !login.staff => {
                if !follow.is_empty() {
                    return Err(Refused::new(Refusal::Forbidden, "staff only").into());
                }
                self.tokens.mint(
                    realm,
                    Audience::Owner,
                    Some(&login.username),
                    &login.characters,
                    None,
                    -1,
                    &[],
                    &self.control(s),
                    Some(s),
                )?
            }
            (Some(login), Some(s)) => {
                if !follow.is_empty() {
                    self.authorise(s.token(), login.group, realm, follow, request)?;
                }
                let follows = if follow.is_empty() { Vec::new() } else { vec![follow.to_string()] };
                self.tokens.mint(
                    realm,
                    Audience::Staff,
                    Some(&login.username),
                    &login.characters,
                    Some(login.reads),
                    login.group,
                    &follows,
                    &self.control(s),
                    Some(s),
                )?
            }
            _ => {
                if !follow.is_empty() {
                    return Err(Error::Unauthorized);
                }
                self.tokens.mint(realm, Audience::Public, None, &[], None, -1, &[], &[], None)?
            }
        };
        if let Some(s) = &session {
            self.auth.mapped(s, minted.expires * 1000);
        }
        let body = Value::object(vec![("token", Value::Str(minted.token)), ("expires", Value::Int(minted.expires))]);
        Ok(Reply::Entity(Entity::new(200).header("Cache-Control", "no-store").body(Body::Json(body.to_json()))))
    }

    /// The characters a token of `session` may play from the map: the login's own, as the logins last answered for
    /// it, unless that answer is not current or its user is banned. A deliberate deviation (design §2, D-map-control).
    fn control(&self, session: &Session) -> Vec<String> {
        let login = session.login();
        if login.banned || !self.auth.current(session) { Vec::new() } else { login.characters }
    }

    fn authorise(&self, session: &str, group: i32, realm: &str, name: &str, request: &Request) -> Result<(), Error> {
        let now = self.started.elapsed().as_nanos() as i64;
        let key = format!("{session}\n{group}\n{realm}\n{name}");
        {
            let mut a = self.authorised.lock().unwrap_or_else(PoisonError::into_inner);
            a.retain(|_, at| now - *at <= AUTHORISED_FOR_NANOS);
            if a.contains_key(&key) {
                return Ok(());
            }
        }
        let peer = self.map.client_address.recorded_request(request);
        self.backend.call(|op| {
            let a = op.accounts().staff_actor(Some(session), Some(&peer), &self.policy)?;
            op.accounts().staff_reads().character_online(&a, Some(name), Some(realm))
        })?;
        self.authorised.lock().unwrap_or_else(PoisonError::into_inner).insert(key, now);
        Ok(())
    }
}

fn limited(wait_ms: i64) -> Reply {
    let o = Value::object(vec![
        ("error", Value::str("rate_limited")),
        ("message", Value::str("too many requests: try again shortly")),
    ]);
    Reply::Entity(
        Entity::new(429)
            .header("Retry-After", &((wait_ms + 999) / 1000).to_string())
            .header("Cache-Control", "no-store")
            .body(Body::Json(o.to_json())),
    )
}
