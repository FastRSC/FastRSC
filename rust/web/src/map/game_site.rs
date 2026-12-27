//! `GameSite`: what the website reads of the game process, which serves the worlds live (fastrsc-realm-http): its
//! world list (`/api/worlds`) and its realms' cards (`/api/realms/players`), each read at most once every
//! [`FRESH_NANOS`] by the first caller after, as long as a shared cache keeps them; and the memory asks the website
//! makes for its users (`/api/realms/{realm}/memory`), with the realm's own map token of the website's (`site`).
//! Pages read the lists from the game process themselves, at [`GameSite::origin`]; the website reads them for what it
//! writes into its own pages and answers, at its own origin of the game process's (`game_origin_local`). A list that
//! cannot be read, or that the game process gave as no list, is the one read last, empty where none was. A request at the website's origin for a path the game
//! process serves ([`game_paths::PREFIXES`]) is handed on to it as it came ([`GameSite::forward`]).

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use fastrsc_java::uri::Uri;
use fastrsc_map::game_paths;
use fastrsc_map::json::{Node, Value};

use crate::http::{Chain, Failure, Request as SiteRequest, Response, Thrown};
use crate::http_client::{self, Head, Request, Taker};

/// How long the lists read are used before they are read again.
pub const FRESH_NANOS: i64 = 1_000_000_000;
/// How long a list's read waits.
const READ: Duration = Duration::from_secs(2);
/// The most bytes of an answer read.
const ANSWER_MOST: usize = 16 << 20;
/// How long a request handed on waits for each read of its answer.
const FORWARD_READ: Duration = Duration::from_secs(30);
/// The most of a request's body the website hands on: the game's routes read none but a memory ask's, which the
/// website itself sends there.
const FORWARD_BODY_MOST: u64 = 1 << 20;
/// The header a request handed on carries: one that comes back with it was handed on by a website, so a game origin
/// that names a website, this one or another, ends at the second hop with 508 rather than going round.
pub const FORWARDED: &str = "Fastrsc-Forwarded";

/// The headers of one hop alone (RFC 9110 §7.6.1), never handed on, besides those a `Connection` names.
const HOP_BY_HOP: [&str; 9] = [
    "connection",
    "keep-alive",
    "proxy-connection",
    "proxy-authenticate",
    "proxy-authorization",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

/// The game process's lists as last read: the world list and the realms' cards, each as it came.
#[derive(Clone, Debug, Default)]
pub struct Lists {
    pub worlds: String,
    pub realm_players: String,
}

/// The lists as last read, and when (ns).
type Read = (i64, Arc<Lists>);

/// An ask's outcome.
#[derive(Debug)]
pub enum Asked {
    Answer(Node),
    /// No answer in time.
    Late,
    /// The game process cannot be asked, or turned the ask down.
    Unreachable,
}

/// The website's own map token of a realm, by its key; none where it cannot be minted.
pub type SiteToken = dyn Fn(&str) -> Option<String> + Send + Sync;

pub struct GameSite {
    origin: String,
    /// The origin the website reads, asks and hands requests on at.
    local: String,
    /// The realms' keys, the settings'.
    realms: Vec<String>,
    /// The realm's map token of the website's, by its key.
    token: Box<SiteToken>,
    nanos: Box<dyn Fn() -> i64 + Send + Sync>,
    read: Mutex<Option<Read>>,
    /// Held by the one caller reading the lists again.
    reading: Mutex<()>,
}

impl GameSite {
    /// `origin` the game process's `http://` or `https://` origin as pages reach it, `local` as the website does,
    /// serving `realms`.
    pub fn new(
        origin: String,
        local: String,
        realms: Vec<String>,
        token: Box<SiteToken>,
        nanos: Box<dyn Fn() -> i64 + Send + Sync>,
    ) -> GameSite {
        GameSite { origin, local, realms, token, nanos, read: Mutex::new(None), reading: Mutex::new(()) }
    }

    /// The origin pages read the game process at.
    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// The lists, read again where they are older than [`FRESH_NANOS`] from the end of their read; each one the game
    /// process did not give the one read before, `[]` and `{}` where none was. One caller reads them at a time: while it
    /// does, the others take the lists read before, or, where none were, wait for its.
    pub fn lists(&self) -> Arc<Lists> {
        let fresh = || {
            let read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
            let now = (self.nanos)();
            match read.as_ref() {
                Some((at, lists)) if now.wrapping_sub(*at) < FRESH_NANOS => Ok(lists.clone()),
                old => Err(old.map(|(_, lists)| lists.clone())),
            }
        };
        let old = match fresh() {
            Ok(lists) => return lists,
            Err(old) => old,
        };
        let _reading = match (self.reading.try_lock(), &old) {
            (Ok(r), _) => r,
            (Err(std::sync::TryLockError::Poisoned(e)), _) => e.into_inner(),
            (Err(std::sync::TryLockError::WouldBlock), Some(old)) => return old.clone(),
            (Err(std::sync::TryLockError::WouldBlock), None) => {
                let r = self.reading.lock().unwrap_or_else(PoisonError::into_inner);
                if let Ok(lists) = fresh() {
                    return lists;
                }
                r
            }
        };
        let old = match fresh() {
            Ok(lists) => return lists,
            Err(read) => read.or(old),
        };
        let kept = |list: fn(&Lists) -> &String, none: &str| {
            old.as_ref().map_or_else(|| none.to_string(), |o| list(o).clone())
        };
        let lists = Arc::new(Lists {
            worlds: self.get("/api/worlds", Node::is_array).unwrap_or_else(|| kept(|l| &l.worlds, "[]")),
            realm_players: self
                .get("/api/realms/players", Node::is_object)
                .unwrap_or_else(|| kept(|l| &l.realm_players, "{}")),
        });
        *self.read.lock().unwrap_or_else(PoisonError::into_inner) = Some(((self.nanos)(), lists.clone()));
        lists
    }

    /// The world list's entries.
    pub fn worlds(&self) -> Vec<Node> {
        Node::parse(&self.lists().worlds).map(|n| n.elements().cloned().collect()).unwrap_or_default()
    }

    /// The world list's entries as values.
    pub fn listing(&self) -> Vec<Value> {
        self.worlds().iter().map(value).collect()
    }

    /// The world list as JSON, as the game process wrote it.
    pub fn worlds_json(&self) -> Value {
        Value::Raw(self.lists().worlds.clone())
    }

    /// The realms' cards as JSON, as the game process wrote them.
    pub fn realm_players_json(&self) -> Value {
        Value::Raw(self.lists().realm_players.clone())
    }

    /// Whether realm `key` has a card now: a frame in its cards' list.
    pub fn has_card(&self, key: &str) -> bool {
        Node::parse(&self.lists().realm_players).is_ok_and(|n| n.path(key).path("frame").is_integral_number())
    }

    /// World `number`'s link URL, as the world list has it.
    pub fn link(&self, number: i32) -> Option<String> {
        self.worlds().into_iter().find(|w| w.path("world").as_int_or(0) == number).and_then(|w| text(w.path("link")))
    }

    /// `msg`, a memory ask (docs/hosted-engine.md §10.1), asked of realm `realm`'s engines, waiting up to `wait`.
    pub fn ask_memory(&self, realm: &str, msg: &Value, wait: Duration) -> Asked {
        if !self.realms.iter().any(|r| r == realm) {
            return Asked::Unreachable;
        }
        let Some(token) = (self.token)(realm) else { return Asked::Unreachable };
        // A realm's key is lowercase letters, digits and `-` (`MapSettings`): a path segment as it is.
        let Ok(uri) = Uri::parse(&format!("{}/api/realms/{realm}/memory", self.local)) else {
            return Asked::Unreachable;
        };
        let request = Request {
            method: "POST",
            uri: &uri,
            headers: vec![
                ("Authorization", format!("Bearer {token}")),
                ("Content-Type", "application/json".to_string()),
            ],
            body: Some(msg.to_json().into_bytes()),
            // The game process answers 504 by itself after its own wait: a second more for the way there and back.
            timeout: wait + Duration::from_secs(1),
        };
        match http_client::send(&request, ANSWER_MOST) {
            Ok(a) if a.status == 200 => match Node::parse(&String::from_utf8_lossy(&a.body)) {
                Ok(n) => Asked::Answer(n),
                Err(_) => Asked::Unreachable,
            },
            Ok(a) if a.status == 504 => Asked::Late,
            Ok(_) => Asked::Unreachable,
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut || e.kind() == std::io::ErrorKind::WouldBlock => {
                Asked::Late
            }
            Err(_) => Asked::Unreachable,
        }
    }

    /// `req`, a request for a path of the game process's, sent on to it, and its answer written to `res` as it comes:
    /// its status, its headers (each replacing the website's of the name) and its body. 502 when no answer came; a
    /// body cut short cuts the website's short too.
    pub fn forward(&self, req: &mut SiteRequest, res: &mut Response) {
        if req.header(FORWARDED).is_some() {
            res.set_status(508);
            return;
        }
        let mut target = format!("{}{}", self.local, req.original_uri());
        if let Some(q) = req.query() {
            target.push('?');
            target.push_str(q);
        }
        let Ok(uri) = Uri::parse(&target) else {
            res.set_status(502);
            return;
        };
        let body = match req.body_within(FORWARD_BODY_MOST) {
            Ok(b) => b.to_vec(),
            Err(Failure::Status { status, .. }) => {
                res.set_status(status);
                return;
            }
            Err(_) => {
                res.set_status(400);
                return;
            }
        };
        let named = connection_names(&req.headers("Connection"));
        let mut headers = Vec::new();
        for name in req.header_names() {
            if dropped(name, &named)
                || ["host", "content-length", "expect"].contains(&name.to_ascii_lowercase().as_str())
            {
                continue;
            }
            for v in req.headers(name) {
                headers.push((name, v.to_string()));
            }
        }
        headers.push((FORWARDED, "1".to_string()));
        let sends_body = !body.is_empty() || !matches!(req.method(), "GET" | "HEAD");
        let method = req.method().to_string();
        let request =
            Request { method: &method, uri: &uri, headers, body: sends_body.then_some(body), timeout: FORWARD_READ };
        let mut to = Forwarded { res, head: false };
        if http_client::stream(&request, &mut to).is_err() {
            if to.head {
                to.res.abort();
            } else {
                to.res.set_status(502);
            }
        }
    }

    /// The list at `path`, where the game process gave one `shaped` says is its: a 200 of anything else (the empty
    /// one its ports give while their routes are still to come) is no read.
    fn get(&self, path: &str, shaped: fn(&Node) -> bool) -> Option<String> {
        let uri = Uri::parse(&format!("{}{path}", self.local)).ok()?;
        let request = Request { method: "GET", uri: &uri, headers: Vec::new(), body: None, timeout: READ };
        let a = http_client::send(&request, ANSWER_MOST).ok()?;
        let text =
            (a.status == 200 && a.body.len() <= ANSWER_MOST).then(|| String::from_utf8_lossy(&a.body).into_owned())?;
        Node::parse(&text).is_ok_and(|n| shaped(&n)).then_some(text)
    }
}

/// The filter that hands a request for a path of the game process's to `game` ([`GameSite::forward`]), every other
/// request to the rest of the chain.
pub fn forwarding(
    game: Arc<GameSite>,
) -> impl Fn(&mut SiteRequest, &mut Response, Chain<'_>) -> Result<(), Thrown> + Send + Sync {
    move |req, res, chain| {
        if game_paths::served(req.original_uri()) {
            game.forward(req, res);
            Ok(())
        } else {
            chain.next(req, res)
        }
    }
}

/// An answer handed on to the website's response as it is read.
struct Forwarded<'a> {
    res: &'a mut Response,
    /// Whether the answer's head came.
    head: bool,
}

impl Taker for Forwarded<'_> {
    fn head(&mut self, head: Head) -> std::io::Result<()> {
        self.head = true;
        self.res.set_status(head.status);
        let named = connection_names(
            &head
                .headers
                .iter()
                .filter(|(n, _)| n.eq_ignore_ascii_case("Connection"))
                .map(|(_, v)| v.as_str())
                .collect::<Vec<_>>(),
        );
        let mut set: Vec<String> = Vec::new();
        for (name, value) in &head.headers {
            if dropped(name, &named) {
                continue;
            }
            let folded = name.to_ascii_lowercase();
            if set.contains(&folded) {
                self.res.add_header(name, value);
            } else {
                self.res.set_header(name, Some(value));
                set.push(folded);
            }
        }
        if !set.iter().any(|n| n == "content-type") {
            self.res.set_content_type(None);
        }
        Ok(())
    }

    fn body(&mut self, data: &[u8]) -> std::io::Result<bool> {
        self.res.write(data);
        self.res.flush();
        Ok(true)
    }
}

/// The header names a `Connection` header's values list, folded.
fn connection_names(values: &[&str]) -> Vec<String> {
    values.iter().flat_map(|v| v.split(',')).map(|t| t.trim().to_ascii_lowercase()).filter(|t| !t.is_empty()).collect()
}

/// Whether header `name` is of one hop alone.
fn dropped(name: &str, named: &[String]) -> bool {
    let folded = name.to_ascii_lowercase();
    HOP_BY_HOP.contains(&folded.as_str()) || named.contains(&folded)
}

/// A string node's text; none for any other node, null among them.
pub fn text(n: &Node) -> Option<String> {
    match n {
        Node::Str(s) => Some(s.clone()),
        _ => None,
    }
}

/// `n` as a value written back as it was read.
pub fn value(n: &Node) -> Value {
    match n {
        Node::Missing | Node::Null => Value::Null,
        Node::Bool(b) => Value::Bool(*b),
        Node::Int(i) => Value::Int(i64::from(*i)),
        Node::Long(l) => Value::Int(*l),
        Node::Big(b) => Value::Raw(b.clone()),
        Node::Double(d) => Value::Double(*d),
        Node::Str(s) => Value::Str(s.clone()),
        Node::Array(a) => Value::Array(a.iter().map(value).collect()),
        Node::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), value(v))).collect()),
    }
}
