//! `StaffErrors`: the website's own routes' failures as `{"error", "message"}`: 503 `database_unavailable` for a call
//! the database could not answer, 500 `internal` for any other failure of it, 401 `unauthorized` for no session, a
//! user's next account asked for too soon as 429 `rate_limited` with `Retry-After` and `nextMs` (epoch ms), and a
//! refusal of the admin module's as its kind says.
//!
//! Each `@ExceptionHandler` is a case of [`answer`]; an error no handler takes is thrown on to the container (500).

use fastrsc_admin::accounts::{self, Refusal, Refused};
use fastrsc_admin::hosted_refused::HostedRefused;
use fastrsc_admin::launchers;
use fastrsc_admin::staff_edits;
use fastrsc_backbone::database;
use fastrsc_map::json::Value;
use fastrsc_server::persist::StoreError;

use crate::backend::{CallError, DatabaseFailure, Unavailable};
use crate::http::{Body, Entity, Failure};
use crate::logger::{Level, Logger};
use crate::map::client_address::IndexOutOfBounds;
use crate::records;

pub const UNAVAILABLE: &str = "database_unavailable";
pub const UNAVAILABLE_MESSAGE: &str = "database unavailable";
/// A user or a character asked for by a request that names no public client, under `public_clients_only`.
pub const ADDRESS: &str = "address";
pub const ADDRESS_MESSAGE: &str = "no public client address: the website's proxy names none";

/// What a website route fails with, as the exceptions its Java throws.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// `Backend.Unavailable` (and `Backend.Busy`).
    Unavailable(Unavailable),
    /// `SiteEndpoints.Unauthorized`.
    Unauthorized,
    /// What the admin module throws: `Accounts.Refused` (`Users.TooSoon` and `Launchers.TooManyTries` among them),
    /// `HostedRefused`, a database's failure, or any other.
    Admin(accounts::Error),
    /// A store's failure out of a call that is no admin module's.
    Store(StoreError),
    /// Any other `RuntimeException`, by its `toString()`: no handler takes it.
    Thrown(String),
}

/// `SiteEndpoints.Unauthorized`'s message.
pub const UNAUTHORIZED_MESSAGE: &str = "no session: sign in first";

impl From<CallError<accounts::Error>> for Error {
    fn from(e: CallError<accounts::Error>) -> Error {
        match e {
            CallError::Unavailable(u) => Error::Unavailable(u),
            CallError::Failed(f) => Error::Admin(f),
        }
    }
}

impl From<CallError<StoreError>> for Error {
    fn from(e: CallError<StoreError>) -> Error {
        match e {
            CallError::Unavailable(u) => Error::Unavailable(u),
            CallError::Failed(f) => Error::Store(f),
        }
    }
}

impl From<Refused> for Error {
    fn from(r: Refused) -> Error {
        Error::Admin(accounts::Error::Refused(r))
    }
}

impl From<accounts::Error> for Error {
    fn from(e: accounts::Error) -> Error {
        Error::Admin(e)
    }
}

impl From<HostedRefused> for Error {
    fn from(h: HostedRefused) -> Error {
        Error::Admin(accounts::Error::Hosted(h))
    }
}

impl From<IndexOutOfBounds> for Error {
    fn from(e: IndexOutOfBounds) -> Error {
        Error::Thrown(e.to_string())
    }
}

impl From<Unavailable> for Error {
    fn from(u: Unavailable) -> Error {
        Error::Unavailable(u)
    }
}

/// `e.toString()`: its class and message.
pub fn java_string(e: &Error) -> String {
    match e {
        Error::Unavailable(u) if u.busy => format!("fastrsc.web.Backend$Busy: {u}"),
        Error::Unavailable(u) => format!("fastrsc.web.Backend$Unavailable: {u}"),
        Error::Unauthorized => format!("fastrsc.web.SiteEndpoints$Unauthorized: {UNAUTHORIZED_MESSAGE}"),
        Error::Admin(a) => staff_edits::java_string(a),
        Error::Store(s) => format!("{}: {s}", s.exception()),
        Error::Thrown(t) => t.clone(),
    }
}

/// The handlers: the answer to `e`, or the failure thrown on for an error none of them takes.
pub fn answer(e: &Error, now_ms: i64, log: &Logger) -> Failure {
    match e {
        Error::Unavailable(_) => Failure::Entity(error(503, UNAVAILABLE, UNAVAILABLE_MESSAGE)),
        Error::Unauthorized => Failure::Entity(error(401, "unauthorized", UNAUTHORIZED_MESSAGE)),
        Error::Admin(accounts::Error::Refused(r)) => Failure::Entity(refused(r, now_ms)),
        Error::Admin(accounts::Error::Hosted(h)) => Failure::Entity(hosted(h)),
        Error::Admin(a) => match a.database() {
            Some(d) => database(&d, log),
            None => Failure::Thrown(500),
        },
        Error::Store(s) => match s.database() {
            Some(d) => database(&d, log),
            None => Failure::Thrown(500),
        },
        Error::Thrown(_) => Failure::Thrown(500),
    }
}

/// `tooManyTries`, `tooSoon` and `refused`: Spring takes the most specific handler, a `Refused`'s subclass's first.
/// `Launchers.TooManyTries` is the refusal [`launchers::too_many_tries`] makes. Its body is Java's `Map.of`, whose
/// order of iteration a JVM draws at its start: written here in the order given.
fn refused(r: &Refused, now_ms: i64) -> Entity {
    if *r == launchers::too_many_tries() {
        let o = Value::object(vec![("error", Value::str("rate_limited")), ("message", Value::str(r.message()))]);
        return Entity::new(429)
            .header("Retry-After", "600")
            .header("Cache-Control", "no-store")
            .body(Body::Json(o.to_json()));
    }
    if let Some(at_ms) = r.at_ms() {
        let wait = 0.max(at_ms - now_ms);
        let o = Value::object(vec![
            ("error", Value::str("rate_limited")),
            ("message", Value::str(r.message())),
            ("nextMs", Value::Int(at_ms)),
        ]);
        return Entity::new(429)
            .header("Retry-After", &((wait + 999) / 1000).to_string())
            .header("Cache-Control", "no-store")
            .body(Body::Json(o.to_json()));
    }
    match r.kind() {
        Refusal::NotFound => error(404, "not_found", r.message()),
        Refusal::Taken | Refusal::Online | Refusal::Repeat => error(409, "taken", r.message()),
        Refusal::Forbidden => error(403, "forbidden", r.message()),
        Refusal::FirstCharacter => error(403, "first_character", r.message()),
        Refusal::InForce => error(409, "in_force", r.message()),
        Refusal::StepUp => error(403, "step_up", r.message()),
        Refusal::Denied => error(401, "unauthorized", UNAUTHORIZED_MESSAGE),
        Refusal::Rules | Refusal::BadExport => error(400, "rules", r.message()),
    }
}

/// A change of a user's script files or hosted bots refused, with its status and details.
fn hosted(h: &HostedRefused) -> Entity {
    let mut o = vec![("error".to_string(), Value::str(h.error())), ("message".to_string(), Value::str(h.message()))];
    for (k, v) in h.details() {
        match o.iter_mut().find(|(n, _)| n == k) {
            Some(e) => e.1 = records::admin(v),
            None => o.push((k.clone(), records::admin(v))),
        }
    }
    let mut b = Entity::new(h.status() as u16).header("Cache-Control", "no-store");
    if h.status() == 429 {
        b = b.header("Retry-After", "60");
    }
    b.body(Body::Json(Value::Object(o).to_json()))
}

fn database(e: &StoreError, log: &Logger) -> Failure {
    if database::connection_lost(e) || database::pool_timeout(e) {
        return Failure::Entity(error(503, UNAVAILABLE, UNAVAILABLE_MESSAGE));
    }
    log(Level::Warn, &format!("a staff route failed\n{e}"));
    Failure::Entity(error(500, "internal", "the request failed; the server's log says why"))
}

pub fn error(status: u16, kind: &str, message: &str) -> Entity {
    let o = Value::object(vec![("error", Value::str(kind)), ("message", Value::str(message))]);
    Entity::new(status).header("Cache-Control", "no-store").body(Body::Json(o.to_json()))
}
