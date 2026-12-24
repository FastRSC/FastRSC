//! `fastrsc.backbone.embed.EmbeddedDeployment`: the deployment contract a lockstep host drives (record/replay
//! §10.11): several worlds of one deployment booted in this process on one database and one stepped bus, each world
//! on a [`WorldThread`] of its own. Nothing moves on the bus until the host calls [`EmbeddedDeployment::exchange`]; no
//! heartbeat runs, and an instance stays up for a day, so no world is reaped while the host holds them.
//!
//! The spec, a flat map: `database.url`, `database.user`, `database.password` (optional), `database.pool`; `bus`
//! (`memory` or `postgres`); `realms` and `worlds` (comma lists); per world `world.<n>.name`, `.realm`, `.conf`
//! (absolute, or under the data root), `.store_lanes`, `.lazy_autosaves` (true by default, as a deployment's), and
//! each override as `world.<n>.override.<key>`. Every world boots with `test_capability` and `lockstep` on, in number
//! order.

use fastrsc_backbone::bus::memory_bus::MemoryBus;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::bus::{Bus, Endpoint, Mode};
use fastrsc_backbone::database::{Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::deployment_host::DeploymentHost;
use fastrsc_backbone::posted_tap::PostedTap;
use fastrsc_backbone::world_node::Node;
use fastrsc_server::countdown;
use fastrsc_server::host::server_log::ServerLog;
use fastrsc_server::host::world_thread::{Boot, WorldThread};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const UP_FOR: Duration = Duration::from_secs(86_400);

struct World {
    number: i32,
    node: Node,
    host: Arc<Mutex<DeploymentHost>>,
    server: WorldThread,
    tap: Arc<PostedTap>,
}

pub struct EmbeddedDeployment {
    deployment: Deployment,
    worlds: Vec<World>,
}

fn required<'a>(spec: &'a BTreeMap<String, String>, key: &str) -> Result<&'a str, String> {
    match spec.get(key).map(|v| v.trim()) {
        Some(v) if !v.is_empty() => Ok(v),
        _ => Err(format!("the deployment spec needs {key}")),
    }
}

fn list(v: &str) -> Vec<String> {
    v.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

fn int(v: &str) -> Result<i32, String> {
    v.trim().parse().map_err(|_| format!("For input string: \"{v}\""))
}

impl EmbeddedDeployment {
    /// Every world at `root`, upstream's working directory, its logs at `logs`.
    pub fn start(root: &Path, logs: &Path, spec: &BTreeMap<String, String>) -> Result<EmbeddedDeployment, String> {
        let pool = int(spec.get("database.pool").map_or("8", String::as_str))?;
        let config = Config::of_url(
            required(spec, "database.url")?,
            required(spec, "database.user")?,
            spec.get("database.password").map(String::as_str),
            "fastrsc-lockstep",
        )
        .map_err(|e| e.to_string())?
        .with_pool(pool.max(0) as usize);
        let db = Database::open(config).map_err(|e| e.to_string())?;
        let kind = spec.get("bus").map_or("memory", String::as_str);
        let bus: Arc<dyn Bus> = match kind {
            "memory" => Arc::new(MemoryBus::new(Mode::Stepped)),
            "postgres" => Arc::new(PgBus::new(db.clone(), Mode::Stepped, Duration::from_millis(200))),
            _ => {
                db.close();
                return Err(format!("bus is memory or postgres, not {kind}"));
            }
        };
        let deployment = Deployment::new(db, bus, UP_FOR, UP_FOR);
        let taps: Arc<Mutex<HashMap<i32, Arc<PostedTap>>>> = Arc::default();
        let kept = taps.clone();
        deployment.wrap_endpoints(Arc::new(move |e: Arc<dyn Endpoint>| {
            let t = Arc::new(PostedTap::new(e.clone()));
            kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(e.world(), t.clone());
            t as Arc<dyn Endpoint>
        }));
        let mut out = EmbeddedDeployment { deployment, worlds: Vec::new() };
        let booted = (|| {
            for realm in list(spec.get("realms").map_or("", String::as_str)) {
                out.deployment.define_realm(&realm).map_err(|e| e.to_string())?;
            }
            let mut numbers = list(required(spec, "worlds")?).iter().map(|n| int(n)).collect::<Result<Vec<_>, _>>()?;
            numbers.sort_unstable();
            for n in numbers {
                let at = format!("world.{n}.");
                let prefix = format!("{at}override.");
                let mut overrides: BTreeMap<String, String> = spec
                    .iter()
                    .filter_map(|(k, v)| k.strip_prefix(&prefix).map(|k| (k.to_string(), v.clone())))
                    .collect();
                overrides.insert("test_capability".to_string(), "true".to_string());
                overrides.insert("lockstep".to_string(), "true".to_string());
                let name = required(spec, &format!("{at}name"))?.to_string();
                let node = out
                    .deployment
                    .register(n, &name, required(spec, &format!("{at}realm"))?, false)
                    .map_err(|e| e.to_string())?;
                let lanes = int(spec.get(&format!("{at}store_lanes")).map_or("4", String::as_str))?;
                let lazy =
                    spec.get(&format!("{at}lazy_autosaves")).is_none_or(|v| v.trim().eq_ignore_ascii_case("true"));
                let host = Arc::new(Mutex::new(DeploymentHost::new(node.clone(), lanes.max(1) as usize, lazy)));
                let server = match boot(root, logs, required(spec, &format!("{at}conf"))?, &name, overrides, &host) {
                    Ok(s) => s,
                    Err(e) => {
                        node.close();
                        return Err(e);
                    }
                };
                let tap = taps
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get(&n)
                    .cloned()
                    .ok_or_else(|| format!("world {n}'s endpoint was not tapped"))?;
                out.worlds.push(World { number: n, node, host, server, tap });
            }
            Ok::<_, String>(())
        })();
        if let Err(e) = booted {
            out.close();
            return Err(e);
        }
        Ok(out)
    }

    /// The worlds' numbers, in the order every step takes them.
    pub fn worlds(&self) -> Vec<i32> {
        self.worlds.iter().map(|w| w.number).collect()
    }

    /// World `number`, under the server contract.
    pub fn world(&self, number: i32) -> Result<&WorldThread, String> {
        self.worlds.iter().find(|w| w.number == number).map(|w| &w.server).ok_or_else(|| format!("no world {number}"))
    }

    /// The bus's step, between every world's tick and the next tick of any (design §8, Timing): each world in number
    /// order sends what changed in its players and writes everything it posted, then each world in number order
    /// reads what is on the bus for it, to apply at its next tick boundary. Returns, per world in number order, what
    /// it posted since the last exchange ([`PostedTap::take`]'s encoding).
    pub fn exchange(&self) -> Result<Vec<Vec<u8>>, String> {
        let mut posted = Vec::with_capacity(self.worlds.len());
        for w in &self.worlds {
            w.server.call(|server| server.backbone_flush().map_err(|e| e.to_string()))?;
            posted.push(w.tap.take());
        }
        for w in &self.worlds {
            w.server.call(|server| server.backbone_catch_up().map_err(|e| e.to_string()))?;
        }
        Ok(posted)
    }

    /// The deployment's rows, JSON by table name (`EmbeddedDeployment.rows`).
    pub fn rows(&self) -> Result<String, String> {
        fastrsc_backbone::rows::digest(self.deployment.db()).map_err(|e| e.to_string())
    }

    /// Every world stopped, last first: its final saves, then its instance down; then the bus and the database.
    pub fn close(&mut self) {
        for w in self.worlds.drain(..).rev() {
            w.server.close();
            w.host.lock().unwrap_or_else(std::sync::PoisonError::into_inner).close();
            w.node.close();
        }
        self.deployment.close();
    }
}

fn boot(
    root: &Path,
    logs: &Path,
    conf: &str,
    name: &str,
    overrides: BTreeMap<String, String>,
    host: &Arc<Mutex<DeploymentHost>>,
) -> Result<WorldThread, String> {
    let log = ServerLog::open(logs, name).map_err(|e| format!("the log in {}: {e}", logs.display()))?;
    let world = WorldThread::start(Boot {
        data_root: PathBuf::from(root),
        conf: conf.to_string(),
        overrides,
        log: Arc::new(log),
        process: Arc::new(countdown::Process::default()),
        exit: None,
        zone: None,
        content: Some(crate::content::installer()),
        engines: None,
        engine_hub: None,
        hosted_owners: None,
        bot_host: None,
    })?;
    let host = host.clone();
    let data_root = PathBuf::from(root);
    // No heartbeat runs, and no upkeep reads the clock.
    let wall: Arc<dyn Fn() -> i64 + Send + Sync> = Arc::new(|| 0);
    if let Err(e) = world.call(move |server| {
        host.lock().unwrap_or_else(std::sync::PoisonError::into_inner).attach(server, &data_root, wall)
    }) {
        world.close();
        return Err(e);
    }
    Ok(world)
}
