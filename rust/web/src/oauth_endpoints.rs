//! `OAuthEndpoints`: signing in with a provider ([`SiteSettings`], Discord): `GET
//! /api/auth/oauth/<provider>/start?return=<path>` sends the browser to the provider to grant `identify`, and `GET
//! /api/auth/oauth/<provider>/callback` takes it back, its first sign-in making the user (`Users#signIn`), and starts
//! a website session (the session cookie, the request's own session ended, a new token every time), then sends the
//! browser to the path it began on. Every outcome is a redirect to a path of the site, the callback's with
//! `login=<outcome>` added: `ok`, `denied` (the person refused the grant), `expired` (a state no sign-in of this
//! browser's holds: never begun, used before, older than ten minutes, begun before a restart), `failed` (the
//! provider's answer could not be used), `refused` (the logins took no session) and `unavailable` (the database could
//! not be reached).
//!
//! While the settings name invite codes (`site.invite_codes`), a first sign-in makes no user by itself: the callback
//! holds who the provider proved for this browser ([`OAuth::hold`]) and sends it to
//! `/login?login=invite&return=<path>`, which asks the code; `POST /api/auth/oauth/invite` `{code}` with the right one
//! makes the user and starts the session, answering `{to}`, the path with `login=ok` (or `refused`, `unavailable`); a
//! wrong one is 403 `invite`, and a browser with none held, or whose held sign-in expired or took
//! [`oauth::MAX_WRONG`] wrong codes, is answered `{to}` with `login=expired`. A user made before signs in as ever.
//!
//! The state is single-use and bound to the browser that began it by a second nonce in an `HttpOnly`,
//! `SameSite=Lax` cookie on this path alone ([`BINDING`]), so a callback another browser was sent signs nobody in.
//!
//! The bodies Java writes with `Map.of` (`{error, message}`, `{to}`) iterate in an order each JVM draws at its
//! start: written here in the order given.

use std::sync::{Arc, LazyLock};

use fastrsc_admin::users::{Proved, SignedIn};
use fastrsc_java::regex::Pattern;
use fastrsc_java::url_encoder;
use fastrsc_map::json::Value;

use crate::backend::{Backend, CallError};
use crate::http::{Entity, Failure, Reply, Request, Site, bind, date};
use crate::logger::{Level, Logger};
use crate::map::auth_endpoints::{self, AuthEndpoints};
use crate::map::map_settings::MapSettings;
use crate::map::staff_auth::{self, StaffAuth};
use crate::oauth::{self, Identity, OAuth};
use crate::site_endpoints::json;
use crate::site_settings::SiteSettings;
use crate::staff_errors::{self, Error};
use crate::web_sessions::WebSessions;

pub const BINDING: &str = "fastrsc_oauth";
const BINDING_PATH: &str = "/api/auth/oauth";
const MAX_CODE: usize = 512;
/// A path of the site to go back to: one leading slash, no scheme or host, no backslash or space, not the API.
static RETURN: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::compile(r"/(?![/\\])[^\s\\]{0,511}").expect("the return pattern compiles"));

pub struct OAuthEndpoints {
    site: Arc<SiteSettings>,
    backend: Arc<Backend>,
    sessions: Arc<WebSessions>,
    auth: Arc<StaffAuth>,
    cookies: Arc<AuthEndpoints>,
    map: Arc<MapSettings>,
    oauth: OAuth,
    log: Logger,
    /// `StaffErrors`' log.
    errors_log: Logger,
}

impl OAuthEndpoints {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        site: Arc<SiteSettings>,
        backend: Arc<Backend>,
        sessions: Arc<WebSessions>,
        auth: Arc<StaffAuth>,
        cookies: Arc<AuthEndpoints>,
        map: Arc<MapSettings>,
        log: Logger,
        errors_log: Logger,
    ) -> OAuthEndpoints {
        let oauth = OAuth::new(site.clone(), Box::new(date::now_ms));
        OAuthEndpoints { site, backend, sessions, auth, cookies, map, oauth, log, errors_log }
    }

    /// The routes, in the class's order, under its `/api/auth/oauth`.
    pub fn routes(self: &Arc<Self>, site: &mut Site) -> Result<(), String> {
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/auth/oauth/{provider}/start"], move |req, _| me.start(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/auth/oauth/{provider}/callback"], move |req, _| me.callback(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/auth/oauth/invite"], move |req, _| me.invite(req))
    }

    fn fail(&self, e: Error) -> Failure {
        staff_errors::answer(&e, date::now_ms(), &self.errors_log)
    }

    fn info(&self, line: &str) {
        (self.log)(Level::Info, line);
    }

    fn start(&self, request: &mut Request) -> Result<Reply, Failure> {
        let provider = request.var("provider").unwrap_or_default().to_string();
        let back = bind::param(request, "return")?;
        let Some(p) = self.site.provider(&provider) else {
            return Ok(Reply::Entity(Entity::new(404).header("Cache-Control", "no-store")));
        };
        let to = safe(back.as_deref());
        if !self.backend.available() {
            return Ok(redirect(&with(&to, "unavailable"), &[]));
        }
        let binding = match cookie(request, BINDING) {
            Some(b) if oauth::is_nonce(&b) => b,
            _ => oauth::nonce(),
        };
        let go = self.oauth.begin(p, &binding, &to, &self.map.client_address.of_request(request));
        let set = self.binding_cookie(request, &binding, oauth::TTL_MS).map_err(|e| self.fail(e))?;
        Ok(Reply::Entity(
            Entity::new(302)
                .header("Location", &go.to_string())
                .header("Cache-Control", "no-store")
                .header("Set-Cookie", &set),
        ))
    }

    fn callback(&self, request: &mut Request) -> Result<Reply, Failure> {
        let provider = request.var("provider").unwrap_or_default().to_string();
        let code = bind::param(request, "code")?;
        let state = bind::param(request, "state")?;
        let error = bind::param(request, "error")?;
        self.called_back(request, &provider, code, state, error).map_err(|e| self.fail(e))
    }

    fn called_back(
        &self,
        request: &Request,
        provider: &str,
        code: Option<String>,
        state: Option<String>,
        error: Option<String>,
    ) -> Result<Reply, Error> {
        let Some(p) = self.site.provider(provider) else {
            return Ok(Reply::Entity(Entity::new(404).header("Cache-Control", "no-store")));
        };
        let peer = self.map.client_address.of_request(request);
        let drop = vec![self.binding_cookie(request, "", 0)?];
        let Some(sign) = self.oauth.take(provider, state.as_deref(), cookie(request, BINDING).as_deref()) else {
            self.info(&format!("{provider} sign-in from {peer}: no sign-in of this browser's has the state"));
            return Ok(redirect(&with("/", "expired"), &drop));
        };
        if let Some(error) = error {
            self.info(&format!("{provider} sign-in from {peer}: the provider answered {}", clip(&error)));
            return Ok(redirect(&with(&sign.return_to, "denied"), &drop));
        }
        let code = match code {
            Some(c) if !fastrsc_java::string::is_blank(&c) && fastrsc_java::string::length(&c) <= MAX_CODE => c,
            _ => return Ok(redirect(&with(&sign.return_to, "failed"), &drop)),
        };
        let id = match self.oauth.identify(p, &sign, &code) {
            Ok(id) => id,
            Err(e) => {
                (self.log)(Level::Warn, &format!("{provider} sign-in from {peer}: {e}"));
                return Ok(redirect(&with(&sign.return_to, "failed"), &drop));
            }
        };
        // Under public_clients_only a request that names no public client signs a user in but makes none, as a
        // world refuses its registration: a deliberate deviation (design §2, D-public-clients).
        let why = self.map.client_address.refusal_request(request);
        let open = !self.site.invites.required() && why.is_none();
        let signed = match self.backend.call(|op| op.accounts().users().sign_in_making(&proved(provider, &id), open)) {
            Ok(s) => s,
            Err(CallError::Unavailable(_)) => return Ok(redirect(&with(&sign.return_to, "unavailable"), &drop)),
            Err(e) => return Err(e.into()),
        };
        let Some(signed) = signed else {
            if let Some(why) = why {
                self.info(&format!("{provider} sign-up from {peer}: refused, {why}"));
                return Ok(redirect(&with(&sign.return_to, staff_errors::ADDRESS), &drop));
            }
            let Some(binding) = cookie(request, BINDING) else {
                return Err(Error::Thrown("java.lang.NullPointerException".to_string()));
            };
            self.oauth.hold(provider, id, &binding, &sign.return_to, &peer);
            self.info(&format!("{provider} sign-in from {peer}: no user yet, an invite code asked"));
            return Ok(redirect(
                &format!("/login?login=invite&return={}", url_encoder::encode(&sign.return_to)),
                &[self.binding_cookie(request, &binding, oauth::TTL_MS)?],
            ));
        };
        let mut set = Vec::new();
        let outcome = self.session(provider, &signed, &peer, request, &mut set)?;
        set.extend(drop);
        Ok(redirect(&with(&sign.return_to, outcome), &set))
    }

    /// The invite code for the first sign-in held for this browser: the user made and signed in with the right one.
    fn invite(&self, request: &mut Request) -> Result<Reply, Failure> {
        let raw = bind::json_body(request)?;
        let body = bind::record(raw.as_ref())?.map(|p| p.string("code")).transpose()?;
        self.invited(request, body.flatten()).map_err(|e| self.fail(e))
    }

    fn invited(&self, request: &Request, code: Option<String>) -> Result<Reply, Error> {
        let binding = cookie(request, BINDING);
        let peer = self.map.client_address.of_request(request);
        let drop = vec![self.binding_cookie(request, "", 0)?];
        let error = |kind: &str, message: &str| {
            Value::object(vec![("error", Value::str(kind)), ("message", Value::str(message))])
        };
        let to = |path: String| Value::object(vec![("to", Value::str(path))]);
        if let Some(why) = self.map.client_address.refusal_request(request) {
            self.info(&format!("sign-up from {peer}: refused, {why}"));
            return Ok(answer(403, error(staff_errors::ADDRESS, staff_errors::ADDRESS_MESSAGE), &drop));
        }
        if staff_auth::tab_scoped(request) {
            // A View as tab's session is never the browser's sign-in, which this one would be.
            return Ok(answer(403, error("forbidden", "not in a View as tab"), &[]));
        }
        if !self.site.invites.admit(code.as_deref()) {
            if self.oauth.wrong_code(binding.as_deref()) {
                self.info(&format!("sign-up from {peer}: a wrong invite code"));
                return Ok(answer(403, error("invite", "Wrong code"), &[]));
            }
            return Ok(answer(200, to(with("/login", "expired")), &drop));
        }
        let Some(h) = self.oauth.take_held(binding.as_deref()) else {
            return Ok(answer(200, to(with("/login", "expired")), &drop));
        };
        let signed =
            match self.backend.call(|op| op.accounts().users().sign_in_making(&proved(&h.provider, &h.identity), true))
            {
                Ok(s) => s,
                Err(CallError::Unavailable(_)) => return Ok(answer(200, to(with(&h.return_to, "unavailable")), &drop)),
                Err(e) => return Err(e.into()),
            };
        let Some(signed) = signed else {
            return Err(Error::Thrown("java.lang.NullPointerException".to_string()));
        };
        let mut set = Vec::new();
        let outcome = self.session(&h.provider, &signed, &peer, request, &mut set)?;
        set.extend(drop);
        Ok(answer(200, to(with(&h.return_to, outcome)), &set))
    }

    /// A website session started for the user `signed` signed in as, its cookies added to `set` and the session the
    /// request had ended; the outcome, `ok`, `refused` or `unavailable`.
    fn session(
        &self,
        provider: &str,
        signed: &SignedIn,
        peer: &str,
        request: &Request,
        set: &mut Vec<String>,
    ) -> Result<&'static str, Error> {
        let started = match self.sessions.start_user(
            signed.user,
            signed.login,
            &self.map.client_address.recorded_request(request),
            request.header("User-Agent"),
        ) {
            Ok(Some(started)) => started,
            Ok(None) => return Ok("refused"),
            Err(CallError::Unavailable(_)) => return Ok("unavailable"),
            Err(e) => return Err(e.into()),
        };
        let Some(s) = self.auth.adopt(started) else {
            return Ok("unavailable");
        };
        let made = if signed.made { ", made by it" } else { "" };
        self.info(&format!("{provider} sign-in from {peer}: user #{}{made}", signed.user));
        if let Some(before) = self.auth.cookie_token(request)
            && before != s.token()
        {
            self.auth.logout(Some(&before));
        }
        set.extend(self.cookies.cookies(request, Some(&*s))?);
        Ok("ok")
    }

    fn binding_cookie(&self, request: &Request, value: &str, max_age_ms: i64) -> Result<String, Error> {
        let secure = self.cookies.secure(request)?;
        Ok(auth_endpoints::response_cookie_at(
            BINDING,
            value,
            BINDING_PATH,
            max_age_ms / 1000,
            secure,
            "Lax",
            date::now_ms(),
        ))
    }
}

fn proved(provider: &str, id: &Identity) -> Proved {
    Proved::of(provider, &id.subject, &id.username, &id.display_name, &id.avatar)
}

fn answer(status: u16, body: Value, set_cookies: &[String]) -> Reply {
    let mut b = Entity::new(status).header("Cache-Control", "no-store");
    for c in set_cookies {
        b = b.header("Set-Cookie", c);
    }
    Reply::Entity(b.body(json(body)))
}

/// `back` if it is a path of the site's own pages, else the root.
pub fn safe(back: Option<&str>) -> String {
    match back {
        Some(b) if RETURN.matches(b).unwrap_or(false) && !b.starts_with("/api/") => b.to_string(),
        _ => "/".to_string(),
    }
}

fn with(path: &str, outcome: &str) -> String {
    let (base, frag) = match path.find('#') {
        Some(hash) => path.split_at(hash),
        None => (path, ""),
    };
    let sep = if base.contains('?') { "&" } else { "?" };
    format!("{base}{sep}login={outcome}{frag}")
}

fn redirect(path: &str, set_cookies: &[String]) -> Reply {
    let mut b = Entity::new(302).header("Location", path).header("Cache-Control", "no-store");
    for c in set_cookies {
        b = b.header("Set-Cookie", c);
    }
    Reply::Entity(b)
}

/// The request's cookie `name`: the first of that name.
fn cookie(request: &Request, name: &str) -> Option<String> {
    request.cookies().into_iter().find(|(n, _)| n == name).map(|(_, v)| v)
}

/// `s` with every character but `A-Za-z0-9_.-` a `?`, cut to 64.
fn clip(s: &str) -> String {
    let t: String =
        s.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-') { c } else { '?' }).collect();
    t.chars().take(64).collect()
}
