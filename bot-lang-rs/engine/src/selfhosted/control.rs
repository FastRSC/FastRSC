//! The engine's control API (docs/self-hosted-bots.md §4.1), on its port beside the local page (`page`, whose access
//! rules it is under: each call with the port's secret). The engine records itself in the data folder as the launcher's
//! tunnel does (`fastrsc_cli::running`, `engine.properties`), so the launcher and a second start find it.
//!
//! - `GET /bots`: `{"version", "outdated", "bots": [{character, realm, world, script, running, state, why, status}],
//!   "sync"}`: the engine's release version (`fastrsc_cli::VERSION`), whether a server refused its protocol (ERROR 2),
//!   each bot, `state` one of `starting`, `running`, `waiting` and `stopped`, `status` its script's last status as the
//!   website keeps a bot's (`Hub::last_status`: `{"md", "lines": [{"parts", "v"} | {"text"}]}`), null for none, and the
//!   scripts folder's sync with the account (`fastrsc_cli::lab::sync`): `{state, conflicts: [{path, copy}], local:
//!   [{path, why}]}`, `state` one of `on`, `off`, `waiting` (for the website) and `signed out`; each conflict's path
//!   paused until its copy is deleted, and each file that stays in the folder alone.
//! - `POST /scripts/copy`, `{entry}`: example `entry` (`examples/<name>.ts`) copied into the scripts folder, where no
//!   file of its name is: `{path}`.
//! - `POST /bots/run`, `{character, realm, world, script}`: runs it, or runs it on with its script compiled afresh.
//! - `POST /bots/stop`, `{character}`: its owner's Stop.
//! - `POST /engine/stop`: each bot logs out, wanted running still, and the engine ends.

use super::driver::Engine;
use super::keep::Wanted;
use fastrsc_cli::lab::sync::Shown;
use fastrsc_cli::running::Kind;
use fastrsc_cli::tunnel::http_api::{self, Request, Response};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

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

/// The answer to `q`, a call already let in.
pub fn route(e: &Engine, q: &Request) -> Response {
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
                        "status": e.hub().last_status(&w.character),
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
