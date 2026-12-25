//! `SiteEndpoints`: the signed-in user's own routes (docs/2026-11-27-users-and-accounts.md, The API): who they are,
//! their accounts and characters, a name's availability, a new account, their website sessions and game login
//! history, a character of theirs in full, a login token to play one in the browser client, and signing out
//! everywhere; and, for anyone, each realm's hiscores and how many played it lately. Each reads the session from the
//! cookie and asks the database for it at once, so a session revoked a moment ago is no session here: 401
//! `unauthorized` without one, 503 `database_unavailable` while the database cannot be reached. A refusal is 400
//! `rules`, 403 `forbidden`, 404 `not_found` or 409 `taken`, with why ([`staff_errors`]). Writes are JSON from the
//! site's own pages (`WriteGuard`); every answer is `no-store`.
//!
//! Java's `Map.of` answers (a provider, a session's facts, a hiscores row, a kill, the activity) iterate in an order
//! each JVM draws at its start: written here in the order given.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use fastrsc_admin::accounts::{self, MapPolicy, MapSession, Refusal, Refused};
use fastrsc_admin::users::{self, HiscoreStanding, HiscoreTable, OwnedAccount, RealmStats, User};
use fastrsc_java::number;
use fastrsc_map::json::Value;

use crate::backend::Backend;
use crate::http::{Body, Entity, Failure, Reply, Request, Site, bind, date};
use crate::logger::{Level, Logger};
use crate::map::auth_endpoints::AuthEndpoints;
use crate::map::game_site::GameSite;
use crate::map::map_settings::MapSettings;
use crate::map::shared_cache;
use crate::map::staff_auth::StaffAuth;
use crate::rate_limit::RateLimit;
use crate::records::{self, opt_int, opt_str};
use crate::site_boot::BootFacts;
use crate::site_settings::SiteSettings;
use crate::staff_errors::{self, Error};

const RECENT_WINDOW_MS: i64 = 48 * 3_600_000;
/// How long a shared cache keeps the site's facts, a hiscores page, and the activity ([`shared_cache`]).
pub const SITE_SHARED_S: i32 = 60;
pub const HISCORES_SHARED_S: i32 = 30;
pub const ACTIVITY_SHARED_S: i32 = 60;
const RECENT_TTL_NANOS: i64 = 60_000_000_000;
/// More skills than any world counts; a table past a realm's own is empty.
const MAX_SKILLS: i32 = 32;

/// The activity as last read: when (ns), and each realm's figures.
#[derive(Clone)]
struct Recent {
    at_nanos: i64,
    stats: Vec<(String, RealmStats)>,
}

pub struct SiteEndpoints {
    site: Arc<SiteSettings>,
    backend: Arc<Backend>,
    auth: Arc<StaffAuth>,
    cookies: Arc<AuthEndpoints>,
    map: Arc<MapSettings>,
    policy: MapPolicy,
    worlds: Arc<GameSite>,
    /// The login tokens minted, counted by user.
    tokens: RateLimit,
    recent: Mutex<Option<Recent>>,
    started: Instant,
    log: Logger,
    /// `StaffErrors`' log.
    errors_log: Logger,
}

impl SiteEndpoints {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        site: Arc<SiteSettings>,
        backend: Arc<Backend>,
        auth: Arc<StaffAuth>,
        cookies: Arc<AuthEndpoints>,
        map: Arc<MapSettings>,
        policy: MapPolicy,
        worlds: Arc<GameSite>,
        log: Logger,
        errors_log: Logger,
    ) -> SiteEndpoints {
        let per_minute = site.play_tokens.per_minute;
        let tokens = RateLimit::new(map.client_address.clone(), date::now_ms, per_minute, per_minute);
        SiteEndpoints {
            site,
            backend,
            auth,
            cookies,
            map,
            policy,
            worlds,
            tokens,
            recent: Mutex::new(None),
            started: Instant::now(),
            log,
            errors_log,
        }
    }

    /// The routes, in the class's order.
    pub fn routes(self: &Arc<Self>, site: &mut Site) -> Result<(), String> {
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/site"], move |_, _| me.site())?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/me"], move |req, _| me.me(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/me/sessions"], move |req, _| me.sessions(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/me/sessions/{id}/revoke"], move |req, _| me.revoke_session(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/me/history"], move |req, _| me.history(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/me/logout-everywhere"], move |req, _| me.logout_everywhere(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/play/token"], move |req, _| me.play_token(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/me/characters/{realm}/{name}"], move |req, _| me.character(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/hiscores/{realm}"], move |req, _| me.hiscores(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/hiscores/{realm}/{name}"], move |req, _| me.hiscore_character(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/activity"], move |_, _| me.activity())?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/names/{name}"], move |req, _| me.name(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/accounts"], move |req, _| me.create(req))
    }

    fn fail(&self, e: Error) -> Failure {
        staff_errors::answer(&e, date::now_ms(), &self.errors_log)
    }

    /// What every page knows from its start ([`crate::site_boot::SiteBoot`] puts it in the page): each provider's
    /// name and start, how many characters a user may have logged in in each realm (`onlineLimit`, the sign-up
    /// policy's default), and each realm in the map's order with its card's `label` (`site.realm.<key>.label`, null
    /// unset), where a click on it leads (`labelHref`, `site.realm.<key>.label_href`, null unset) and its conf's facts:
    /// `tickMs` (`game_tick`), `skills` (how many its characters have), `modes` (the iron man modes its characters may
    /// play: 1 Ironman, 2 Ultimate, 3 Hardcore), its experience rates, `authenticClients`: whether its worlds take the
    /// authentic clients (the launcher offers rsc-c and APOS there alone), and `auctionHouse`: whether it has the
    /// auction house (`spawn_auction_npcs`), whose listings the site shows.
    fn site(&self) -> Result<Reply, Failure> {
        let facts = self.site_facts_of().map_err(|e| self.fail(e))?;
        Ok(shared(facts, SITE_SHARED_S))
    }

    fn site_facts_of(&self) -> Result<Value, Error> {
        let providers: Vec<Value> = self
            .site
            .providers
            .iter()
            .map(|p| {
                Value::object(vec![
                    ("id", Value::str(p.id.as_str())),
                    ("name", Value::str(p.name.as_str())),
                    ("start", Value::str(format!("/api/auth/oauth/{}/start", p.id))),
                ])
            })
            .collect();
        let mut realms = Vec::new();
        let online_limit = self.backend.call(|op| {
            for m in &self.map.realms {
                let r = op.accounts().rules(&m.key);
                let label = self.site.realm_labels.get(&m.key);
                realms.push(Value::object(vec![
                    ("realm", Value::str(m.key.as_str())),
                    ("label", label.map_or(Value::Null, |l| Value::str(l.text.as_str()))),
                    ("labelHref", label.map_or(Value::Null, |l| opt_str(l.href.as_deref()))),
                    ("tickMs", Value::Int(r.tick_ms.into())),
                    ("skills", Value::Int(r.skills.into())),
                    ("modes", Value::Array(if r.iron_man { (1..=3).map(Value::Int).collect() } else { Vec::new() })),
                    ("combatXpRate", Value::Double(r.combat_xp_rate)),
                    ("skillingXpRate", Value::Double(r.skilling_xp_rate)),
                    ("authenticClients", Value::Bool(r.authentic_clients)),
                    ("auctionHouse", Value::Bool(r.auction_house)),
                ]));
            }
            Ok::<_, accounts::Error>(op.accounts().users().policy()?.default_online_limit)
        })?;
        Ok(Value::object(vec![
            ("providers", Value::Array(providers)),
            ("onlineLimit", Value::Int(online_limit.into())),
            ("realms", Value::Array(realms)),
        ]))
    }

    fn me_of(&self, s: &MapSession) -> Result<Value, Error> {
        let u = self.backend.call(|op| op.accounts().users().user(s.user_id))?;
        Ok(Value::object(vec![
            ("user", own_user(&u, s.staff)),
            ("needsFirstCharacter", Value::Bool(u.accounts.is_empty())),
            (
                "session",
                Value::object(vec![
                    ("via", Value::str(s.via.as_str())),
                    ("staff", Value::Bool(s.staff)),
                    ("capabilities", records::capability_keys(s)),
                    ("expiresMs", Value::Int(s.expires_ms)),
                ]),
            ),
        ]))
    }

    fn me(&self, request: &mut Request) -> Result<Reply, Failure> {
        let s = self.session(request).map_err(|e| self.fail(e))?;
        Ok(ok(self.me_of(&s).map_err(|e| self.fail(e))?))
    }

    /// The user's sessions: `{"current", "sessions": [website sessions], "launchers": [{"id", "kind", "label",
    /// "createdMs", "lastUsedMs", "lastIp"}]}`, the launchers' and runners' (docs/launcher.md §4).
    fn sessions(&self, request: &mut Request) -> Result<Reply, Failure> {
        (|| {
            let s = self.session(request)?;
            let sessions = self.backend.call(|op| op.accounts().sessions_of(s.user_id, &self.policy))?;
            let launchers = self.backend.call(|op| op.accounts().launchers().sessions(s.user_id))?;
            Ok(ok(Value::object(vec![
                ("current", Value::str(s.id.as_str())),
                ("sessions", Value::Array(sessions.iter().map(records::user_session).collect())),
                ("launchers", Value::Array(launchers.iter().map(records::launcher_session).collect())),
            ])))
        })()
        .map_err(|e| self.fail(e))
    }

    /// One of the user's website sessions ended, this one too, and the characters its browser tokens logged in logged
    /// out where they play (Accounts#logOut); 404 for none of theirs. Ending this one drops its cookie.
    fn revoke_session(&self, request: &mut Request) -> Result<Reply, Failure> {
        let id = request.var("id").unwrap_or_default().to_string();
        (|| {
            let s = not_view_as(self.session(request)?)?;
            if !self.backend.call(|op| op.accounts().end_session_of(s.user_id, &id, Some("revoked by its user")))? {
                return Err(Refused::new(Refusal::NotFound, "no such session of yours").into());
            }
            let mut b = Entity::new(200).header("Cache-Control", "no-store");
            if id == s.id {
                self.auth.logout(self.auth.token(request).as_deref());
                for c in self.cookies.cookies(request, None)? {
                    b = b.header("Set-Cookie", &c);
                }
            }
            Ok(Reply::Entity(b.body(json(Value::object(vec![("revoked", Value::Bool(true))])))))
        })()
        .map_err(|e| self.fail(e))
    }

    fn history(&self, request: &mut Request) -> Result<Reply, Failure> {
        let before = bind::number_or(request, "before", 0, i64::MIN, i64::MAX)?;
        let limit = bind::number_or(request, "limit", 50, i32::MIN.into(), i32::MAX.into())? as i32;
        (|| {
            let s = self.session(request)?;
            let h = self.backend.call(|op| op.accounts().users().history(s.user_id, before, limit))?;
            Ok(ok(Value::object(vec![("sessions", Value::Array(h.iter().map(records::game_session).collect()))])))
        })()
        .map_err(|e| self.fail(e))
    }

    /// Every website session of the user ended, this one too, its cookie dropped.
    fn logout_everywhere(&self, request: &mut Request) -> Result<Reply, Failure> {
        (|| {
            let s = not_view_as(self.session(request)?)?;
            let n = self.backend.call(|op| op.accounts().logout_user(s.user_id, Some("logout everywhere")))?;
            self.auth.logout(self.auth.token(request).as_deref());
            let mut b = Entity::new(200).header("Cache-Control", "no-store");
            for c in self.cookies.cookies(request, None)? {
                b = b.header("Set-Cookie", &c);
            }
            Ok(Reply::Entity(b.body(json(Value::object(vec![("ended", Value::Int(n.into()))])))))
        })()
        .map_err(|e| self.fail(e))
    }

    /// A login token for the browser client (`Users#playToken`): `{"world", "character"}`, the character by its
    /// account's name, the world's realm its realm, answers `{"account", "token"}`, the client's name and password for
    /// one login there and its reconnects; 404 while the website serves no browser client to that world. At most
    /// `PlayTokens::per_minute` a minute of a user, then 429 `rate_limited`. The token is never put in a URL, a log or
    /// a page's storage.
    fn play_token(&self, request: &mut Request) -> Result<Reply, Failure> {
        let raw = bind::json_body(request)?;
        let body = match bind::record(raw.as_ref())? {
            None => None,
            Some(p) => Some((p.int("world")?, p.string("character")?)),
        };
        (|| {
            let s = self.session(request)?;
            let (world, character) = match body {
                Some((Some(w), Some(c))) if !fastrsc_java::string::is_blank(&c) => (w, c),
                _ => return Err(Refused::new(Refusal::Rules, "a world and a character, by number and name").into()),
            };
            if self.map.play.is_none() || self.worlds.link(world).is_none() {
                return Err(Refused::new(Refusal::NotFound, format!("no browser client plays world {world}")).into());
            }
            let wait = self.tokens.admit(&s.user_id.to_string(), true);
            if wait > 0 {
                let o = Value::object(vec![
                    ("error", Value::str("rate_limited")),
                    ("message", Value::str("too many requests: try again shortly")),
                ]);
                return Ok(Reply::Entity(
                    Entity::new(429)
                        .header("Retry-After", &((wait + 999) / 1000).to_string())
                        .header("Cache-Control", "no-store")
                        .body(json(o)),
                ));
            }
            let t = &self.site.play_tokens;
            let minted = self.backend.call(|op| {
                op.accounts().users().play_token(
                    s.user_id,
                    &s.id,
                    &character,
                    world,
                    i64::from(t.unused_seconds) * 1000,
                    i64::from(t.idle_seconds) * 1000,
                )
            })?;
            Ok(ok(Value::object(vec![
                ("account", Value::str(minted.account.as_str())),
                ("token", Value::str(minted.token.as_str())),
            ])))
        })()
        .map_err(|e| self.fail(e))
    }

    /// One of the user's characters in full (`Users#character`): account `name`'s (any case) in realm `realm`; 404
    /// `not_found` for none of the user's.
    fn character(&self, request: &mut Request) -> Result<Reply, Failure> {
        let realm = request.var("realm").unwrap_or_default().to_string();
        let name = request.var("name").unwrap_or_default().to_string();
        (|| {
            let s = self.settled(request)?;
            let c = self.backend.call(|op| op.accounts().users().character(s.user_id, &realm, &name))?;
            let Some(c) = c else {
                return Err(Refused::new(Refusal::NotFound, "no such character of yours").into());
            };
            Ok(ok(records::character_detail(&c)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// A page of a realm's hiscores (`Users#hiscores`), for anyone: `table` `overall`, `skill:<index>`, `npc:<id>` or
    /// `npcs` (every NPC's kills); `mode` 0 (every character), or the iron man mode 1, 2 or 3; `page` from 1, `per`
    /// rows a page ([`users::HISCORE_PAGE`] to [`users::HISCORE_PAGE_MAX`], held to them); `name` narrows the rows to
    /// the names holding it. `{"rows": [{"rank", "account", "level", "value", "iron"}], "total", "page", "pages",
    /// "perPage", "found"}`, `value` whole experience or kills. 404 for a realm the map does not serve, 400 for a table
    /// or mode it cannot read.
    fn hiscores(&self, request: &mut Request) -> Result<Reply, Failure> {
        let realm = request.var("realm").unwrap_or_default().to_string();
        let table = bind::param_or(request, "table", "overall")?;
        let int = |r: &mut Request, n: &str, d: i32| bind::number_or(r, n, d.into(), i32::MIN.into(), i32::MAX.into());
        let mode = int(request, "mode", 0)? as i32;
        let page = int(request, "page", 1)? as i32;
        let per = int(request, "per", users::HISCORE_PAGE)? as i32;
        let name = bind::param(request, "name")?;
        (|| {
            self.hiscore_realm(&realm)?;
            let t = table_of(&table)?;
            if !(0..=3).contains(&mode) {
                return Err(Refused::new(Refusal::Rules, format!("mode is 0 to 3, not {mode}")).into());
            }
            let h =
                self.backend.call(|op| op.accounts().users().hiscores(&realm, t, mode, page, per, name.as_deref()))?;
            let rows: Vec<Value> = h
                .rows
                .iter()
                .map(|r| {
                    Value::object(vec![
                        ("rank", Value::Int(r.rank.into())),
                        ("account", Value::str(r.account.as_str())),
                        ("level", Value::Int(r.level.into())),
                        ("value", Value::Int(r.value)),
                        ("iron", Value::Int(r.iron_mode.into())),
                    ])
                })
                .collect();
            Ok(shared(
                Value::object(vec![
                    ("rows", Value::Array(rows)),
                    ("total", Value::Int(h.total.into())),
                    ("page", Value::Int(h.page.into())),
                    ("pages", Value::Int(h.pages.into())),
                    ("perPage", Value::Int(h.per_page.into())),
                    ("found", opt_int(h.found)),
                ]),
                HISCORES_SHARED_S,
            ))
        })()
        .map_err(|e| self.fail(e))
    }

    /// A character on a realm's hiscores, by its account's name in any case (`Users#hiscoreCharacter`), for anyone:
    /// `{"account", "iron", "overall": {"rank", "level", "value"}, "skills": [{"rank", "level", "value"}], "npcs":
    /// {"rank", "level", "value"}, "kills": [{"npc", "rank", "value"}]}`, the skills in the world's order, `npcs`
    /// every NPC's kills (level 0), a rank null where the table does not list it, `kills` each NPC's table that lists
    /// it (by NPC id, the lowest first). 404 for a realm the map does not serve, and for a name the hiscores do not
    /// list, as for none.
    fn hiscore_character(&self, request: &mut Request) -> Result<Reply, Failure> {
        let realm = request.var("realm").unwrap_or_default().to_string();
        let name = request.var("name").unwrap_or_default().to_string();
        (|| {
            self.hiscore_realm(&realm)?;
            let h = self.backend.call(|op| op.accounts().users().hiscore_character(&realm, &name))?;
            let Some(h) = h else {
                return Err(
                    Refused::new(Refusal::NotFound, format!("no character {name} on the hiscores of {realm}")).into()
                );
            };
            let kills: Vec<Value> = h
                .kills
                .iter()
                .map(|k| {
                    Value::object(vec![
                        ("npc", Value::Int(k.npc.into())),
                        ("rank", Value::Int(k.rank.into())),
                        ("value", Value::Int(k.kills)),
                    ])
                })
                .collect();
            Ok(shared(
                Value::object(vec![
                    ("account", Value::str(h.account.as_str())),
                    ("iron", Value::Int(h.iron_mode.into())),
                    ("overall", standing(&h.overall)),
                    ("skills", Value::Array(h.skills.iter().map(standing).collect())),
                    ("npcs", standing(&h.npcs)),
                    ("kills", Value::Array(kills)),
                ]),
                HISCORES_SHARED_S,
            ))
        })()
        .map_err(|e| self.fail(e))
    }

    fn hiscore_realm(&self, realm: &str) -> Result<(), Error> {
        if !self.map.realms.iter().any(|r| r.key == realm) {
            return Err(Refused::new(Refusal::NotFound, format!("no realm {realm}")).into());
        }
        Ok(())
    }

    /// Each realm in figures (`Users#realmStats`), for anyone: `{"realms": [{"realm", "recent", "characters",
    /// "upSinceMs", "combatXpRate", "skillingXpRate"}], "windowMs"}` in the map's realm order, `recent` the characters
    /// that played in the last 48 hours, `upSinceMs` null while no world of it is up. Asked of the database at most
    /// once a minute.
    fn activity(&self) -> Result<Reply, Failure> {
        let facts = self.activity_facts_of().map_err(|e| self.fail(e))?;
        Ok(shared(facts, ACTIVITY_SHARED_S))
    }

    fn activity_facts_of(&self) -> Result<Value, Error> {
        // As Java's volatile field: read, and replaced when stale, without a lock held over the call.
        let mut r = self.recent.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let now = self.started.elapsed().as_nanos() as i64;
        let stale = r.as_ref().is_none_or(|r| now - r.at_nanos > RECENT_TTL_NANOS);
        if stale {
            let stats = self.backend.call(|op| op.accounts().users().realm_stats(RECENT_WINDOW_MS))?;
            let fresh = Recent { at_nanos: now, stats };
            *self.recent.lock().unwrap_or_else(PoisonError::into_inner) = Some(fresh.clone());
            r = Some(fresh);
        }
        let r = r.expect("read or made above");
        let mut realms = Vec::new();
        for m in &self.map.realms {
            let st = r.stats.iter().find(|(k, _)| *k == m.key).map(|(_, s)| s);
            realms.push(Value::object(vec![
                ("realm", Value::str(m.key.as_str())),
                ("recent", Value::Int(st.map_or(0, |s| s.recent).into())),
                ("characters", Value::Int(st.map_or(0, |s| s.characters).into())),
                ("upSinceMs", st.map_or(Value::Null, |s| opt_int(s.up_since_ms))),
                ("combatXpRate", st.map_or(Value::Null, |s| Value::Double(s.combat_xp_rate))),
                ("skillingXpRate", st.map_or(Value::Null, |s| Value::Double(s.skilling_xp_rate))),
            ]));
        }
        Ok(Value::object(vec![("realms", Value::Array(realms)), ("windowMs", Value::Int(RECENT_WINDOW_MS))]))
    }

    fn name(&self, request: &mut Request) -> Result<Reply, Failure> {
        let name = request.var("name").unwrap_or_default().to_string();
        (|| {
            self.session(request)?;
            let n = self.backend.call(|op| op.accounts().users().name_check(Some(&name)))?;
            Ok(ok(Value::object(vec![
                ("name", Value::str(n.name.as_str())),
                ("available", Value::Bool(n.available)),
                ("code", opt_str(n.code.as_deref())),
                ("reason", opt_str(n.reason.as_deref())),
            ])))
        })()
        .map_err(|e| self.fail(e))
    }

    /// A new account of the user's, which claims its name in every realm; 201 with it. 429 `rate_limited` while the
    /// user's creation bucket is empty (`Users.TooSoon`, [`staff_errors`]); under `public_clients_only`, 403 `address`
    /// for a request that names no public client, as a world refuses its registration:
    /// a deliberate deviation (design §2, D-public-clients).
    fn create(&self, request: &mut Request) -> Result<Reply, Failure> {
        let raw = bind::json_body(request)?;
        let body = bind::record(raw.as_ref())?.map(|p| p.string("name")).transpose()?;
        (|| {
            let s = self.session(request)?;
            let name = body.flatten();
            if let Some(why) = self.map.client_address.refusal_request(request) {
                (self.log)(
                    Level::Info,
                    &format!(
                        "refusing the character of user {} from {}: {why}",
                        s.user_id,
                        self.map.client_address.of_request(request)
                    ),
                );
                return Ok(Reply::Entity(staff_errors::error(
                    403,
                    staff_errors::ADDRESS,
                    staff_errors::ADDRESS_MESSAGE,
                )));
            }
            let peer = self.map.client_address.recorded_request(request);
            let a = self
                .backend
                .call(|op| op.accounts().users().create_account(s.user_id, name.as_deref(), Some(&peer)))?;
            Ok(Reply::Entity(Entity::new(201).header("Cache-Control", "no-store").body(json(own_account(&a)))))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The request's session, of a user who owns an account: one who owns none yet makes their first before their
    /// other routes answer (`Refusal::FirstCharacter`, 403 `first_character`). `/api/me`, the name check, making an
    /// account, the account page's routes (sessions, history) and the logouts answer anyway.
    fn settled(&self, request: &Request) -> Result<MapSession, Error> {
        let s = self.session(request)?;
        if !self.backend.call(|op| op.accounts().users().has_account(s.user_id))? {
            return Err(Refused::new(Refusal::FirstCharacter, "make your first character first").into());
        }
        Ok(s)
    }

    /// The request's session as the database answers for it now; [`Error::Unauthorized`] for none.
    fn session(&self, request: &Request) -> Result<MapSession, Error> {
        session(&self.backend, &self.auth, &self.policy, request)
    }
}

/// The request's website session as the database answers for it now; [`Error::Unauthorized`] for none.
pub fn session(
    backend: &Backend,
    auth: &StaffAuth,
    policy: &MapPolicy,
    request: &Request,
) -> Result<MapSession, Error> {
    let Some(token) = auth.token(request) else {
        return Err(Error::Unauthorized);
    };
    backend.call(|op| op.accounts().map_resolve(Some(&token), policy))?.ok_or(Error::Unauthorized)
}

/// `s`, refused (`Refusal::Forbidden`) for a View as session (`Accounts#viewAs`): the user's account security (their
/// sessions, their launchers and runners) is theirs alone, never changed under View as.
pub fn not_view_as(s: MapSession) -> Result<MapSession, Error> {
    if s.via == accounts::VIEW_AS_VIA {
        return Err(Refused::new(Refusal::Forbidden, "not under View as").into());
    }
    Ok(s)
}

impl BootFacts for SiteEndpoints {
    /// The `/api/me` answer for the request's session; null for none.
    fn me_or_null(&self, request: &Request) -> Result<Value, String> {
        let s = match self.session(request) {
            Ok(s) => s,
            Err(Error::Unauthorized) => return Ok(Value::Null),
            Err(e) => return Err(staff_errors::java_string(&e)),
        };
        self.me_of(&s).map_err(|e| staff_errors::java_string(&e))
    }

    fn site_facts(&self) -> Result<Value, String> {
        self.site_facts_of().map_err(|e| staff_errors::java_string(&e))
    }

    fn activity_facts(&self) -> Result<Value, String> {
        self.activity_facts_of().map_err(|e| staff_errors::java_string(&e))
    }
}

/// User `u` as their own pages see them: `Users.User` without the database's ids, a character named by its
/// account's name and its realm; with `handle`, the user's handle too, which the staff pages name users by (a staff
/// session's own, and a user as staff see them).
pub fn own_user(u: &User, handle: bool) -> Value {
    let mut o = Vec::new();
    if handle {
        o.push(("handle", Value::str(u.handle.as_str())));
    }
    o.extend([
        ("label", Value::str(u.label.as_str())),
        ("rank", Value::Int(u.rank.into())),
        ("groupName", Value::str(u.group_name.as_str())),
        ("bannedUntil", Value::Int(u.banned_until)),
        ("muteExpires", Value::Int(u.mute_expires)),
        ("globalMute", Value::Int(u.global_mute)),
        ("createdMs", Value::Int(u.created_ms)),
        ("onlineLimit", records::online_limit(&u.online_limit)),
        ("nextCreateMs", Value::Int(u.next_create_ms)),
        ("logins", Value::Array(u.logins.iter().map(own_login).collect())),
        ("accounts", Value::Array(u.accounts.iter().map(own_account).collect())),
        ("banReason", opt_str(u.ban_reason.as_deref())),
    ]);
    if handle {
        o.push(("test", Value::Bool(u.test)));
    }
    Value::object(o)
}

/// `OwnLogin`: a provider's login of the user's (`Users.Login`) without its id.
pub fn own_login(l: &users::Login) -> Value {
    Value::object(vec![
        ("provider", Value::str(l.provider.as_str())),
        ("subject", Value::str(l.subject.as_str())),
        ("username", Value::str(l.username.as_str())),
        ("displayName", Value::str(l.display_name.as_str())),
        ("avatar", Value::str(l.avatar.as_str())),
        ("linkedMs", Value::Int(l.linked_ms)),
        ("lastUsedMs", Value::Int(l.last_used_ms)),
    ])
}

/// `OwnAccount`: an account of the user's (`Users.OwnedAccount`) without its id, its characters (`OwnCharacter`)
/// without theirs.
fn own_account(a: &OwnedAccount) -> Value {
    let characters = a
        .characters
        .iter()
        .map(|c| {
            Value::object(vec![
                ("realm", Value::str(c.realm.as_str())),
                ("totalLevel", Value::Int(c.total_level.into())),
                ("combatLevel", Value::Int(c.combat_level.into())),
                ("questPoints", Value::Int(c.quest_points.into())),
                ("online", records::user_online(c.online.as_ref())),
                ("lastSeenMs", Value::Int(c.last_seen_ms)),
                ("lastWorld", opt_int(c.last_world)),
            ])
        })
        .collect();
    Value::object(vec![
        ("name", Value::str(a.name.as_str())),
        ("createdMs", Value::Int(a.created_ms)),
        ("characters", Value::Array(characters)),
    ])
}

fn standing(st: &HiscoreStanding) -> Value {
    Value::object(vec![
        ("rank", opt_int(st.rank)),
        ("level", Value::Int(st.level.into())),
        ("value", Value::Int(st.value)),
    ])
}

/// A hiscores table by its name: refused ([`Refusal::Rules`]) for one it cannot read.
pub fn table_of(table: &str) -> Result<HiscoreTable, Error> {
    if table == "overall" {
        return Ok(HiscoreTable::Overall);
    }
    if table == "npcs" {
        return Ok(HiscoreTable::NpcOverall);
    }
    // A number `Integer.parseInt` refuses is refused below.
    if let Some(i) = table.strip_prefix("skill:").and_then(|i| number::parse_int(i, 10).ok())
        && (0..MAX_SKILLS).contains(&i)
    {
        return Ok(HiscoreTable::Skill(i));
    }
    if let Some(id) = table.strip_prefix("npc:").and_then(|i| number::parse_int(i, 10).ok())
        && id >= 0
    {
        return Ok(HiscoreTable::Npc(id));
    }
    Err(Refused::new(Refusal::Rules, format!("table is overall, skill:<index>, npc:<id> or npcs, not {table}")).into())
}

pub fn json(v: Value) -> Body {
    Body::Json(v.to_json())
}

/// A `ResponseEntity.ok()` with `Cache-Control: no-store`.
pub fn ok(body: Value) -> Reply {
    Reply::Entity(Entity::new(200).header("Cache-Control", "no-store").body(json(body)))
}

/// [`ok`], kept `seconds` by a shared cache: an answer the same for every caller.
pub fn shared(body: Value, seconds: i32) -> Reply {
    Reply::Entity(
        Entity::new(200)
            .header("Cache-Control", "no-store")
            .header(shared_cache::HEADER, &shared_cache::keep(seconds))
            .body(json(body)),
    )
}
