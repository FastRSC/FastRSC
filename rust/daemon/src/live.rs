//! A live world. It refuses to boot with the test capability, `not_built=stop` or a data root that differs from its
//! manifest ([`live_check`]), exiting 2 as for any setting it cannot boot with.
//!
//! ```text
//! fastrsc-server <dataRoot> <conf> [--overrides <file>]... [key=value]...
//! ```
//!
//! The data root is upstream's working directory, as its assembly leaves it: `connections.conf`, the RSA pair
//! `client.pem` and `server.pem`, `plugins.jar`, and the confs beside them. Overrides replace whatever the confs
//! set: each `--overrides` file in order, then the `key=value` arguments in order.
//!
//! The process ends with 0 once its world's countdown has run out, 3 after the daily shutdown, which its supervisor
//! starts again, 70 for a world that failed fast, and a signal's own status (143 for SIGTERM) after a stop.

use fastrsc_daemon::shutdown::Shutdown;
use fastrsc_server::countdown;
use fastrsc_server::host::args::{self, BadArguments};
use fastrsc_server::host::live_check;
use fastrsc_server::host::metrics_endpoint::{self, MetricsEndpoint};
use fastrsc_server::host::server_log::ServerLog;
use fastrsc_server::host::world_thread::{Boot, WorldThread};
use fastrsc_server::ops::journal::{self, Level};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn boot(
    root: &Path,
    conf: &str,
    overrides: &BTreeMap<String, String>,
    process: &Arc<countdown::Process>,
    shutdown: &Arc<Shutdown>,
) -> Result<WorldThread, ExitCode> {
    let checked =
        live_check::check(conf, root, conf, overrides, false).and_then(|c| live_check::data_root(root).map(|()| c));
    let checked = match checked {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e.line());
            return Err(ExitCode::from(2));
        }
    };
    let failed = |e: String| {
        eprintln!("{e}");
        ExitCode::from(1)
    };
    let log = ServerLog::open(&root.join("logs"), &checked.config.game.server_name)
        .map_err(|e| failed(format!("the log in {}: {e}", root.join("logs").display())))?;
    let world = WorldThread::start(Boot {
        data_root: root.to_path_buf(),
        conf: conf.to_string(),
        overrides: overrides.clone(),
        log: Arc::new(log),
        process: process.clone(),
        // A world that fails fast has written whom it could; the process exits for its supervisor to start the
        // realm again.
        exit: Some(shutdown.exits()),
        zone: None,
        content: Some(crate::content::installer()),
        engines: None,
        engine_hub: None,
        hosted_owners: None,
        bot_host: None,
    })
    .map_err(failed)?;
    world.start_live_ticks(-1, 0).map_err(failed)?;
    println!("listening on {}", world.port());
    Ok(world)
}

pub fn main(args: &[String]) -> ExitCode {
    let overrides = match args::overrides(&args[2.min(args.len())..]) {
        Ok(o) => Some(o),
        Err(BadArguments::Refused(e)) => {
            eprintln!("{e}");
            None
        }
        Err(BadArguments::Io(e)) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    let (true, Some(overrides)) = (args.len() >= 2, overrides) else {
        eprintln!("{}", args::USAGE);
        return ExitCode::from(2);
    };
    let (root, conf) = (Path::new(&args[0]), args[1].as_str());
    match fastrsc_daemon::ops::OpsSettings::of(&BTreeMap::new(), Path::new(".")) {
        Ok(s) => fastrsc_daemon::ops::start(&s),
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    }
    let process = Arc::new(countdown::Process::default());
    // deploy/fastrsc@.service stops the process for at most 420 s.
    let shutdown = Shutdown::start(std::time::Duration::from_secs(390));
    let current = Arc::new(Mutex::new(match boot(root, conf, &overrides, &process, &shutdown) {
        Ok(world) => Arc::new(world),
        Err(status) => return status,
    }));
    // A stop of the process saves every player, a deliberate deviation (design §2, U21): the world's countdown
    // first, when it has one, then its stop; the process then ends as the signal's default would have ended it.
    let stopping = Arc::new(AtomicBool::new(false));
    {
        let (current, stopping) = (current.clone(), stopping.clone());
        shutdown.closing(move || {
            stopping.store(true, Ordering::SeqCst);
            let world = current.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
            // Without a countdown the world closes at once.
            let _ = world.count_down_to_stop();
            world.close();
        });
    }
    shutdown.on_signals();
    let listen = live_check::confs(root, conf, &overrides)
        .ok()
        .and_then(|raw| raw.get("metrics_listen").map(str::to_string))
        .unwrap_or_else(|| metrics_endpoint::DEFAULT.to_string());
    // The endpoint serves until the process ends.
    let _metrics = match MetricsEndpoint::start(&listen) {
        Ok(Some(endpoint)) => {
            println!("metrics on {listen}/metrics");
            Some(endpoint)
        }
        Ok(None) => None,
        Err(e) => {
            journal::eprint(Level::Error, &format!("ERROR: the metrics endpoint at {listen} is not started: {e}"));
            None
        }
    };
    // Upstream's main thread (Server.java:231-241): once a second, a world whose countdown has run out is stopped,
    // and booted again when it was a restart's (Server.java:320-329); with none left the process exits
    // (Server.java:246-248).
    loop {
        std::thread::sleep(Duration::from_millis(1000));
        let world = current.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        if !world.shutting_down() || stopping.load(Ordering::SeqCst) {
            continue;
        }
        let restart = world.restarting();
        world.close();
        if stopping.load(Ordering::SeqCst) {
            continue;
        }
        if !restart {
            println!("Exiting server process...");
            return ExitCode::from(process.exit_status() as u8);
        }
        match boot(root, conf, &overrides, &process, &shutdown) {
            Ok(next) => *current.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Arc::new(next),
            Err(status) => return status,
        }
    }
}
