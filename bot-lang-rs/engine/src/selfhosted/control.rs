//! The engine's control port (docs/self-hosted-bots.md §4.1): on loopback, each call with its secret as a bearer, a
//! loopback `Host` and no `Origin`, by the launcher's control port's rules (`fastrsc_cli::control`, docs/
//! launcher-tunnel.md §7), one request a connection. The engine records itself in the data folder as the launcher's
//! tunnel does (`fastrsc_cli::running`, `engine.properties`), so the launcher and a second start find it.
//!
//! - `GET /bots`: `{"version", "outdated", "bots": [{character, realm, world, script, running, state, why}], "sync"}`:
//!   the engine's release version (`fastrsc_cli::VERSION`), whether a server refused its protocol (ERROR 2), each bot,
//!   `state` one of `starting`, `running`, `waiting` and `stopped`, and the scripts folder's sync with the account
//!   (`fastrsc_cli::lab::sync`): `{state, conflicts: [{path, copy}], local: [{path, why}]}`, `state` one of `on`,
//!   `off`, `waiting` (for the website) and `signed out`; each conflict's path paused until its copy is deleted, and
//!   each file that stays in the folder alone.
//! - `POST /scripts/copy`, `{entry}`: example `entry` (`examples/<name>.ts`) copied into the scripts folder, where no
//!   file of its name is: `{path}`.
//! - `POST /bots/run`, `{character, realm, world, script}`: runs it, or runs it on with its script compiled afresh.
//! - `POST /bots/stop`, `{character}`: its owner's Stop.
//! - `POST /engine/stop`: the engine lets its bots go and ends.

use super::driver::Engine;
use super::keep::Wanted;
use fastrsc_cli::lab::sync::Shown;
use fastrsc_cli::running::Kind;
use fastrsc_cli::tunnel::http_api::{self, Request, Response};
use fastrsc_cli::tunnel::port::Socket;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};

/// What runs: the engine, its port answering `GET /bots` while it does.
pub const ENGINE: Kind = fastrsc_cli::running::ENGINE;

/// The scripts folder, and its sync as it stands.
pub struct Lab {
    pub folder: PathBuf,
    pub sync: Arc<Mutex<Shown>>,
}

/// The process's scripts folder, once its sync starts.
static LAB: OnceLock<Lab> = OnceLock::new();

/// `lab` the scripts folder the control port answers for; the first given is kept.
pub fn keep_lab(lab: Lab) {
    let _ = LAB.set(lab);
}

/// The control port's calls answered, each on a task of its own, until the listener fails.
pub async fn serve(listener: TcpListener, engine: Arc<Engine>, secret: String) {
    let secret = Arc::new(secret);
    while let Ok((s, _)) = listener.accept().await {
        let (e, secret) = (engine.clone(), secret.clone());
        tokio::spawn(async move { answer_on(s, &e, &secret).await });
    }
}

async fn answer_on(mut s: TcpStream, e: &Arc<Engine>, secret: &str) {
    let r = {
        let mut src = Socket::new(Vec::new(), &mut s);
        match http_api::read(&mut src).await {
            Ok(Some(q)) => answer(e, secret, &q),
            Ok(None) => resp(400, http_api::error("bad_request", "not an HTTP request")),
            Err(http_api::ReadError::TooLarge(m)) => resp(413, http_api::error("too_large", &m)),
            Err(http_api::ReadError::Io) => return,
        }
    };
    let _ = s.write_all(&http_api::bytes(&r)).await;
    let _ = s.flush().await;
}

fn resp(status: u16, json: String) -> Response {
    Response { status, json, world: None }
}

/// The sync as `GET /bots` gives it; null before it starts.
fn sync_shown() -> Value {
    let Some(lab) = LAB.get() else { return Value::Null };
    let s = lab.sync.lock().unwrap_or_else(|e| e.into_inner()).clone();
    json!({
        "state": s.state,
        "conflicts": s.status.conflicts.iter().map(|(path, copy)| json!({"path": path, "copy": copy})).collect::<Vec<_>>(),
        "local": s.status.local.iter().map(|(path, why)| json!({"path": path, "why": why})).collect::<Vec<_>>(),
    })
}

/// The answer to `q`.
pub fn answer(e: &Engine, secret: &str, q: &Request) -> Response {
    let header = |n: &str| q.headers.iter().find(|h| h.0 == n).map(|h| h.1.as_str());
    if header("origin").is_some() {
        return resp(403, http_api::error("origin", "a request from a web page is refused"));
    }
    if !header("host").is_some_and(http_api::loopback_host) {
        return resp(421, http_api::error("host", "Host must be 127.0.0.1, [::1] or localhost, with a port"));
    }
    let offered = header("authorization").and_then(|a| a.strip_prefix("Bearer ")).unwrap_or("");
    if !fastrsc_cli::token::equal(Some(offered), Some(secret)) {
        return resp(401, http_api::error("token", "the control port's secret is wanted"));
    }
    let method = |m: &str| q.method == m;
    let body = || serde_json::from_slice::<Value>(&q.body).ok().filter(Value::is_object);
    let done = |r: Result<(), String>| match r {
        Ok(()) => resp(200, "{}".into()),
        Err(why) => resp(400, http_api::error("refused", &why)),
    };
    match q.target.as_str() {
        "/bots" if method("GET") => {
            let bots: Vec<Value> = e
                .list()
                .into_iter()
                .map(|(w, s)| {
                    json!({
                        "character": w.character, "realm": w.realm, "world": w.world, "script": w.script,
                        "running": w.running, "state": s.state, "why": s.why,
                    })
                })
                .collect();
            let about = json!({
                "version": fastrsc_cli::VERSION, "outdated": e.outdated(), "bots": bots, "sync": sync_shown(),
            });
            resp(200, about.to_string())
        }
        "/bots/run" if method("POST") => {
            let Some(b) = body() else { return resp(400, http_api::error("bad_request", "a JSON object is wanted")) };
            let s = |k: &str| b.get(k).and_then(Value::as_str).map(str::to_owned);
            let world = b.get("world").and_then(Value::as_u64).filter(|w| *w > 0 && *w <= u64::from(u16::MAX));
            match (s("character"), s("realm"), world, s("script")) {
                (Some(character), Some(realm), Some(world), Some(script)) => {
                    done(e.run(Wanted { character, realm, world: world as u16, script, running: true }))
                }
                _ => resp(400, http_api::error("bad_request", "character, realm, world and script are wanted")),
            }
        }
        "/bots/stop" if method("POST") => {
            match body().as_ref().and_then(|b| b.get("character")).and_then(Value::as_str) {
                Some(c) => done(e.stop(c)),
                None => resp(400, http_api::error("bad_request", "a character is wanted")),
            }
        }
        "/scripts/copy" if method("POST") => {
            match (body().as_ref().and_then(|b| b.get("entry")).and_then(Value::as_str), LAB.get()) {
                (Some(entry), Some(lab)) => match fastrsc_cli::lab::copy_example(&lab.folder, entry) {
                    Ok(path) => resp(200, json!({ "path": path }).to_string()),
                    Err(why) => resp(400, http_api::error("refused", &why)),
                },
                (None, _) => resp(400, http_api::error("bad_request", "an entry is wanted")),
                (_, None) => resp(503, http_api::error("starting", "the scripts folder is not yet kept")),
            }
        }
        "/engine/stop" if method("POST") => {
            fastrsc_cli::signals::stop_now(0);
            resp(200, "{}".into())
        }
        "/bots" | "/bots/run" | "/bots/stop" | "/scripts/copy" | "/engine/stop" => {
            resp(405, http_api::error("method", "not a method of this route"))
        }
        _ => resp(404, http_api::error("not_found", "no such route")),
    }
}
