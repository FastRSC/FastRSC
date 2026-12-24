//! `AdminApi.main`: `fastrsc-admin-api <config.properties>`, the deployment as the importer's config names it, with
//! the admin keys (`admin_api::Settings::of`).

use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use fastrsc_admin::admin_api::{self, AdminApi, Settings, SettingsError};
use fastrsc_admin::operator::Operator;
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

/// `Instant.now().toString()`.
fn now() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    // The JVM's clock on Linux reads microseconds.
    fastrsc_server::host::server_log::instant(t.as_secs() as i64, t.subsec_micros() * 1000)
}

/// An exception that ends `main`: the JVM prints it and exits 1.
fn thrown(e: impl std::fmt::Display) -> ExitCode {
    eprintln!("Exception in thread \"main\" {e}");
    ExitCode::from(1)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 1 {
        eprintln!("AdminApi <config.properties>");
        return ExitCode::from(2);
    }
    let config = Path::new(&args[0]);
    let properties = match fastrsc_importer::import_cli::properties(config) {
        Ok(p) => p,
        Err(e) => return thrown(e),
    };
    let absolute = std::path::absolute(config).unwrap_or_else(|_| config.to_path_buf());
    let base = absolute.parent().unwrap_or(Path::new("/"));
    let settings = match Settings::of(&properties, base) {
        Ok(s) => s,
        Err(SettingsError::IllegalArgument(m)) => {
            eprintln!("{m}");
            return ExitCode::from(2);
        }
        Err(SettingsError::Thrown(e)) => return thrown(e),
    };
    if let Err(e) = std::fs::create_dir_all(&settings.scratch) {
        return thrown(e);
    }
    let op = match Operator::open(config, &settings.scratch) {
        Ok(op) => Arc::new(op),
        Err(e) => return thrown(e),
    };
    // The export's importer reads its realms' worlds now, so a config it cannot read stops the start.
    if let Err(e) = op.importer() {
        op.close();
        return thrown(e);
    }
    let log: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(|line: &str| eprintln!("{} {line}", now()));
    let api = match AdminApi::start(op.accounts().clone(), &settings, log) {
        Ok(api) => Arc::new(std::sync::Mutex::new(api)),
        Err(e) => {
            op.close();
            return thrown(e);
        }
    };
    let address = api.lock().unwrap_or_else(|e| e.into_inner()).address();
    // The shutdown hook: a stop of the process closes the API, then the deployment, and exits as the JVM does on
    // the signal.
    match Signals::new([SIGTERM, SIGINT, SIGHUP]) {
        Err(e) => return thrown(e),
        Ok(mut signals) => {
            let (api, op) = (api.clone(), op.clone());
            std::thread::Builder::new()
                .name("shutdown".to_string())
                .spawn(move || {
                    let Some(signal) = signals.forever().next() else { return };
                    api.lock().unwrap_or_else(|e| e.into_inner()).close();
                    op.close();
                    std::process::exit(128 + signal);
                })
                .expect("the shutdown thread");
        }
    }
    eprintln!("the admin API listens on {}", admin_api::shown(address));
    loop {
        std::thread::park();
    }
}
