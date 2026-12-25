//! `StreamHandler`: the map's stream socket. A viewer is seeded when it connects, then sends ops as `{"op": …}`:
//! `watch` (the bot it follows and the bots it lists, for their detail), and `sub`, `unsub` and `refresh` for the
//! [`TopicHub`]'s topics; any other op goes to the application's [`StreamOps`]. The handshake gives whether the viewer
//! is logged in and its address; an address gets a few anonymous sockets at once.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use fastrsc_map::json::{Node, NodeError};

use crate::live::detail_fanout::{MAX_LISTED, MAX_WATCHED};
use crate::live::{DetailFanout, LiveSeeder, StreamOps};
use crate::log::{self, Level, Logger};
use crate::stream::stream_client::give_close_frames_time;
use fastrsc_http::websocket::WsSession;

use crate::stream::{CloseStatus, Session, StreamClient, StreamRegistry, TomcatSession, TopicHub};

static LOG: LazyLock<Logger> = LazyLock::new(|| log::logger("openrsc.livemap.live.StreamHandler"));

/// The handshake attribute of whether the viewer is logged in.
pub const AUTHED_ATTR: &str = "livemap.ws.authed";
/// The handshake attribute of the viewer's address.
pub const PEER_ATTR: &str = "livemap.ws.peer";

const MAX_ANONYMOUS_PER_PEER: usize = 8;

fn too_many() -> CloseStatus {
    CloseStatus::POLICY_VIOLATION.with_reason("too many connections")
}

struct Conn {
    client: Arc<StreamClient>,
    watch_bot: Mutex<Option<String>>,
}

pub struct StreamHandler {
    registry: Arc<StreamRegistry>,
    seeder: Arc<LiveSeeder>,
    topics: Arc<TopicHub>,
    detail: Arc<DetailFanout>,
    ops: Option<Arc<dyn StreamOps>>,
    conns: Mutex<HashMap<String, Arc<Conn>>>,
}

impl StreamHandler {
    pub fn new(
        registry: Arc<StreamRegistry>,
        seeder: Arc<LiveSeeder>,
        topics: Arc<TopicHub>,
        detail: Arc<DetailFanout>,
        ops: Option<Arc<dyn StreamOps>>,
    ) -> StreamHandler {
        StreamHandler { registry, seeder, topics, detail, ops, conns: Mutex::new(HashMap::new()) }
    }

    /// `afterConnectionEstablished`, with the handshake's attributes: `authed` and `peer`.
    pub fn after_connection_established(&self, session: Arc<dyn Session>, authed: bool, peer: &str) {
        let id = session.id();
        if !authed && self.anonymous_from(peer) >= MAX_ANONYMOUS_PER_PEER {
            LOG(
                Level::Info,
                &format!("map ws REFUSED {id}: {MAX_ANONYMOUS_PER_PEER} anonymous connections from {peer}"),
                None,
            );
            give_close_frames_time(&*session);
            let _ = session.close(&too_many());
            return;
        }
        let client = StreamClient::new(session, authed, peer);
        self.conns
            .lock()
            .unwrap()
            .insert(id.clone(), Arc::new(Conn { client: Arc::clone(&client), watch_bot: Mutex::new(None) }));
        self.registry.register(&client);
        self.seeder.seed(&client, authed);
        LOG(Level::Info, &format!("map ws OPEN {id} ({})", if authed { "authed" } else { "anonymous" }), None);
    }

    fn anonymous_from(&self, peer: &str) -> usize {
        self.conns.lock().unwrap().values().filter(|c| !c.client.authed() && c.client.peer() == peer).count()
    }

    /// `handleTextMessage`.
    pub fn handle_text_message(&self, session_id: &str, payload: &str) {
        let conn = self.conns.lock().unwrap().get(session_id).cloned();
        let Some(conn) = conn else { return };
        if let Err(e) = self.handle(session_id, &conn, payload) {
            LOG(Level::Debug, &format!("map ws {session_id}: bad message: {e}"), None);
        }
    }

    fn handle(&self, session_id: &str, conn: &Conn, payload: &str) -> Result<(), String> {
        let msg = Node::parse(payload).map_err(|e| format!("{e:?}"))?;
        let op = msg.path("op").as_string_or("");
        let thrown = |e: NodeError| format!("tools.jackson.databind.exc.JsonNodeException: {}", e.0);
        match op.as_str() {
            "watch" => {
                let bot =
                    if msg.has_non_null("bot") { Some(msg.path("bot").as_string().map_err(thrown)?) } else { None };
                let previous = std::mem::replace(&mut *conn.watch_bot.lock().unwrap(), bot.clone());
                if let Some(app) = &self.ops {
                    app.watching(&conn.client, previous.as_deref(), bot.as_deref());
                }
                let mut watched: Vec<String> = Vec::new();
                if let Some(b) = bot {
                    watched.push(b);
                }
                for n in names(msg.path("bots"), MAX_WATCHED) {
                    if !watched.contains(&n) {
                        watched.push(n);
                    }
                }
                self.detail.interest(&conn.client, &watched, &names(msg.path("lines"), MAX_LISTED));
            }
            "sub" => {
                let id = msg.path("id").as_int().map_err(thrown)?;
                let topic = msg.path("topic").as_string_or("");
                self.topics.subscribe(&conn.client, id, &topic, &args(msg.path("args")).map_err(thrown)?);
            }
            "unsub" => self.topics.unsubscribe(&conn.client, msg.path("id").as_int().map_err(thrown)?),
            "refresh" => self.topics.refresh(&conn.client, msg.path("id").as_int().map_err(thrown)?),
            _ => {
                let handled = match &self.ops {
                    Some(app) => app.handle(&conn.client, &op, &msg)?,
                    None => false,
                };
                if !handled {
                    LOG(Level::Debug, &format!("map ws {session_id}: unknown op '{op}'"), None);
                }
            }
        }
        Ok(())
    }

    /// `afterConnectionClosed`.
    pub fn after_connection_closed(&self, session_id: &str, status: &CloseStatus) {
        let conn = self.conns.lock().unwrap().remove(session_id);
        if let Some(conn) = conn {
            conn.client.close();
            LOG(Level::Info, &format!("map ws CLOSED {session_id} ({})", status.code), None);
            if let Some(app) = &self.ops {
                app.closed(&conn.client, conn.watch_bot.lock().unwrap().as_deref());
            }
            self.detail.forget(&conn.client);
            self.topics.forget(&conn.client);
            self.registry.forget(&conn.client);
        }
    }
}

/// The strings of `node`'s elements, distinct, in order, up to `cap`.
fn names(node: &Node, cap: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in node.elements() {
        if out.len() >= cap {
            break;
        }
        if let Node::Str(s) = n
            && !out.contains(s)
        {
            out.push(s.clone());
        }
    }
    out
}

/// The scalar properties of `node`, but nulls, as text, in a `HashMap`.
fn args(node: &Node) -> Result<fastrsc_java::map::HashMap<String, String>, NodeError> {
    let mut out = fastrsc_java::map::HashMap::new();
    for (k, v) in node.properties() {
        if !matches!(v, Node::Array(_) | Node::Object(_) | Node::Missing | Node::Null) {
            out.put(k.clone(), v.as_string()?);
        }
    }
    Ok(out)
}

/// The handler as the HTTP layer's WebSocket endpoint calls it, the handshake's attributes read as the Java reads
/// them: `authed` when it is `true`, the peer as `String.valueOf` writes it.
impl fastrsc_http::websocket::WebSocketHandler for StreamHandler {
    fn after_connection_established(&self, session: &Arc<WsSession>) -> Result<(), String> {
        let authed = session.attribute::<bool>(AUTHED_ATTR) == Some(&true);
        let peer = session.attribute::<String>(PEER_ATTR).cloned().unwrap_or_else(|| "null".into());
        StreamHandler::after_connection_established(self, Arc::new(TomcatSession(Arc::clone(session))), authed, &peer);
        Ok(())
    }

    fn handle_text_message(&self, session: &Arc<WsSession>, payload: &str) -> Result<(), String> {
        StreamHandler::handle_text_message(self, session.id(), payload);
        Ok(())
    }

    fn after_connection_closed(&self, session: &Arc<WsSession>, status: &CloseStatus) {
        StreamHandler::after_connection_closed(self, session.id(), status);
    }
}
