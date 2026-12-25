//! `MemoryEndpoints`: the signed-in user's kept memory (docs/hosted-engine.md §10.1): their stores in a realm as the
//! rows hold them, and each read and edited by the realm's game process, which the website asks over HTTP
//! ([`GameSite::ask_memory`]). Reads are held to [`READS`] a minute a user and edits to [`EDITS`], past which 429
//! `rate_limited`; an edit under View as is refused. A deliberate deviation (design §2, D-hosted-engine).

use std::sync::Arc;
use std::time::Duration;

use fastrsc_admin::accounts::{MapPolicy, MapSession};
use fastrsc_admin::hosted_bots::Store;
use fastrsc_admin::hosted_refused::{self, HostedRefused};
use fastrsc_map::json::{Node, Value};

use crate::backend::Backend;
use crate::hosted_endpoints::PerUser;
use crate::http::{Failure, Reply, Request, Site, bind, date};
use crate::logger::Logger;
use crate::map::game_site::{Asked, GameSite};
use crate::map::staff_auth::StaffAuth;
use crate::records::opt_int;
use crate::site_endpoints::{self, not_view_as, ok};
use crate::staff_errors::{self, Error};

/// A user's reads of a store a minute.
pub const READS: i32 = 120;
/// A user's edits a minute.
pub const EDITS: i32 = 30;
/// How long the JVM has to answer.
pub const ANSWER_MS: u64 = 5_000;
/// The most edits one request makes, and the most bytes of their JSON.
pub const EDITS_MOST: usize = 256;
pub const EDIT_BYTES: usize = 60_000;
/// bot-lang's `MAX_MEMORY`, `MAX_SHARED` and `MAX_SHARED_VALUE` (api.rs).
pub const MEMORY_MOST: i32 = 64 << 10;
pub const SHARED_MOST: i32 = 64 << 10;
pub const VALUE_MOST: i32 = 16 << 10;

pub struct MemoryEndpoints {
    backend: Arc<Backend>,
    auth: Arc<StaffAuth>,
    policy: MapPolicy,
    worlds: Arc<GameSite>,
    reads: PerUser,
    edits: PerUser,
    /// `StaffErrors`' log.
    errors_log: Logger,
}

impl MemoryEndpoints {
    pub fn new(
        backend: Arc<Backend>,
        auth: Arc<StaffAuth>,
        policy: MapPolicy,
        worlds: Arc<GameSite>,
        errors_log: Logger,
    ) -> MemoryEndpoints {
        MemoryEndpoints {
            backend,
            auth,
            policy,
            worlds,
            reads: PerUser::new(READS),
            edits: PerUser::new(EDITS),
            errors_log,
        }
    }

    /// The routes, in the class's order.
    pub fn routes(self: &Arc<Self>, site: &mut Site) -> Result<(), String> {
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/me/memory/{realm}"], move |req, _| me.stores(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/me/memory/{realm}/read"], move |req, _| me.read(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/me/memory/{realm}/edit"], move |req, _| me.edit(req))
    }

    fn fail(&self, e: Error) -> Failure {
        staff_errors::answer(&e, date::now_ms(), &self.errors_log)
    }

    /// The user's stores in `realm`: `{"stores": [{"kind", "world"?, "character"?, "bytes", "savedMs"}],
    /// "memoryMost", "sharedMost", "valueMost"}`, as `HostedBots#memory` lists them, and the caps.
    fn stores(&self, request: &mut Request) -> Result<Reply, Failure> {
        let realm = request.var("realm").unwrap_or_default().to_string();
        (|| {
            let s = self.session(request)?;
            let stores = self.backend.call(|op| op.accounts().hosted().memory(s.user_id, &realm))?;
            Ok(ok(Value::object(vec![
                ("stores", Value::Array(stores.iter().map(store).collect())),
                ("memoryMost", Value::Int(MEMORY_MOST.into())),
                ("sharedMost", Value::Int(SHARED_MOST.into())),
                ("valueMost", Value::Int(VALUE_MOST.into())),
            ])))
        })()
        .map_err(|e| self.fail(e))
    }

    /// A store read: `{"store": {"kind", "world"?, "character"?}}`; answers `{"version", "live", "kept", "cap",
    /// "tree"}`.
    fn read(&self, request: &mut Request) -> Result<Reply, Failure> {
        let realm = request.var("realm").unwrap_or_default().to_string();
        let body = bind::json_node(request)?;
        (|| {
            let s = self.session(request)?;
            self.reads.take(s.user_id)?;
            let a = self.ask(s.user_id, &realm, body.path("store"), None)?;
            Ok(ok(answer(&a)?))
        })()
        .map_err(|e| self.fail(e))
    }

    /// A store edited: `{"store", "edits"}`, the edits as docs/hosted-engine.md §10.1 has them, made to the store as
    /// it is when its owner takes them; answers the store after as [`read`](Self::read) does. 422 `refused`; 503
    /// `unavailable`; 504 for no answer.
    fn edit(&self, request: &mut Request) -> Result<Reply, Failure> {
        let realm = request.var("realm").unwrap_or_default().to_string();
        let body = bind::json_node(request)?;
        (|| {
            let s = not_view_as(self.session(request)?)?;
            let list = body.path("edits");
            if !list.is_array() || list.size() == 0 || list.size() > EDITS_MOST {
                return Err(HostedRefused::of(
                    400,
                    hosted_refused::RULES,
                    format!("edits is a list of 1 to {EDITS_MOST} edits"),
                )
                .into());
            }
            let edits = list.to_json();
            if edits.len() > EDIT_BYTES {
                return Err(HostedRefused::of(
                    413,
                    hosted_refused::TOO_BIG,
                    format!("edits of at most {EDIT_BYTES} bytes at once"),
                )
                .into());
            }
            self.edits.take(s.user_id)?;
            let a = self.ask(s.user_id, &realm, body.path("store"), Some(edits))?;
            Ok(ok(answer(&a)?))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The JVM's answer to an ask of the store `store` of the user, an edit's where `edits` (their JSON) is given.
    fn ask(&self, user: i64, realm: &str, store: &Node, edits: Option<String>) -> Result<Node, Error> {
        let kind = store.path("kind").as_string_or("");
        let mut msg: Vec<(String, Value)> = vec![
            ("op".to_string(), Value::str("memory")),
            ("user".to_string(), Value::Int(user)),
            ("store".to_string(), Value::str(kind.as_str())),
        ];
        let mut world = 0;
        match kind.as_str() {
            "user" => {}
            "world" => {
                world = store.path("world").as_int_or(0);
                let w = world;
                if w <= 0 || !self.backend.call(|op| op.accounts().hosted().world_of(realm, w))? {
                    return Err(
                        HostedRefused::of(404, hosted_refused::NOT_FOUND, format!("no world {w} in {realm}")).into()
                    );
                }
            }
            "bot" => {
                let name = store.path("character").as_string_or("");
                let id = self.backend.call(|op| op.accounts().hosted().character_id(user, realm, &name))?;
                msg.push(("characterId".to_string(), Value::Int(id)));
                msg.push(("character".to_string(), Value::str(name)));
            }
            _ => {
                return Err(HostedRefused::of(
                    400,
                    hosted_refused::RULES,
                    "a store is {\"kind\": \"user\" | \"world\" | \"bot\"}",
                )
                .into());
            }
        }
        msg.push(("world".to_string(), Value::Int(world.into())));
        if let Some(edits) = edits {
            msg.push(("edits".to_string(), Value::Raw(edits)));
        }
        msg.push(("id".to_string(), Value::Int(1)));
        match self.worlds.ask_memory(realm, &Value::Object(msg), Duration::from_millis(ANSWER_MS)) {
            Asked::Answer(a) => Ok(a),
            Asked::Late => Err(HostedRefused::of(504, "timeout", format!("no answer from {realm}: try again")).into()),
            Asked::Unreachable => Err(unavailable().into()),
        }
    }

    fn session(&self, request: &Request) -> Result<MapSession, Error> {
        site_endpoints::session(&self.backend, &self.auth, &self.policy, request)
    }
}

fn store(st: &Store) -> Value {
    let mut o = vec![("kind", Value::str(st.kind.as_str()))];
    if let Some(w) = st.world {
        o.push(("world", Value::Int(w.into())));
    }
    if let Some(c) = &st.character {
        o.push(("character", Value::str(c.as_str())));
    }
    o.push(("bytes", Value::Int(st.bytes)));
    o.push(("savedMs", opt_int(st.saved_ms)));
    Value::object(o)
}

fn unavailable() -> HostedRefused {
    HostedRefused::of(503, "unavailable", "memory cannot be reached now: try again shortly")
}

/// The store of an answer, `done`; else refused as its outcome says.
fn answer(a: &Node) -> Result<Value, Error> {
    let outcome = a.path("outcome").as_string_or("");
    let why = a.path("why").as_string_or("");
    let or = |d: &str| if why.is_empty() { d.to_string() } else { why.clone() };
    Err(match outcome.as_str() {
        "done" => return Ok(shown(a)),
        "refused" => HostedRefused::of(422, "refused", or("refused")),
        "unreadable" => HostedRefused::of(422, "unreadable", or("it cannot be read")),
        _ => unavailable(),
    }
    .into())
}

/// What a page is shown of a store: its version, whether a running bot holds it, what it takes, its cap and its
/// tree, a tree it lacks written null (Jackson writes a `MissingNode` so).
fn shown(a: &Node) -> Value {
    let tree = a.path("tree");
    Value::object(vec![
        ("version", Value::str(a.path("version").as_string_or(""))),
        ("live", Value::Bool(a.path("live").as_boolean_or(false))),
        ("kept", Value::Int(a.path("kept").as_long_or(0))),
        ("cap", Value::Int(a.path("cap").as_long_or(0))),
        ("tree", if matches!(tree, Node::Missing) { Value::Null } else { Value::Raw(tree.to_json()) }),
    ])
}
