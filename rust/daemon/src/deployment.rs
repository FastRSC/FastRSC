//! `fastrsc.backbone.Main` and `Worlds`: the worlds of one process of a deployment, live, on the deployment's
//! Postgres.
//!
//! ```text
//! fastrsc-deployment <deployment.properties>
//! ```
//!
//! [`DeploymentConfig`] reads the file. Every world it lists is checked before any boots (`live_check`: no test
//! capability, no `not_built=stop`), and each data root against its manifest; a config that fails exits 2, as a usage
//! error does. A world on its own, on a Postgres database it names, is `fastrsc-server`'s.
//!
//! Each world is registered as a new instance of its number, its heartbeat started, booted on the deployment's store
//! and backbone, ticking. A world that finds itself fenced stops on its own without saving anyone; a stop stops the
//! rest, each with its final saves and then its instance marked down, which frees its sessions.
//!
//! What runs beside the worlds in their process ([`Beside`], [`main_with`]) starts once they are up, on their hosted
//! engine hubs, and stops before they do: the hosted engine, which the deployment's own binary brings.

use fastrsc_backbone::bus::memory_bus::MemoryBus;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::bus::{Bus, Mode};
use fastrsc_backbone::database::Database;
use fastrsc_backbone::deployment::Deployment;
use fastrsc_backbone::deployment_config::{self, DeploymentConfig};
use fastrsc_backbone::deployment_host::DeploymentHost;
use fastrsc_backbone::world_node::Node;
use fastrsc_server::countdown;
use fastrsc_server::host::live_check;
use fastrsc_server::host::metrics_endpoint::MetricsEndpoint;
use fastrsc_server::host::server_log::ServerLog;
use fastrsc_server::host::world_thread::{Boot, EngineHub, HostedOwners, WorldThread};
use fastrsc_server::host::{BotHost, BotTransports};
use fastrsc_server::net::engine_links;
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How often a live reader of the Postgres bus reads when no doorbell has rung.
const BUS_POLL: Duration = Duration::from_millis(200);

/// One booted world.
pub struct World {
    pub config: deployment_config::World,
    pub node: Node,
    pub host: Arc<Mutex<DeploymentHost>>,
    pub server: Arc<WorldThread>,
}

impl World {
    /// Its final saves, then its store's writes, then its instance down.
    fn close(&self) {
        self.server.close();
        self.host.lock().unwrap_or_else(std::sync::PoisonError::into_inner).close();
        self.node.close();
    }
}

/// The worlds one process of a deployment runs, live (design §8).
pub struct Worlds {
    config: DeploymentConfig,
    deployment: Deployment,
    /// The worlds up, in boot order; a restart's new boot takes its world's place.
    worlds: Mutex<Vec<Arc<World>>>,
    closing: AtomicBool,
    process: Arc<countdown::Process>,
    /// Where a world that fails fast exits, each reboot's too.
    exit: Arc<dyn Fn(i32) + Send + Sync>,
    /// The hosted engine's hubs, one a realm, the process's worlds share.
    engines: Arc<engine_links::Shared>,
    /// The bot transports and the WebSocket ports the process's worlds share.
    bots: Arc<BotTransports>,
}

impl Worlds {
    /// The deployment's worlds booted, each failing fast to `exit`: the process's exit, whose stop stops the other
    /// worlds with their saves, for the supervisor to start the realm again.
    pub fn boot(c: DeploymentConfig, exit: Arc<dyn Fn(i32) + Send + Sync>) -> Result<Worlds, String> {
        let db = Database::open(c.database.clone()).map_err(|e| e.to_string())?;
        let bus: Arc<dyn Bus> = if c.memory_bus {
            Arc::new(MemoryBus::new(Mode::Live))
        } else {
            Arc::new(PgBus::new(db.clone(), Mode::Live, BUS_POLL))
        };
        let deployment = Deployment::new(db, bus, c.expiry, c.bus_retention);
        let out = Worlds {
            config: c,
            deployment,
            worlds: Mutex::new(Vec::new()),
            closing: AtomicBool::new(false),
            process: Arc::new(countdown::Process::default()),
            exit,
            engines: Arc::default(),
            bots: BotTransports::new(),
        };
        let booted = (|| {
            for realm in &out.config.realms {
                out.deployment.define_realm(realm).map_err(|e| e.to_string())?;
            }
            for w in out.config.worlds.clone() {
                let world = out.boot_one(&w)?;
                out.lock().push(Arc::new(world));
            }
            Ok::<_, String>(())
        })();
        if let Err(e) = booted {
            out.close();
            return Err(e);
        }
        Ok(out)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Arc<World>>> {
        self.worlds.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// One world registered as a new instance of its number, its heartbeat started, booted and ticking: in the slot
    /// of its place among the process's worlds, so that their ticks start evenly apart within a tick and not all at
    /// once, on the cores they share.
    fn boot_one(&self, w: &deployment_config::World) -> Result<World, String> {
        let c = &self.config;
        let node = self.deployment.register(w.number, &w.name, &w.realm, w.take_over).map_err(|e| e.to_string())?;
        node.game_log_retention(c.game_log_retention_days);
        node.login_history_retention(c.login_history_retention_days);
        let host =
            Arc::new(Mutex::new(DeploymentHost::new(node.clone(), w.store_lanes.max(1) as usize, w.lazy_autosaves)));
        node.start_heartbeat(c.heartbeat);
        let server = match boot_server(w, &self.process, self.exit.clone(), &host, &self.engines, &self.bots) {
            Ok(s) => s,
            Err(e) => {
                host.lock().unwrap_or_else(std::sync::PoisonError::into_inner).close();
                node.close();
                return Err(e);
            }
        };
        let slot = c.worlds.iter().position(|o| o.number == w.number).unwrap_or(0) as i32;
        if let Err(e) = server.start_live_ticks(slot, c.worlds.len() as i32) {
            server.close();
            host.lock().unwrap_or_else(std::sync::PoisonError::into_inner).close();
            node.close();
            return Err(e);
        }
        Ok(World { config: w.clone(), node, host, server })
    }

    pub fn worlds(&self) -> Vec<Arc<World>> {
        self.lock().clone()
    }

    pub fn deployment(&self) -> &Deployment {
        &self.deployment
    }

    /// Upstream's main thread (Server.java:231-248) for this process's worlds: once a second, a world whose
    /// countdown has run out stops, with its final saves and then its instance down (Server.java:320-329), and when
    /// it was a restart's it boots again as a new instance of its number. Returns once no world is left.
    pub fn watch(&self) {
        while !self.closing.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1000));
            for w in self.worlds() {
                if self.closing.load(Ordering::SeqCst) || !w.server.shutting_down() {
                    continue;
                }
                let restart = w.server.restarting();
                w.close();
                let at = self.lock().iter().position(|o| Arc::ptr_eq(o, &w));
                let Some(at) = at else { continue };
                if !restart {
                    self.lock().remove(at);
                    continue;
                }
                match self.boot_one(&w.config) {
                    Ok(next) => self.lock()[at] = Arc::new(next),
                    Err(e) => {
                        eprintln!("world {} ({}) could not boot again: {e}", w.config.number, w.config.name);
                        self.lock().remove(at);
                    }
                }
            }
            if !self.closing.load(Ordering::SeqCst) && self.lock().is_empty() {
                return;
            }
        }
    }

    /// Every world stopped, last booted first: its final saves, then its instance down. A world with
    /// `stop_countdown_seconds` runs its countdown first, every world's at once.
    pub fn close(&self) {
        self.closing.store(true, Ordering::SeqCst);
        let worlds = self.worlds();
        std::thread::scope(|s| {
            for w in &worlds {
                let w = w.clone();
                let name = format!("countdown {}", w.config.number);
                std::thread::Builder::new()
                    .name(name)
                    .spawn_scoped(s, move || {
                        // Without a countdown the world is closed below at once.
                        let _ = w.server.count_down_to_stop();
                    })
                    .expect("a countdown's thread");
            }
        });
        for w in worlds.iter().rev() {
            w.close();
        }
        self.engines.close();
        self.bots.close();
        self.deployment.close();
    }
}

/// The world's engine on a thread of its own, its store and socials the deployment's.
fn boot_server(
    w: &deployment_config::World,
    process: &Arc<countdown::Process>,
    exit: Arc<dyn Fn(i32) + Send + Sync>,
    host: &Arc<Mutex<DeploymentHost>>,
    engines: &Arc<engine_links::Shared>,
    bots: &Arc<BotTransports>,
) -> Result<Arc<WorldThread>, String> {
    let link_host = host.clone();
    let bot_host = BotHost {
        transports: bots.clone(),
        realm: w.realm.clone(),
        link_endpoint: Arc::new(move |name, port| {
            link_host.lock().unwrap_or_else(std::sync::PoisonError::into_inner).link_endpoint(name, port)
        }),
    };
    let hub_host = host.clone();
    let engine_hub: EngineHub = Arc::new(move |links, log| {
        hub_host.lock().unwrap_or_else(std::sync::PoisonError::into_inner).engine_hub(links, log);
    });
    let owners_host = host.clone();
    let hosted_owners: HostedOwners =
        Arc::new(move |log| owners_host.lock().unwrap_or_else(std::sync::PoisonError::into_inner).hosted_owners(log));
    let log = ServerLog::open(&w.log_dir, &w.name).map_err(|e| format!("the log in {}: {e}", w.log_dir.display()))?;
    let world = WorldThread::start(Boot {
        data_root: w.data_root.clone(),
        conf: w.conf.clone(),
        overrides: w.overrides_map(),
        log: Arc::new(log),
        process: process.clone(),
        exit: Some(exit.clone()),
        zone: None,
        content: Some(crate::content::installer()),
        engines: Some((engines.clone(), w.realm.clone())),
        engine_hub: Some(engine_hub),
        hosted_owners: Some(hosted_owners),
        bot_host: Some(bot_host),
    })?;
    let host = host.clone();
    // A live world's wall clock is the host's.
    let wall: Arc<dyn Fn() -> i64 + Send + Sync> = Arc::new(|| {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
    });
    let world = Arc::new(world);
    let data_root = w.data_root.clone();
    let node = host.lock().unwrap_or_else(std::sync::PoisonError::into_inner).node().clone();
    let attached = world
        .call(move |server| {
            host.lock().unwrap_or_else(std::sync::PoisonError::into_inner).attach(server, &data_root, wall)
        })
        // A world that finds itself fenced stops on its own without saving anyone (GameServer.java:1437-1453).
        .and_then(|()| world.fenced_by(Arc::new(move || node.fenced()), exit));
    if let Err(e) = attached {
        world.close();
        return Err(e);
    }
    Ok(world)
}

/// What runs beside a deployment's worlds in their process.
pub trait Beside: Send + Sync {
    /// Started once every world is up: `hubs` the worlds' hosted engine hubs, by realm; `keys` the deployment's
    /// properties, their relative paths from `base`; `realms` each realm whose worlds the process runs, in order.
    fn start(
        &self,
        hubs: &Arc<engine_links::Shared>,
        keys: &BTreeMap<String, String>,
        base: &Path,
        realms: &[String],
    ) -> Result<(), String>;

    /// Stopped, before the worlds are: what it holds in them let go of while they still tick.
    fn stop(&self);
}

pub fn main(args: &[String]) -> ExitCode {
    main_with(args, None)
}

/// [`main`], with `beside` run beside the worlds.
pub fn main_with(args: &[String], beside: Option<Box<dyn Beside>>) -> ExitCode {
    if let Some(line) = crate::cpu::refusal() {
        eprintln!("{line}");
        return ExitCode::from(2);
    }
    if args.len() != 1 {
        eprintln!("usage: fastrsc-deployment <deployment.properties>");
        return ExitCode::from(2);
    }
    let checked = DeploymentConfig::read(Path::new(&args[0])).map_err(|e| e.to_string()).and_then(|config| {
        for w in &config.worlds {
            live_check::check(&format!("world {} ({})", w.number, w.name), &w.data_root, &w.conf, &w.overrides_map())
                .map_err(|e| e.line())?;
        }
        let mut roots: Vec<&Path> = Vec::new();
        for w in &config.worlds {
            if !roots.contains(&w.data_root.as_path()) {
                roots.push(&w.data_root);
            }
        }
        for root in roots {
            live_check::data_root(root).map_err(|e| e.line())?;
        }
        Ok(config)
    });
    let config = match checked {
        Ok(c) => c,
        Err(line) => {
            eprintln!("{line}");
            return ExitCode::from(2);
        }
    };
    let metrics = config.metrics_listen.clone();
    let realms: Vec<String> = {
        let mut r: Vec<String> = Vec::new();
        for w in &config.worlds {
            if !r.contains(&w.realm) {
                r.push(w.realm.clone());
            }
        }
        r
    };
    // A world that fails fast has written whom it could; the process exits, the others stopping with their saves.
    let worlds = match Worlds::boot(config, Arc::new(|status| std::process::exit(status))) {
        Ok(w) => Arc::new(w),
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    let beside: Option<Arc<dyn Beside>> = beside.map(Arc::from);
    if let Some(b) = &beside {
        let file = Path::new(&args[0]);
        let started = std::fs::read_to_string(file)
            .map_err(|e| format!("{}: {e}", file.display()))
            .and_then(|text| fastrsc_java::properties::Properties::load(&text))
            .and_then(|p| {
                let keys: BTreeMap<String, String> = p
                    .string_property_names()
                    .into_iter()
                    .filter_map(|k| Some((k.clone(), p.get(&k)?.to_string())))
                    .collect();
                let base = std::path::absolute(file).map_err(|e| e.to_string())?;
                b.start(&worlds.engines, &keys, base.parent().unwrap_or(Path::new("/")), &realms)
            });
        if let Err(e) = started {
            eprintln!("{e}");
            worlds.close();
            return ExitCode::from(2);
        }
    }
    // A stop of the process saves every player, a deliberate deviation (design §2, U21).
    match Signals::new([SIGTERM, SIGINT, SIGHUP]) {
        Err(e) => eprintln!("ERROR: no signal is handled: {e}"),
        Ok(mut signals) => {
            let (worlds, beside) = (worlds.clone(), beside.clone());
            std::thread::Builder::new()
                .name("shutdown".to_string())
                .spawn(move || {
                    let Some(signal) = signals.forever().next() else { return };
                    if let Some(b) = &beside {
                        b.stop();
                    }
                    worlds.close();
                    std::process::exit(128 + signal);
                })
                .expect("the shutdown thread");
        }
    }
    for w in worlds.worlds() {
        println!("world {} ({}) listening on {}", w.config.number, w.config.name, w.server.port());
    }
    // The endpoint serves until the process ends; one that cannot listen is logged, and the worlds run on without it.
    let _metrics = match MetricsEndpoint::start(&metrics) {
        Ok(Some(endpoint)) => {
            println!("metrics on {metrics}/metrics");
            Some(endpoint)
        }
        Ok(None) => None,
        Err(e) => {
            eprintln!("ERROR: the metrics endpoint at {metrics} is not started: {e}");
            None
        }
    };
    // Every world stopped by its countdown, none to boot again: the process exits (Server.java:246-248), with the
    // status its unit starts again after the daily shutdown.
    worlds.watch();
    if worlds.closing.load(Ordering::SeqCst) {
        // The signal's thread exits the process.
        loop {
            std::thread::park();
        }
    }
    println!("Exiting server process...");
    ExitCode::from(worlds.process.exit_status() as u8)
}
