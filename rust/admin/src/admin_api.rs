//! `fastrsc.backbone.admin.AdminApi`: the internal admin API the website calls (a proof of concept): the operator's
//! account tools ([`Accounts`], the same code `AccountsCli` runs), a website export's import, the world map's staff
//! logins, and the chat filter's lists for a staff member's map session ([`FilterWords`]), as JSON over HTTP on the
//! JDK's server as [`crate::http`] serves it. Its contract is `openapi.yaml` beside the Java class, served at
//! `/openapi.yaml`.
//!
//! Every request carries the shared secret (`Authorization: Bearer <secret>`), compared in constant time; a request
//! without it is answered 401 before anything is read. The server binds to the loopback address unless the config
//! names another, and refuses to start without a secret. A refusal is a status and
//! `{"error": <kind>, "message": <why>}`: 404 no account, 409 online (a password or a rename), taken or imported
//! before, 422 against the rules (a realm named for the group, a ban or a mute among them), 403 a map login that is not
//! a staff member's, 400 a request or export that does not read, 413 a body past its limit, 503 the database out of
//! reach.

use std::fmt;
use std::io;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use fastrsc_addresses::{client_addresses, trusted};
use fastrsc_backbone::database;
use fastrsc_backbone::sql::SqlError;
use fastrsc_java::properties::Properties;
use fastrsc_java::string as jstr;
use fastrsc_server::persist::StoreError;
use fastrsc_server::player::word_filter::Kind;
use fastrsc_server::staff::staff_rules::Capability;

use crate::accounts::{self, Accounts, MapPolicy, Refusal, Refused};
use crate::filter_words::FilterWords;
use crate::http::{Exchange, Response, Server};
use crate::json::{self, Value};
use crate::login_history_reads::{self, Filter, Range};
use crate::staff_actor::StaffActor;
use crate::users;

/// `AdminApi.Settings`: the config's keys, beside the deployment's (the importer's config file).
#[derive(Clone, Debug)]
pub struct Settings {
    pub bind: SocketAddr,
    pub secret: Vec<u8>,
    pub max_export_bytes: i32,
    pub scratch: PathBuf,
    pub map: MapPolicy,
}

/// Why the settings do not read: an `IllegalArgumentException`, which the command line answers with its message and
/// exit code 2, or another throwable (an `IOException`: a secret file that does not read, a host that does not
/// resolve), which stops it as the JVM stops on one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsError {
    IllegalArgument(String),
    Thrown(String),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SettingsError::IllegalArgument(m) | SettingsError::Thrown(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for SettingsError {}

fn illegal(message: impl Into<String>) -> SettingsError {
    SettingsError::IllegalArgument(message.into())
}

impl Settings {
    /// Settings that take only staff members' world map logins.
    pub fn new(bind: SocketAddr, secret: Vec<u8>, max_export_bytes: i32, scratch: PathBuf) -> Settings {
        Settings::with_player_logins(bind, secret, max_export_bytes, scratch, false)
    }

    /// Settings whose world map sessions last as long as [`MapPolicy::of`] says.
    pub fn with_player_logins(
        bind: SocketAddr,
        secret: Vec<u8>,
        max_export_bytes: i32,
        scratch: PathBuf,
        map_player_logins: bool,
    ) -> Settings {
        Settings { bind, secret, max_export_bytes, scratch, map: MapPolicy::of(map_player_logins) }
    }

    pub fn map_player_logins(&self) -> bool {
        self.map.players
    }

    /// ```text
    /// admin.secret_file = /etc/fastrsc/admin-secret   (required: its first line, at least 32 characters)
    /// admin.bind = 127.0.0.1                         (default)
    /// admin.port = 43480                             (default)
    /// admin.max_export_bytes = 16777216              (default)
    /// admin.scratch = /var/lib/fastrsc/admin         (default: java.io.tmpdir)
    /// admin.map_player_logins = true                 (default: every account logs in to the website; false: staff alone)
    /// admin.map_session_days = 30                    (default: a map session's life after its last use)
    /// admin.map_session_max_days = 90                (default: a map session's life after its login, at most)
    /// site.operator_sessions = false                 (default: true mints operator sessions, and they hold)
    /// ```
    pub fn of(p: &Properties, base: &Path) -> Result<Settings, SettingsError> {
        let file = jstr::trim(p.get_or("admin.secret_file", ""));
        if file.is_empty() {
            return Err(illegal("the admin API needs admin.secret_file: it does not start without a shared secret"));
        }
        let f = base.join(file);
        if std::fs::File::open(&f).is_err() {
            return Err(illegal(format!(
                "admin.secret_file {} cannot be read: the admin API does not start without a shared secret",
                f.display()
            )));
        }
        let bytes = std::fs::read(&f).map_err(|e| SettingsError::Thrown(format!("java.io.IOException: {e}")))?;
        let text = String::from_utf8(bytes).map_err(|_| {
            SettingsError::Thrown("java.nio.charset.MalformedInputException: Input length = 1".to_string())
        })?;
        let secret = jstr::strip(jstr::lines(&text).first().copied().unwrap_or("")).to_string();
        if jstr::length(&secret) < MIN_SECRET {
            return Err(illegal(format!(
                "admin.secret_file {} holds a secret of {} characters, under {MIN_SECRET}: the admin API does not start without a shared secret",
                f.display(),
                jstr::length(&secret)
            )));
        }
        let host = by_name(jstr::trim(p.get_or("admin.bind", "127.0.0.1")))?;
        let port = parse_int(jstr::trim(p.get_or("admin.port", "43480")))?;
        let max = parse_int(jstr::trim(p.get_or("admin.max_export_bytes", &(16 << 20).to_string())))?;
        if !(0..=0xFFFF).contains(&port) {
            return Err(illegal(format!("port out of range:{port}")));
        }
        Ok(Settings {
            bind: SocketAddr::new(host, port as u16),
            secret: secret.into_bytes(),
            max_export_bytes: max,
            scratch: Settings::scratch(p, base),
            map: Settings::map_policy(p)?,
        })
    }

    /// `admin.scratch`, relative to `base`; the JVM's temporary folder when unset, which is `/tmp` on Linux whatever
    /// `TMPDIR` says.
    pub fn scratch(p: &Properties, base: &Path) -> PathBuf {
        let scratch = jstr::trim(p.get_or("admin.scratch", ""));
        if scratch.is_empty() { PathBuf::from("/tmp") } else { base.join(scratch) }
    }

    /// The world map's logins as `admin.map_player_logins`, `.map_session_days` and `.map_session_max_days` say, and
    /// operator sessions as `site.operator_sessions` does.
    pub fn map_policy(p: &Properties) -> Result<MapPolicy, SettingsError> {
        let players = jstr::trim(p.get_or("admin.map_player_logins", "true"));
        if players != "true" && players != "false" {
            return Err(illegal(format!("admin.map_player_logins is true or false, not {players}")));
        }
        let idle = days(p, "admin.map_session_days", 30)?;
        let most = days(p, "admin.map_session_max_days", 90)?;
        if idle > most {
            return Err(illegal(format!(
                "admin.map_session_days ({idle}) is at most admin.map_session_max_days ({most})"
            )));
        }
        let operator = jstr::trim(p.get_or(OPERATOR_SESSIONS, "false"));
        if operator != "true" && operator != "false" {
            return Err(illegal(format!("{OPERATOR_SESSIONS} is true or false, not {operator}")));
        }
        Ok(MapPolicy::new(players == "true", of_days(idle)?, of_days(most)?).with_operator_sessions(operator == "true"))
    }
}

fn days(p: &Properties, key: &str, otherwise: i64) -> Result<i64, SettingsError> {
    let v = jstr::trim(p.get_or(key, ""));
    if v.is_empty() {
        return Ok(otherwise);
    }
    match fastrsc_java::number::parse_long(v, 10) {
        Ok(d) if d >= 1 => Ok(d),
        _ => Err(illegal(format!("{key} is a whole number of days, 1 or more, not {v}"))),
    }
}

/// `Duration.ofDays`.
fn of_days(d: i64) -> Result<Duration, SettingsError> {
    d.checked_mul(86_400)
        .map(|s| Duration::from_secs(s as u64))
        .ok_or_else(|| SettingsError::Thrown("java.lang.ArithmeticException: long overflow".to_string()))
}

/// `Integer.parseInt`, whose `NumberFormatException` is an `IllegalArgumentException`.
fn parse_int(s: &str) -> Result<i32, SettingsError> {
    fastrsc_java::number::parse_int(s, 10).map_err(|_| illegal(format!("For input string: \"{s}\"")))
}

/// `InetAddress.getByName`: a literal, an IPv6 one in brackets too, else the name resolved.
fn by_name(host: &str) -> Result<IpAddr, SettingsError> {
    let literal = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).unwrap_or(host);
    if let Ok(a) = literal.parse::<IpAddr>() {
        return Ok(a);
    }
    if host.is_empty() {
        return Ok(IpAddr::from([127, 0, 0, 1]));
    }
    (host, 0).to_socket_addrs().ok().and_then(|mut a| a.next()).map(|a| a.ip()).ok_or_else(|| {
        SettingsError::Thrown(format!("java.net.UnknownHostException: {host}: Name or service not known"))
    })
}

pub const MIN_SECRET: usize = 32;
/// The setting that turns operator sessions on ([`Accounts::operator_session`]): off unless `true`.
pub const OPERATOR_SESSIONS: &str = "site.operator_sessions";
const MAX_JSON: usize = 64 << 10;

/// The header naming the staff member a login history read is for: their world map session's id.
pub const ACTING_SESSION: &str = "X-Map-Session";
/// The header with the address the staff member's request came from, as the caller saw it; the caller's own if
/// absent.
pub const ACTING_PEER: &str = "X-Map-Peer";
/// The header with the staff member's world map session's token, their browser's credential, for a chat filter
/// request.
pub const ACTING_TOKEN: &str = "X-Map-Token";

/// What the server's handler holds.
struct Api {
    accounts: Arc<Accounts>,
    filter_words: FilterWords,
    secret: Vec<u8>,
    max_export: usize,
    map: MapPolicy,
    log: Arc<dyn Fn(&str) + Send + Sync>,
}

pub struct AdminApi {
    server: Server,
}

/// Why the API did not start: an `IllegalArgumentException` (no secret), or the bind's `IOException`.
#[derive(Debug)]
pub enum StartError {
    IllegalArgument(String),
    Io(io::Error),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StartError::IllegalArgument(m) => f.write_str(m),
            StartError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for StartError {}

impl AdminApi {
    /// Serves `accounts` at the settings' address until [`AdminApi::close`].
    pub fn start(
        accounts: Arc<Accounts>,
        settings: &Settings,
        log: Arc<dyn Fn(&str) + Send + Sync>,
    ) -> Result<AdminApi, StartError> {
        if settings.secret.len() < MIN_SECRET {
            return Err(StartError::IllegalArgument(format!(
                "the admin API does not start without a shared secret of {MIN_SECRET} characters"
            )));
        }
        let filter_words = FilterWords::new(accounts.deployment().clone(), accounts.staff_reads());
        let api = Arc::new(Api {
            accounts,
            filter_words,
            secret: settings.secret.clone(),
            max_export: usize::try_from(settings.max_export_bytes).unwrap_or(0),
            map: settings.map,
            log,
        });
        let server = Server::start(settings.bind, Arc::new(move |x: &mut Exchange<'_>| api.handle(x)))
            .map_err(StartError::Io)?;
        Ok(AdminApi { server })
    }

    pub fn address(&self) -> SocketAddr {
        self.server.address()
    }

    pub fn close(&mut self) {
        self.server.stop();
    }
}

/// `InetSocketAddress.toString` of a bound address: no host name, an IPv6 literal in brackets.
pub fn shown(a: SocketAddr) -> String {
    match a {
        SocketAddr::V4(v4) => format!("/{}:{}", v4.ip(), v4.port()),
        SocketAddr::V6(v6) => format!("/[{}]:{}", trusted::host_address(IpAddr::V6(*v6.ip())), v6.port()),
    }
}

// ---- requests ----

/// A route's answer: a status and a body, none for `sendResponseHeaders(status, -1)`.
struct Reply {
    status: u16,
    body: Body,
}

enum Body {
    None,
    Json(Value),
    /// The YAML spec as text, not JSON.
    Yaml(&'static str),
}

fn reply(status: u16, body: impl Into<Value>) -> Reply {
    Reply { status, body: Body::Json(body.into()) }
}

/// What a route throws: a refusal; a request that does not read (`BadRequest`: 400, or 413 for a body past its
/// limit); a body that is not JSON; a database failure (`DatabaseException`), with whether it is a pool's timeout and
/// whether the connection failed; or any other `RuntimeException`, by its `toString`, which the handler answers 500.
enum Fail {
    Refused(Refused),
    Bad(u16, String),
    Malformed(String),
    Database { pool_timeout: bool, connection_lost: bool, text: String },
    Thrown(String),
}

fn bad(status: u16, why: impl Into<String>) -> Fail {
    Fail::Bad(status, why.into())
}

fn database_failure(message: &str, pool_timeout: bool, connection_lost: bool) -> Fail {
    Fail::Database {
        pool_timeout,
        connection_lost,
        text: format!("fastrsc.backbone.Database$DatabaseException: {message}"),
    }
}

impl From<accounts::Error> for Fail {
    fn from(e: accounts::Error) -> Fail {
        match e {
            accounts::Error::Refused(r) => Fail::Refused(r),
            accounts::Error::Sql(e) => Fail::from(e),
            accounts::Error::Store(e) => match &e {
                StoreError::Sql { message, .. } => {
                    database_failure(message, database::pool_timeout(&e), database::connection_lost(&e))
                }
                other => Fail::Thrown(other.to_string()),
            },
            accounts::Error::Thrown(f) => Fail::Thrown(f.to_string()),
            accounts::Error::Hosted(h) => Fail::Thrown(format!("fastrsc.backbone.admin.HostedRefused: {h}")),
        }
    }
}

impl From<SqlError> for Fail {
    fn from(e: SqlError) -> Fail {
        database_failure(&e.message, e.pool_timeout, e.connection_lost())
    }
}

impl From<Refused> for Fail {
    fn from(r: Refused) -> Fail {
        Fail::Refused(r)
    }
}

impl From<json::Malformed> for Fail {
    fn from(m: json::Malformed) -> Fail {
        Fail::Malformed(m.message)
    }
}

/// A request's query: each key once, its last value, in the order the keys came.
type Query = Vec<(String, String)>;

fn query_get<'q>(query: &'q Query, key: &str) -> Option<&'q str> {
    query.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

impl Api {
    fn handle(&self, x: &mut Exchange<'_>) -> Response {
        let mut status = 500;
        let mut headers = Vec::new();
        let r = if !self.authorized(x) {
            headers.push(("WWW-Authenticate".to_string(), "Bearer".to_string()));
            Ok(error(401, "unauthorized", "a request carries the shared secret: Authorization: Bearer <secret>"))
        } else {
            self.route(x)
        };
        let response = match r {
            Ok(r) => {
                status = r.status;
                send(r, headers)
            }
            Err(e) => {
                (self.log)(&format!("admin API: {} {} failed: {e}", x.method(), x.raw_path()));
                send(error(500, "internal", "the request failed; the server's log says why"), headers)
            }
        };
        (self.log)(&format!("admin API: {} {} {status}", x.method(), x.raw_path()));
        response
    }

    fn authorized(&self, x: &Exchange<'_>) -> bool {
        let Some(h) = x.header("Authorization") else {
            return false;
        };
        let Some(given) = h.strip_prefix("Bearer ") else {
            return false;
        };
        is_equal(jstr::strip(given).as_bytes(), &self.secret)
    }

    /// The route's reply, or the `RuntimeException` it threw past its catches, by its `toString`.
    fn route(&self, x: &mut Exchange<'_>) -> Result<Reply, String> {
        let method = x.method().to_string();
        let path = segments(x.raw_path())?;
        let query = query(x.raw_query())?;
        match self.route_in(x, &method, &path, &query) {
            Ok(r) => Ok(r),
            Err(Fail::Refused(e)) => Ok(match e.kind() {
                Refusal::NotFound => error(404, "not_found", e.message()),
                Refusal::Online => error(409, "online", e.message()),
                Refusal::Taken => error(409, "taken", e.message()),
                Refusal::Repeat => error(409, "imported_before", e.message()),
                Refusal::Rules => error(422, "rules", e.message()),
                Refusal::BadExport => error(400, "bad_export", e.message()),
                Refusal::Denied => error(403, "denied", e.message()),
                Refusal::Forbidden => error(403, "forbidden", e.message()),
                Refusal::FirstCharacter => error(403, "first_character", e.message()),
                Refusal::InForce => error(409, "in_force", e.message()),
                Refusal::StepUp => error(403, "step_up", e.message()),
            }),
            Err(Fail::Bad(status, why)) => {
                Ok(error(status, if status == 413 { "too_large" } else { "bad_request" }, &why))
            }
            Err(Fail::Malformed(m)) => Ok(error(400, "bad_request", &format!("the body is not JSON: {m}"))),
            Err(Fail::Database { pool_timeout, connection_lost, text }) => {
                if pool_timeout {
                    return Ok(error(503, "database", "the database's connections are all in use"));
                }
                if connection_lost {
                    return Ok(error(503, "database", "the database is out of reach"));
                }
                (self.log)(&format!("admin API: {method} {}: {text}", x.raw_path()));
                Ok(error(500, "internal", "the change failed; the server's log says why"))
            }
            Err(Fail::Thrown(t)) => Err(t),
        }
    }

    fn route_in(&self, x: &mut Exchange<'_>, method: &str, path: &[String], query: &Query) -> Result<Reply, Fail> {
        let accounts = &self.accounts;
        if path.len() == 1 && path[0] == "openapi.yaml" {
            return Ok(if allow(method, "GET") {
                Reply { status: 200, body: Body::Yaml(spec()) }
            } else {
                not_allowed()
            });
        }
        if path.len() < 2 || path[0] != "v1" {
            return Ok(error(404, "not_found", "no such path"));
        }
        let resource = path[1].as_str();
        let n = path.len();
        if resource == "health" && n == 2 {
            return Ok(if allow(method, "GET") { reply(200, Value::map().with("ok", true)) } else { not_allowed() });
        }
        if resource == "names" && n == 3 {
            if !allow(method, "GET") {
                return Ok(not_allowed());
            }
            let c = accounts.name_check(&path[2])?;
            let o = Value::map().with("name", c.name).with("available", c.available).with("reason", c.reason);
            return Ok(reply(200, o));
        }
        if resource == "imports" && n == 2 {
            if !allow(method, "POST") {
                return Ok(not_allowed());
            }
            let zip = body(x, self.max_export)?;
            return Ok(reply(201, imported(&accounts.import_export(&zip, query_get(query, "name"))?)));
        }
        if resource == "map-sessions" && n == 3 && path[2] == "logout" {
            if !allow(method, "POST") {
                return Ok(not_allowed());
            }
            let b = json_body(x)?;
            let token = string(&b, "token", true)?;
            let reason = or(string(&b, "reason", false)?, "logout");
            let ended = accounts.map_logout_by_token(token, Some(reason))?;
            return Ok(if ended {
                Reply { status: 204, body: Body::None }
            } else {
                error(404, "not_found", "no live map session has the token")
            });
        }
        if resource == "map-sessions" && n == 3 && path[2] == "resolve" {
            if !allow(method, "POST") {
                return Ok(not_allowed());
            }
            let b = json_body(x)?;
            let s = accounts.map_resolve(string(&b, "token", true)?, &self.map)?;
            return Ok(match s {
                None => error(404, "not_found", "no live map session has the token"),
                Some(s) => reply(200, map_session(&s)),
            });
        }
        if resource == "map-sessions" && (n == 3 || n == 4 && path[3] == "end") {
            let id = &path[2];
            if n == 4 {
                if !allow(method, "POST") {
                    return Ok(not_allowed());
                }
                let b = json_body(x)?;
                accounts.map_logout(id, string(&b, "reason", true)?)?;
                return Ok(Reply { status: 204, body: Body::None });
            }
            if !allow(method, "GET") {
                return Ok(not_allowed());
            }
            let s = accounts.map_session(id, &self.map)?;
            let o = Value::map()
                .with("session", s.id)
                .with("username", s.username)
                .with("group", s.group)
                .with("groupName", s.group_name)
                .with("staff", s.staff)
                .with("valid", s.valid);
            return Ok(reply(200, o));
        }
        if resource == "filter-words" && n == 2 {
            if !allow(method, "GET") {
                return Ok(not_allowed());
            }
            let l = self.filter_words.lists(&self.staff_actor(x)?)?;
            let o = Value::map().with("bad", l.bad).with("good", l.good).with("alert", l.alert);
            return Ok(reply(200, o));
        }
        if resource == "filter-words" && (n == 3 || n == 4) {
            let Ok(kind) = Kind::of_key(&path[2]) else {
                return Ok(error(404, "not_found", &format!("no word list {}: bad, good or alert", path[2])));
            };
            let words = if n == 3 {
                if !allow(method, "POST") {
                    return Ok(not_allowed());
                }
                let b = json_body(x)?;
                let staff = self.staff_actor(x)?;
                self.filter_words.add(&staff, kind, required(string(&b, "word", true)?))?
            } else {
                if !allow(method, "DELETE") {
                    return Ok(not_allowed());
                }
                self.filter_words.remove(&self.staff_actor(x)?, kind, &path[3])?
            };
            return Ok(reply(200, Value::map().with("list", kind.key()).with("words", words)));
        }
        if resource == "logins" || resource == "login-refusals" {
            return self.login_history(x, method, path, query);
        }
        if resource == "users" {
            return self.users(x, method, path);
        }
        if resource == "accounts" && n == 2 {
            if !allow(method, "POST") {
                return Ok(not_allowed());
            }
            let b = json_body(x)?;
            let name = required(string(&b, "name", true)?);
            let password = required(string(&b, "password", true)?);
            let ip = creation_ip(string(&b, "creationIp", false)?)?;
            let a = accounts.create_given(name, password, &ip, bool_of(&b, "adminOnly")?)?;
            return Ok(reply(201, account(&a)));
        }
        if resource == "accounts" && n >= 3 {
            let name = path[2].as_str();
            let part = if n == 3 { "" } else { path[3].as_str() };
            if n > 4 {
                return Ok(error(404, "not_found", "no such path"));
            }
            return match part {
                "" => {
                    Ok(if allow(method, "GET") { reply(200, account(&accounts.lookup(name)?)) } else { not_allowed() })
                }
                "password" => {
                    if !allow(method, "PUT") {
                        return Ok(not_allowed());
                    }
                    let b = json_body(x)?;
                    accounts.set_password(name, required(string(&b, "password", true)?))?;
                    Ok(Reply { status: 204, body: Body::None })
                }
                "group" => {
                    if !allow(method, "PUT") {
                        return Ok(not_allowed());
                    }
                    let b = json_body(x)?;
                    // `String.valueOf` of a name or a whole number.
                    let g = match b.get("group") {
                        Some(Value::Str(s)) => s.clone(),
                        Some(Value::Long(l)) => l.to_string(),
                        _ => return Err(bad(400, "group is a group id or name")),
                    };
                    no_realm(b.contains_key("realm"))?;
                    let c = accounts.set_group(name, &g, bool_of(&b, "owner")?)?;
                    Ok(reply(
                        200,
                        Value::map().with("username", c.username).with("before", c.before).with("group", c.after),
                    ))
                }
                "bans" => {
                    if method == "POST" {
                        let b = json_body(x)?;
                        let minutes = number(&b, "minutes")?;
                        no_realm(b.contains_key("realm"))?;
                        let ban = accounts.ban(name, minutes, Some(or(string(&b, "by", false)?, "admin-api")))?;
                        return Ok(reply(201, Value::map().with("until", ban.until)));
                    }
                    if method == "DELETE" {
                        no_realm(query_get(query, "realm").is_some())?;
                        return Ok(reply(200, Value::map().with("lifted", accounts.unban(name)?)));
                    }
                    Ok(not_allowed())
                }
                "mute" => {
                    if !allow(method, "PUT") {
                        return Ok(not_allowed());
                    }
                    let b = json_body(x)?;
                    let minutes = number(&b, "minutes")?;
                    let global_only = bool_of(&b, "globalChatOnly")?;
                    no_realm(b.contains_key("realm"))?;
                    let m = accounts.mute(name, minutes, global_only)?;
                    Ok(reply(200, Value::map().with("until", m.until).with("globalChatOnly", m.global_only)))
                }
                "rename" => {
                    if !allow(method, "POST") {
                        return Ok(not_allowed());
                    }
                    let b = json_body(x)?;
                    let new_name = required(string(&b, "newName", true)?);
                    let inappropriate = bool_of(&b, "inappropriate")?;
                    let reason = or(string(&b, "reason", false)?, "");
                    let by = or(string(&b, "by", false)?, "admin-api");
                    let admin_only = bool_of(&b, "adminOnly")?;
                    let r = accounts.rename_given(name, new_name, inappropriate, Some(reason), by, admin_only)?;
                    let o = Value::map()
                        .with("from", r.from)
                        .with("to", r.to)
                        .with("changeType", r.change_type)
                        .with("formerName", r.former_name)
                        .with("atLogout", r.at_logout);
                    Ok(reply(200, o))
                }
                _ => Ok(error(404, "not_found", "no such path")),
            };
        }
        Ok(error(404, "not_found", "no such path"))
    }

    /// The peer a staff member's request came from: the caller's header, else the caller's own address.
    fn peer(x: &Exchange<'_>) -> String {
        match x.header(ACTING_PEER) {
            Some(p) if !jstr::is_blank(p) => jstr::strip(p).to_string(),
            _ => trusted::host_address(x.remote().ip()),
        }
    }

    /// Who a chat filter request is for ([`FilterWords`]): the staff member whose live world map session's token the
    /// [`ACTING_TOKEN`] header carries, as the account stands now ([`Accounts::staff_actor`]); none, a token no
    /// session has and a session that no longer holds are refused alike, 403 `denied`. A session's id, which staff
    /// rows name and anyone who reads them sees, makes no actor here.
    fn staff_actor(&self, x: &Exchange<'_>) -> Result<StaffActor, Fail> {
        let peer = Api::peer(x);
        Ok(self.accounts.staff_actor(x.header(ACTING_TOKEN), Some(&peer), &self.map)?)
    }

    /// Who a login history read is for: the [`ACTING_SESSION`] header's live world map session, as the account stands
    /// now; any other is refused alike, 403 `denied`. The session's id is no credential (the shared secret is the
    /// API's one): it names whom the caller reads for, so that the reader's group under the staff rules
    /// (`StaffReads`), not the caller's, decides what is read and shown, and the read's staff row is theirs.
    fn reader(&self, x: &Exchange<'_>) -> Result<StaffActor, Fail> {
        let id = x.header(ACTING_SESSION);
        let peer = Api::peer(x);
        match self.accounts.staff_actor_by_session(id, Some(&peer), &self.map) {
            Ok(a) => Ok(a),
            Err(accounts::Error::Refused(_)) => Err(Fail::Refused(Refused::new(
                Refusal::Denied,
                format!(
                    "the login history is read for a staff member: {ACTING_SESSION} names their live world map session"
                ),
            ))),
            Err(e) => Err(e.into()),
        }
    }

    /// The users (docs/2026-11-27-users-and-accounts.md): POST `/v1/users` `{label}` makes a test login; GET
    /// `/v1/users/{user}` reads one; POST `/v1/users/{user}/accounts` `{name, creationIp, adminOnly}` gives them a new
    /// account; POST `/v1/users/{user}/sessions` `{label, hours}` mints an operator session
    /// ([`Accounts::operator_session`]), its token in that answer alone; DELETE `/v1/users/{user}/sessions/{id}` ends
    /// one. A user is named as `Users::resolve` names one (`#<id>`, `handle:`, `label:`, …).
    fn users(&self, x: &mut Exchange<'_>, method: &str, path: &[String]) -> Result<Reply, Fail> {
        let accounts = &self.accounts;
        let n = path.len();
        let part = if n >= 4 { path[3].as_str() } else { "" };
        let allowed = match n {
            2 => Some("POST"),
            3 => Some("GET"),
            4 if part == "accounts" || part == "sessions" => Some("POST"),
            5 if part == "sessions" => Some("DELETE"),
            _ => None,
        };
        let Some(allowed) = allowed else {
            return Ok(error(404, "not_found", "no such path"));
        };
        if !allow(method, allowed) {
            return Ok(not_allowed());
        }
        let users = accounts.users();
        if n == 2 {
            let b = json_body(x)?;
            let id = users.create_given(string(&b, "label", true)?, true)?;
            return Ok(reply(201, user(&users.user(id)?)));
        }
        let Some(u) = users.resolve(Some(&path[2]))? else {
            return Ok(error(
                404,
                "not_found",
                &format!(
                    "no user {} (#<id>, handle:<handle>, <provider>:<subject>, account:<name>, label:<label>)",
                    path[2]
                ),
            ));
        };
        if n == 3 {
            return Ok(reply(200, user(&users.user(u)?)));
        }
        if part == "accounts" {
            let b = json_body(x)?;
            let name = required(string(&b, "name", true)?);
            let ip = creation_ip(string(&b, "creationIp", false)?)?;
            let a = accounts.create_for(u, name, &ip, bool_of(&b, "adminOnly")?)?;
            return Ok(reply(201, account(&a)));
        }
        if n == 4 {
            let b = json_body(x)?;
            let hours = number(&b, "hours")?.clamp(0, (accounts::OPERATOR_SESSION_MAX.as_secs() / 3600) as i64 + 1);
            let s = accounts.operator_session(u, hours * 3_600_000, string(&b, "label", true)?, &self.map)?;
            let o = Value::map()
                .with("session", s.id)
                .with("token", s.token)
                .with("expiresAt", s.expires_ms)
                .with("username", s.username);
            return Ok(reply(201, o));
        }
        Ok(if accounts.end_operator_session(u, &path[4])? {
            Reply { status: 204, body: Body::None }
        } else {
            error(404, "not_found", &format!("no operator session {} of the user's", path[4]))
        })
    }

    /// The login history (docs/schema.md §2.2, `LoginHistoryReads`): GET `/v1/logins` by character, account or
    /// address; `/v1/logins/online` at a time; `/v1/logins/ips` of an account and `/v1/logins/accounts` of an
    /// address; `/v1/login-refusals`. A read by address, or of addresses, takes the admin rank; below it the rows come
    /// without the fields that name an address or a device.
    fn login_history(&self, x: &Exchange<'_>, method: &str, path: &[String], query: &Query) -> Result<Reply, Fail> {
        let n = path.len();
        let part = if n == 3 { path[2].as_str() } else { "" };
        let refusals = path[1] == "login-refusals";
        if n > 3 || refusals && n != 2 || !["", "online", "ips", "accounts"].contains(&part) {
            return Ok(error(404, "not_found", "no such path"));
        }
        if !allow(method, "GET") {
            return Ok(not_allowed());
        }
        let who = self.reader(x)?;
        let reads = self.accounts.staff_reads();
        let limit = i64::from(login_history_reads::MAX_LIMIT)
            .min(long_param(query, "limit")?.unwrap_or(i64::from(login_history_reads::DEFAULT_LIMIT)))
            as i32;
        if limit < 1 {
            return Err(bad(400, "limit is 1 or more"));
        }
        let from = long_param(query, "from")?;
        let to = long_param(query, "to")?;
        let before = query_get(query, "before");
        let ip = match query_get(query, "ip") {
            Some(text) => Some(range(text)?),
            None => None,
        };
        let read = || -> Result<Reply, Fail> {
            if refusals {
                return Ok(page(reads.login_refusals(
                    &who,
                    query_get(query, "name"),
                    ip.as_ref(),
                    from,
                    to,
                    before,
                    limit,
                )?));
            }
            match part {
                "online" => {
                    if ip.is_some() {
                        reads.require(&who, Capability::SeePrivate)?;
                        return Err(bad(
                            400,
                            "ip is no filter of who was online: read /v1/logins?ip= for an address's sessions",
                        ));
                    }
                    let Some(at) = long_param(query, "at")? else {
                        return Err(bad(400, "at is required: the wall ms to read who was online at"));
                    };
                    let world = long_param(query, "world")?;
                    Ok(page(reads.online(&who, at, world.map(|w| w as i32), before, limit)?))
                }
                "ips" => {
                    let Some(account) = query_get(query, "account") else {
                        return Err(bad(400, "account is required"));
                    };
                    let items = reads.addresses_of(&who, account, from, to, limit)?;
                    Ok(reply(200, Value::map().with("items", Value::List(items))))
                }
                "accounts" => {
                    let Some(ip) = ip.as_ref() else {
                        return Err(bad(400, "ip is required"));
                    };
                    let items = reads.accounts_on(&who, ip, from, to, limit)?;
                    Ok(reply(200, Value::map().with("items", Value::List(items))))
                }
                _ => {
                    let character = long_param(query, "character")?;
                    let account = query_get(query, "account");
                    let world = long_param(query, "world")?;
                    if character.is_none() && account.is_none() && ip.is_none() {
                        return Err(bad(400, "one of character, account or ip is required"));
                    }
                    let f = Filter {
                        character,
                        account: account.map(str::to_string),
                        ip: ip.clone(),
                        world: world.map(|w| w as i32),
                        from,
                        to,
                        user: None,
                    };
                    Ok(page(reads.logins(&who, &f, before, limit)?))
                }
            }
        };
        match read() {
            // `LoginHistoryReads.BadCursor`: a cursor that does not read.
            Err(Fail::Thrown(t)) if t.starts_with(login_history_reads::BAD_CURSOR) => {
                let message = t.strip_prefix(login_history_reads::BAD_CURSOR).and_then(|m| m.strip_prefix(": "));
                Err(bad(400, message.unwrap_or("")))
            }
            other => other,
        }
    }
}

fn page(p: login_history_reads::Page) -> Reply {
    reply(200, Value::map().with("items", Value::List(p.items)).with("next", p.next))
}

fn range(ip: &str) -> Result<Range, Fail> {
    Range::of(ip).map_err(|e| bad(400, e.message.unwrap_or_default()))
}

/// A whole number in the query, none when absent.
fn long_param(query: &Query, key: &str) -> Result<Option<i64>, Fail> {
    let Some(v) = query_get(query, key) else {
        return Ok(None);
    };
    fastrsc_java::number::parse_long(jstr::strip(v), 10)
        .map(Some)
        .map_err(|_| bad(400, format!("{key} is a whole number")))
}

/// The group, a ban and a mute are the whole account's, in every realm (docs/account-changes.md §8): a request
/// naming a realm is refused rather than made in every realm.
fn no_realm(names_realm: bool) -> Result<(), Fail> {
    if names_realm {
        return Err(Fail::Refused(Refused::new(
            Refusal::Rules,
            "the group, a ban and a mute are the whole account's, in every realm: name no realm",
        )));
    }
    Ok(())
}

fn allow(method: &str, allowed: &str) -> bool {
    method == allowed
}

fn not_allowed() -> Reply {
    error(405, "method_not_allowed", "the path takes another method")
}

fn error(status: u16, kind: &str, message: &str) -> Reply {
    reply(status, Value::map().with("error", kind).with("message", message))
}

fn send(r: Reply, mut headers: Vec<(String, String)>) -> Response {
    let body = match r.body {
        Body::None => return Response { status: r.status, headers, body: None },
        Body::Yaml(text) => {
            headers.push(("Content-Type".to_string(), "application/yaml".to_string()));
            text.as_bytes().to_vec()
        }
        Body::Json(v) => {
            headers.push(("Content-Type".to_string(), "application/json".to_string()));
            json::write(&v).into_bytes()
        }
    };
    Response { status: r.status, headers, body: Some(body) }
}

/// `MessageDigest.isEqual`: in time that depends on the given value's length alone, each byte past the secret's
/// length compared with its first.
fn is_equal(given: &[u8], secret: &[u8]) -> bool {
    if secret.is_empty() {
        return given.is_empty();
    }
    let mut diff = given.len() ^ secret.len();
    for (i, g) in given.iter().enumerate() {
        let s = if i < secret.len() { secret[i] } else { secret[0] };
        diff |= usize::from(g ^ s);
    }
    diff == 0
}

pub fn spec() -> &'static str {
    include_str!("../../../backbone/src/main/resources/fastrsc/backbone/admin/openapi.yaml")
}

/// The path's segments, each decoded, `+` kept as itself; the `IllegalArgumentException` of an escape that does not
/// read, by its `toString`.
fn segments(raw_path: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for s in raw_path.split('/') {
        if !s.is_empty() {
            out.push(url_decode(&s.replace('+', "%2B"))?);
        }
    }
    Ok(out)
}

fn query(raw: Option<&str>) -> Result<Query, String> {
    let mut out: Query = Vec::new();
    let Some(raw) = raw else {
        return Ok(out);
    };
    for kv in jstr::split(raw, '&') {
        let eq = kv.find('=');
        let k = url_decode(eq.map_or(kv, |e| &kv[..e]))?;
        let v = match eq {
            None => String::new(),
            Some(e) => url_decode(&kv[e + 1..])?,
        };
        match out.iter_mut().find(|(key, _)| *key == k) {
            Some(slot) => slot.1 = v,
            None => out.push((k, v)),
        }
    }
    Ok(out)
}

/// `URLDecoder.decode(s, UTF_8)`: `+` a space, each run of `%xx` escapes the UTF-8 bytes of its text (U+FFFD for
/// each malformed sequence), counted in UTF-16 units as Java counts them.
fn url_decode(s: &str) -> Result<String, String> {
    let units: Vec<u16> = s.encode_utf16().collect();
    let n = units.len();
    let mut out: Vec<u16> = Vec::with_capacity(n);
    let mut i = 0;
    while i < n {
        let c = units[i];
        if c == u16::from(b'+') {
            out.push(u16::from(b' '));
            i += 1;
        } else if c == u16::from(b'%') {
            let mut bytes: Vec<u8> = Vec::new();
            let mut c = c;
            while i + 2 < n && c == u16::from(b'%') {
                let hex = String::from_utf16_lossy(&units[i + 1..i + 3]);
                let v = fastrsc_java::number::parse_int(&hex, 16).map_err(|_| {
                    format!(
                        "java.lang.IllegalArgumentException: URLDecoder: Illegal hex characters in escape (%) pattern - Error at index {} in: \"{hex}\"",
                        bad_digit(&units[i + 1..i + 3])
                    )
                })?;
                if v < 0 {
                    return Err(
                        "java.lang.IllegalArgumentException: URLDecoder: Illegal hex characters in escape (%) pattern - negative value"
                            .to_string(),
                    );
                }
                bytes.push(v as u8);
                i += 3;
                if i < n {
                    c = units[i];
                }
            }
            if i < n && c == u16::from(b'%') {
                return Err("java.lang.IllegalArgumentException: URLDecoder: Incomplete trailing escape (%) pattern"
                    .to_string());
            }
            out.extend(jstr::decode_utf8(&bytes).encode_utf16());
        } else {
            out.push(c);
            i += 1;
        }
    }
    Ok(String::from_utf16_lossy(&out))
}

/// Where `Integer.parseInt(s, 16)` of two units finds its first bad one, a sign first counting as good.
fn bad_digit(units: &[u16]) -> usize {
    let start = usize::from(matches!(units.first(), Some(&c) if c == u16::from(b'+') || c == u16::from(b'-')));
    (start..units.len()).find(|&i| fastrsc_java::character::digit(u32::from(units[i]), 16) < 0).unwrap_or(units.len())
}

/// The body, at most `limit` bytes.
fn body(x: &mut Exchange<'_>, limit: usize) -> Result<Vec<u8>, Fail> {
    let mut b: Vec<u8> = Vec::new();
    let mut buf = vec![0u8; 64 << 10];
    loop {
        match x.read_body(&mut buf) {
            Ok(0) => return Ok(b),
            Ok(n) => {
                if b.len() + n > limit {
                    return Err(bad(413, format!("the body is larger than {limit} bytes")));
                }
                b.extend_from_slice(&buf[..n]);
            }
            // The chunked stream throws its failure again as the body's close drains it, and a failure cannot
            // suppress itself: the `IllegalArgumentException` that makes escapes the route.
            Err(_) if x.chunked() => {
                return Err(Fail::Thrown(
                    "java.lang.IllegalArgumentException: Self-suppression not permitted".to_string(),
                ));
            }
            Err(e) => return Err(bad(400, format!("the body could not be read: {e}"))),
        }
    }
}

/// The body as a JSON object.
fn json_body(x: &mut Exchange<'_>) -> Result<Value, Fail> {
    let v = json::read(&jstr::decode_utf8(&body(x, MAX_JSON)?))?;
    if !matches!(v, Value::Map(_)) {
        return Err(bad(400, "the body is a JSON object"));
    }
    Ok(v)
}

/// An account's creation IP as the request gives it: an address, written as the worlds write it
/// (`ClientAddresses.canonical`), and 0.0.0.0 when absent; anything else refused, so no row holds text that no
/// address matches.
fn creation_ip(given: Option<&str>) -> Result<String, Fail> {
    let Some(given) = given else {
        return Ok("0.0.0.0".to_string());
    };
    client_addresses::canonical(given).ok_or_else(|| bad(400, "creationIp is an IPv4 or IPv6 address"))
}

/// The value at `key`: a string, or none where it is absent or null (refused where `required`).
fn string<'b>(b: &'b Value, key: &str, required: bool) -> Result<Option<&'b str>, Fail> {
    match b.get(key) {
        None | Some(Value::Null) => {
            if required {
                return Err(bad(400, format!("{key} is required")));
            }
            Ok(None)
        }
        Some(Value::Str(s)) => Ok(Some(s)),
        Some(_) => Err(bad(400, format!("{key} is a string"))),
    }
}

/// A required string, which [`string`] has refused when absent.
fn required(s: Option<&str>) -> &str {
    s.expect("a required string is present")
}

fn number(b: &Value, key: &str) -> Result<i64, Fail> {
    match b.get(key) {
        Some(Value::Long(l)) => Ok(*l),
        _ => Err(bad(400, format!("{key} is a whole number"))),
    }
}

fn bool_of(b: &Value, key: &str) -> Result<bool, Fail> {
    match b.get(key) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(v)) => Ok(*v),
        Some(_) => Err(bad(400, format!("{key} is true or false"))),
    }
}

fn or<'a>(v: Option<&'a str>, otherwise: &'a str) -> &'a str {
    v.unwrap_or(otherwise)
}

// ---- bodies ----

fn map_session(s: &accounts::MapSession) -> Value {
    let mut o = Value::map().with("session", s.id.as_str());
    if let Some(token) = &s.token {
        o.put("token", token.as_str());
    }
    let mut capabilities: Vec<&str> = s.capabilities.iter().map(|c: &Capability| c.key()).collect();
    capabilities.sort_by(|a, b| jstr::compare_to(a, b).cmp(&0));
    o.with("expiresAt", s.expires_ms)
        .with("username", s.username.as_str())
        .with("group", s.group)
        .with("groupName", s.group_name.as_str())
        .with("staff", s.staff)
        .with("capabilities", capabilities.into_iter().map(Value::from).collect::<Vec<_>>())
        .with("characters", s.characters.clone())
}

fn user(u: &users::User) -> Value {
    Value::map()
        .with("id", u.id)
        .with("handle", u.handle.as_str())
        .with("label", u.label.as_str())
        .with("test", u.test)
        .with("group", u.rank)
        .with("groupName", u.group_name.as_str())
        .with("logins", u.logins.iter().map(|l| Value::from(l.provider.as_str())).collect::<Vec<_>>())
        .with("accounts", u.accounts.iter().map(|a| Value::from(a.name.as_str())).collect::<Vec<_>>())
}

fn account(a: &accounts::Account) -> Value {
    let sessions: Vec<Value> = a
        .sessions
        .iter()
        .map(|held| {
            Value::map().with("world", held.world).with("worldName", held.world_name.as_str()).with("live", held.live)
        })
        .collect();
    let characters: Vec<Value> = a
        .characters
        .iter()
        .map(|c| {
            Value::map()
                .with("realm", c.realm.as_str())
                .with("id", c.id)
                .with("lastLogin", c.last_login)
                .with("lastIp", c.last_ip.as_str())
        })
        .collect();
    let former: Vec<Value> = a
        .former_names
        .iter()
        .map(|f| {
            Value::map()
                .with("name", f.name.as_str())
                .with("changeType", f.change_type)
                .with("changedAt", f.changed_at)
                .with("changedBy", f.changed_by.as_str())
                .with("reason", f.reason.as_str())
        })
        .collect();
    let imports: Vec<Value> = a
        .imports
        .iter()
        .map(|i| {
            Value::map()
                .with("id", i.id)
                .with("sourceServer", i.source_server.as_str())
                .with("sourceAccount", i.source_account)
                .with("sourceUsername", i.source_username.as_str())
                .with("realm", i.realm.clone())
        })
        .collect();
    Value::map()
        .with("id", a.id)
        .with("username", a.username.as_str())
        .with("formerName", a.former_name.as_str())
        .with("createdAt", a.created_at)
        .with("creationIp", a.creation_ip.as_str())
        .with("sessions", Value::List(sessions))
        .with("group", a.group)
        .with("groupName", a.group_name.as_str())
        .with("bannedUntil", a.banned_until)
        .with("muteExpires", a.mute_expires)
        .with("globalMute", a.global_mute)
        .with("characters", Value::List(characters))
        .with("formerNames", Value::List(former))
        .with("imports", Value::List(imports))
}

fn imported(i: &accounts::Imported) -> Value {
    let e = &i.entry;
    Value::map()
        .with("username", i.username.as_str())
        .with("importId", e.import_id)
        .with("sourceServer", e.candidate.source_server.as_str())
        .with("sourceAccount", e.candidate.source_account)
        .with("sourceUsername", e.candidate.username.as_str())
        .with("realm", e.realm.clone())
        .with("identityId", e.identity_id)
        .with("characterId", e.character_id)
        .with("warnings", e.warnings.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_and_a_query_decode_as_url_decoder_does() {
        assert_eq!(segments("/v1/names/Plain%20Joe").unwrap(), vec!["v1", "names", "Plain Joe"]);
        assert_eq!(segments("//v1//a+b/").unwrap(), vec!["v1", "a+b"]);
        assert_eq!(url_decode("%C3%A9+x").unwrap(), "é x");
        assert_eq!(url_decode("%C3").unwrap(), "\u{FFFD}");
        assert_eq!(url_decode("%+1").unwrap(), "\u{1}");
        assert!(url_decode("%-1").is_err());
        assert!(url_decode("%zz").is_err());
        assert!(url_decode("a%4").is_err());
        assert!(url_decode("%").is_err());
        let q = query(Some("a=1&b&a=2&c=x%3Dy")).unwrap();
        assert_eq!(q, vec![("a".into(), "2".into()), ("b".into(), String::new()), ("c".into(), "x=y".into())]);
    }

    #[test]
    fn the_secret_is_compared_whole() {
        assert!(is_equal(b"abc", b"abc"));
        assert!(!is_equal(b"abd", b"abc"));
        assert!(!is_equal(b"ab", b"abc"));
        assert!(!is_equal(b"abcd", b"abc"));
        assert!(!is_equal(b"", b"abc"));
    }
}
