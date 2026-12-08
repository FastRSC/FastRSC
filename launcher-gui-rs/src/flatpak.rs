//! The Flatpak updated through Flatpak's own portal, `org.freedesktop.portal.Flatpak` (docs/launcher.md §6.9): an update
//! monitor says when a newer commit is out (`UpdateAvailable`) and installs it (`Update`, its `Progress` measured on the
//! splash's bar), and `Spawn` with `FLATPAK_SPAWN_FLAGS_LATEST_VERSION` starts the newest version installed in this one's
//! place.

use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;
use zbus::blocking::proxy::SignalIterator;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{Fd, OwnedObjectPath, OwnedValue, Value};

const NAME: &str = "org.freedesktop.portal.Flatpak";
const PATH: &str = "/org/freedesktop/portal/Flatpak";
const MONITOR: &str = "org.freedesktop.portal.Flatpak.UpdateMonitor";
/// `FLATPAK_SPAWN_FLAGS_LATEST_VERSION`.
pub const LATEST_VERSION: u32 = 2;
/// The longest an update goes without a word from the portal before it counts as failed.
const SILENCE: Duration = Duration::from_secs(300);

/// The errors that mean the portal does not update this Flatpak, so `flatpak update` must: the new version needs more
/// permissions than the installed one has (`NotSupported`), updates denied, or no portal to ask.
const BY_HAND: &[&str] = &[
    "org.freedesktop.DBus.Error.NotSupported",
    "org.freedesktop.DBus.Error.AccessDenied",
    "org.freedesktop.portal.Error.NotAllowed",
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
    "org.freedesktop.DBus.Error.UnknownMethod",
    "org.freedesktop.DBus.Error.UnknownObject",
    "org.freedesktop.DBus.Error.UnknownInterface",
];

/// What an update through the portal came to.
#[derive(Debug, PartialEq)]
pub enum Installed {
    /// The newer commit is installed.
    Done,
    /// The portal does not update this Flatpak: why, for the log.
    ByHand(String),
    /// Anything else: what failed.
    Failed(String),
}

/// The newest commit of this Flatpak installed through the portal, `progress` told how far it is (0 to 1).
pub fn install(progress: &mut dyn FnMut(f64)) -> Installed {
    match try_install(progress) {
        Ok(i) => i,
        Err(zbus::Error::MethodError(name, m, _)) => outcome(name.as_str(), m.as_deref().unwrap_or("")),
        Err(e @ (zbus::Error::Address(_) | zbus::Error::InputOutput(_))) => Installed::ByHand(e.to_string()),
        Err(e) => Installed::Failed(e.to_string()),
    }
}

/// A failure named `error` with `message`.
fn outcome(error: &str, message: &str) -> Installed {
    let said = if message.is_empty() { error } else { message };
    if BY_HAND.contains(&error) {
        Installed::ByHand(format!("{}: {}", error, said))
    } else {
        Installed::Failed(said.to_string())
    }
}

fn try_install(progress: &mut dyn FnMut(f64)) -> zbus::Result<Installed> {
    let c = Connection::session()?;
    let (m, signals) = monitor(&c, "Progress")?;
    // The portal's signals read on a thread of their own, so a portal gone quiet is a failure rather than a wait.
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for s in signals {
            if tx.send(s).is_err() {
                break;
            }
        }
    });
    let r = (|| {
        let _: () = m.call("Update", &("", HashMap::<&str, Value>::new()))?;
        loop {
            let Ok(s) = rx.recv_timeout(SILENCE) else {
                return Ok(Installed::Failed("the Flatpak portal stopped answering".into()));
            };
            let info: HashMap<String, OwnedValue> = s.body().deserialize()?;
            let num = |k: &str| info.get(k).and_then(|v| u32::try_from(v).ok());
            let text = |k: &str| info.get(k).and_then(|v| v.downcast_ref::<&str>().ok().map(str::to_string));
            match num("status").unwrap_or(0) {
                0 => {
                    if let (Some(n), Some(op), Some(p)) = (num("n_ops"), num("op"), num("progress")) {
                        progress(((op as f64 + p.min(100) as f64 / 100.0) / n.max(1) as f64).clamp(0.0, 1.0));
                    }
                }
                1 => return Ok(Installed::Failed("the Flatpak repository has no newer version".into())),
                2 => {
                    progress(1.0);
                    return Ok(Installed::Done);
                }
                _ => {
                    let error = text("error").unwrap_or_default();
                    return Ok(outcome(&error, &text("error_message").unwrap_or_default()));
                }
            }
        }
    })();
    let _: zbus::Result<()> = m.call("Close", &());
    r
}

/// A new update monitor, its signal `member` listened for before the portal makes it, as it may signal at once.
fn monitor(c: &Connection, member: &'static str) -> zbus::Result<(Proxy<'static>, SignalIterator<'static>)> {
    let token = format!("fastrsc{}", fastrsc_cli::files::random_u64() & 0xFFFF_FFFF);
    let sender = c.unique_name().map(|n| n.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    let expected = format!("{}/update_monitor/{}/{}", PATH, sender, token);
    let m = Proxy::new(c, NAME, expected.clone(), MONITOR)?;
    let signals = m.receive_signal(member)?;
    let portal = Proxy::new(c, NAME, PATH, NAME)?;
    let mut options: HashMap<&str, Value> = HashMap::new();
    options.insert("handle_token", Value::from(token.as_str()));
    let made: OwnedObjectPath = portal.call("CreateUpdateMonitor", &(options,))?;
    if made.as_str() == expected {
        return Ok((m, signals));
    }
    let m = Proxy::new(c, NAME, made.into_inner(), MONITOR)?;
    let signals = m.receive_signal(member)?;
    Ok((m, signals))
}

/// `available` called on a thread of its own each time the portal says a newer commit is out, for as long as the
/// process runs.
pub fn watch(available: impl Fn() + Send + 'static) {
    let r = std::thread::Builder::new().name("flatpak-updates".into()).spawn(move || {
        let r = (|| -> zbus::Result<()> {
            let c = Connection::session()?;
            let (_m, signals) = monitor(&c, "UpdateAvailable")?;
            for _ in signals {
                available();
            }
            Ok(())
        })();
        if let Err(e) = r {
            fastrsc_cli::warn(&format!("No Flatpak update monitor: {}", e));
        }
    });
    if let Err(e) = r {
        fastrsc_cli::warn(&format!("No Flatpak update monitor: {}", e));
    }
}

/// `program` with `args` started by the portal's `Spawn`, in a new sandbox of the newest version installed, `env` and
/// `update::SUCCEEDS` (this one's pid) added to its environment.
pub fn spawn_latest(program: &Path, args: &[String], env: &[(String, String)]) -> zbus::Result<u32> {
    let bytes = |s: &str| s.bytes().chain(std::iter::once(0)).collect::<Vec<u8>>();
    let cwd = bytes(&std::env::current_dir().map(|d| d.to_string_lossy().into_owned()).unwrap_or_else(|_| "/".into()));
    let mut argv = vec![bytes(&program.to_string_lossy())];
    argv.extend(args.iter().map(|a| bytes(a)));
    let fds: HashMap<u32, Fd> = HashMap::new();
    let mut envs: HashMap<String, String> = env.iter().cloned().collect();
    envs.insert(crate::update::SUCCEEDS.into(), std::process::id().to_string());
    let options: HashMap<String, Value> = HashMap::new();
    let c = Connection::session()?;
    let p = Proxy::new(&c, NAME, PATH, NAME)?;
    p.call("Spawn", &(cwd, argv, fds, envs, LATEST_VERSION, options))
}
