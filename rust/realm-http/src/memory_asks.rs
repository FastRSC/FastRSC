//! `POST /api/realms/{realm}/memory`: the website's ask of a user's kept memory (docs/hosted-engine.md §10.1), the
//! website's own map token (`site`) of the realm its bearer (`Authorization: Bearer <token>`), its body the ask as the
//! map link's `{"op": "memory", …}` MSG carries it. Answered 200 with the `memory` event's data, as the realm's hosted
//! engines give it; 401 for no token of the website's; 400 for a body that is no such ask; 503 where the realm has no
//! engine here; 504 after [`ANSWER_MS`] without an answer. The website checks the user, their store and their limits
//! before it asks (`MemoryEndpoints`). A deliberate deviation (design §2, D-hosted-engine).

use std::sync::{Arc, mpsc};
use std::time::Duration;

use fastrsc_http::{Body, Entity, Failure, Reply, Request, Site, bind};

use crate::live::Live;

/// How long an ask waits for its answer: past the engines' own wait (`HostedMemoryAsks.WAIT_MS`), which answers it.
pub const ANSWER_MS: u64 = 5_000;
pub const PATH: &str = "/api/realms/{realm}/memory";

pub fn routes(live: Arc<dyn Live>, site: &mut Site) -> Result<(), String> {
    site.route(&["POST"], &[PATH], move |req, _| ask(live.as_ref(), req))
}

fn status(code: u16) -> Reply {
    Reply::Entity(Entity::new(code).header("Cache-Control", "no-store"))
}

fn ask(live: &dyn Live, req: &mut Request) -> Result<Reply, Failure> {
    let realm = req.var("realm").unwrap_or_default().to_string();
    let token = req.header("Authorization").and_then(|h| h.strip_prefix("Bearer ")).map(str::to_string);
    if !token.is_some_and(|t| live.website(&realm, &t)) {
        return Ok(status(401));
    }
    let msg = bind::json_node(req)?;
    if !msg.is_object() || msg.path("op").as_string_or("") != "memory" {
        return Ok(status(400));
    }
    let (tx, rx) = mpsc::sync_channel(1);
    if !live.memory(
        &realm,
        &msg,
        Box::new(move |answer| {
            let _ = tx.send(answer);
        }),
    ) {
        return Ok(status(503));
    }
    match rx.recv_timeout(Duration::from_millis(ANSWER_MS)) {
        Ok(answer) => Ok(Reply::Entity(Entity::new(200).header("Cache-Control", "no-store").body(Body::Json(answer)))),
        Err(_) => Ok(status(504)),
    }
}
