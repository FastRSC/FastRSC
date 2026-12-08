//! The Flatpak's update against a Flatpak portal of the test's own, on a session bus of its own: a newer commit
//! announced (`UpdateAvailable`) is heard; the update installed (`Update`) is measured by its `Progress`, then the newest
//! version started (`Spawn`, `LATEST_VERSION`) with the same arguments and the splash it goes on from; an update the
//! portal does not do (no portal, `NotSupported`) says `flatpak update`; one that fails is one line; a start unseen
//! (`--hidden`) asks the portal nothing, as its first update asks the user. Nothing reaches the desktop's bus.
#![cfg(target_os = "linux")]

use fastrsc_gui::clients::Event;
use fastrsc_gui::package_update::{self, Updated};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{ObjectPath, OwnedFd, OwnedObjectPath, OwnedValue, Value};

#[derive(Clone, Copy, PartialEq)]
enum Outcome {
    Done,
    NotSupported,
    Failed,
}

/// What the program was started with: its argv, its environment's additions, the flags.
type Spawned = (Vec<String>, HashMap<String, String>, u32);

struct Portal {
    outcome: Outcome,
    spawned: Arc<Mutex<Vec<Spawned>>>,
    /// Every method called, the monitors' too.
    called: Arc<Mutex<Vec<&'static str>>>,
}

#[zbus::interface(name = "org.freedesktop.portal.Flatpak")]
impl Portal {
    async fn create_update_monitor(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(connection)] c: &zbus::Connection,
        #[zbus(object_server)] server: &zbus::ObjectServer,
        options: HashMap<String, OwnedValue>,
    ) -> zbus::fdo::Result<OwnedObjectPath> {
        let token =
            options.get("handle_token").and_then(|v| String::try_from(v.try_clone().ok()?).ok()).unwrap_or_default();
        let sender = header.sender().map(|s| s.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
        let path = format!("/org/freedesktop/portal/Flatpak/update_monitor/{}/{}", sender, token);
        self.called.lock().unwrap().push("CreateUpdateMonitor");
        server.at(path.as_str(), Monitor { outcome: self.outcome, called: self.called.clone() }).await?;
        let mut info: HashMap<&str, Value> = HashMap::new();
        info.insert("running-commit", Value::from("a"));
        info.insert("local-commit", Value::from("a"));
        info.insert("remote-commit", Value::from("b"));
        let emitter = SignalEmitter::new(c, ObjectPath::try_from(path.as_str()).unwrap()).unwrap();
        emitter.emit("org.freedesktop.portal.Flatpak.UpdateMonitor", "UpdateAvailable", &(info,)).await?;
        Ok(OwnedObjectPath::try_from(path).unwrap())
    }

    async fn spawn(
        &self,
        _cwd: Vec<u8>,
        argv: Vec<Vec<u8>>,
        _fds: HashMap<u32, OwnedFd>,
        envs: HashMap<String, String>,
        flags: u32,
        _options: HashMap<String, OwnedValue>,
    ) -> u32 {
        self.called.lock().unwrap().push("Spawn");
        let text = |b: &[u8]| String::from_utf8_lossy(b.strip_suffix(&[0]).unwrap_or(b)).into_owned();
        self.spawned.lock().unwrap().push((argv.iter().map(|a| text(a)).collect(), envs, flags));
        4242
    }
}

struct Monitor {
    outcome: Outcome,
    called: Arc<Mutex<Vec<&'static str>>>,
}

#[zbus::interface(name = "org.freedesktop.portal.Flatpak.UpdateMonitor")]
impl Monitor {
    async fn update(
        &self,
        #[zbus(signal_emitter)] e: SignalEmitter<'_>,
        _parent_window: &str,
        _options: HashMap<String, OwnedValue>,
    ) -> zbus::fdo::Result<()> {
        self.called.lock().unwrap().push("Update");
        let progress =
            |n_ops: u32, op: u32, progress: u32, status: u32, error: Option<(&'static str, &'static str)>| {
                let mut info: HashMap<&str, Value> = HashMap::new();
                info.insert("n_ops", Value::from(n_ops));
                info.insert("op", Value::from(op));
                info.insert("progress", Value::from(progress));
                info.insert("status", Value::from(status));
                if let Some((name, message)) = error {
                    info.insert("error", Value::from(name));
                    info.insert("error_message", Value::from(message));
                }
                info
            };
        let steps = match self.outcome {
            Outcome::NotSupported => {
                return Err(zbus::fdo::Error::NotSupported("Update requires new permissions".into()));
            }
            Outcome::Done => {
                vec![progress(2, 0, 50, 0, None), progress(2, 1, 50, 0, None), progress(2, 1, 100, 2, None)]
            }
            Outcome::Failed => vec![
                progress(1, 0, 10, 0, None),
                progress(1, 0, 10, 3, Some(("org.freedesktop.Flatpak.Error.Aborted", "Unable to pull the commit"))),
            ],
        };
        for info in steps {
            e.emit("org.freedesktop.portal.Flatpak.UpdateMonitor", "Progress", &(info,)).await?;
        }
        Ok(())
    }

    async fn close(&self) {
        self.called.lock().unwrap().push("Close");
    }
}

/// A session bus's configuration that starts no service: the system's session configuration would start the desktop's
/// own portals on the test's bus when a name is missing.
const BUS: &str = r#"<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:dir=@DIR@</listen>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
"#;

fn serve(outcome: Outcome, spawned: &Arc<Mutex<Vec<Spawned>>>) -> zbus::blocking::Connection {
    serve_counted(outcome, spawned, &Arc::new(Mutex::new(Vec::new())))
}

fn serve_counted(
    outcome: Outcome,
    spawned: &Arc<Mutex<Vec<Spawned>>>,
    called: &Arc<Mutex<Vec<&'static str>>>,
) -> zbus::blocking::Connection {
    zbus::blocking::connection::Builder::session()
        .unwrap()
        .name("org.freedesktop.portal.Flatpak")
        .unwrap()
        .serve_at(
            "/org/freedesktop/portal/Flatpak",
            Portal { outcome, spawned: spawned.clone(), called: called.clone() },
        )
        .unwrap()
        .build()
        .unwrap()
}

#[test]
fn the_portal_installs_the_update_and_starts_the_newest_version() {
    let dir = std::env::temp_dir().join(format!("fastrsc-gui-test-flatpak-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let config = dir.join("bus.conf");
    std::fs::write(&config, BUS.replace("@DIR@", &dir.to_string_lossy())).unwrap();
    let mut daemon = Command::new("dbus-daemon")
        .arg(format!("--config-file={}", config.display()))
        .args(["--nofork", "--print-address"])
        .stdout(Stdio::piped())
        .spawn()
        .expect("dbus-daemon, for a session bus of the test's own");
    let mut address = String::new();
    BufReader::new(daemon.stdout.take().unwrap()).read_line(&mut address).unwrap();
    // Before any connection: the whole test process is on the private bus.
    unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", address.trim()) };

    let program = Path::new("/app/bin/fastrsc-launcher");
    let args = vec!["--home".to_string(), "/h".to_string()];
    let env = || vec![("FASTRSC_LAUNCHER_SPLASH".to_string(), "/x/.splash".to_string())];
    let advice = package_update::flatpak_advice("0.3.0");
    let update_with = |args: &[String]| {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s = seen.clone();
        let events = move |e: Event| s.lock().unwrap().push(e);
        let r = package_update::flatpak_update("0.3.0", program, args, &env, &events);
        let e = seen.lock().unwrap().clone();
        (r, e)
    };

    let update = || update_with(&args);

    // No portal: `flatpak update`.
    let (r, _) = update();
    assert_eq!(r.err(), Some(advice.clone()), "no portal");

    let spawned = Arc::new(Mutex::new(Vec::new()));
    let served = serve(Outcome::Done, &spawned);
    let (tx, rx) = mpsc::channel();
    fastrsc_gui::flatpak::watch(move || {
        let _ = tx.send(());
    });
    rx.recv_timeout(Duration::from_secs(20)).expect("the portal's UpdateAvailable heard");
    let (r, e) = update();
    assert!(matches!(r, Ok(Updated::HandedOver)), "{:?}", r.err());
    assert_eq!(e.first(), Some(&Event::Began("Updating to 0.3.0…".into())));
    let at: Vec<f64> = e.iter().filter_map(|x| if let Event::At(f) = x { Some(*f) } else { None }).collect();
    assert_eq!(at, vec![0.25, 0.75, 1.0], "op and progress of n_ops, as they come");
    assert_eq!(e.last(), Some(&Event::Ended));
    let s = spawned.lock().unwrap().clone();
    assert_eq!(s.len(), 1);
    let (argv, envs, flags) = &s[0];
    assert_eq!(argv, &vec!["/app/bin/fastrsc-launcher".to_string(), "--home".to_string(), "/h".to_string()]);
    assert_eq!(*flags, 2, "FLATPAK_SPAWN_FLAGS_LATEST_VERSION");
    assert_eq!(envs.get("FASTRSC_LAUNCHER_SPLASH").map(String::as_str), Some("/x/.splash"));
    assert_eq!(envs.get("FASTRSC_LAUNCHER_SUCCEEDS"), Some(&std::process::id().to_string()));
    drop(served);

    // The new version needs more permissions: `flatpak update`, nothing started.
    let spawned = Arc::new(Mutex::new(Vec::new()));
    let served = serve(Outcome::NotSupported, &spawned);
    let (r, e) = update();
    assert_eq!(r.err(), Some(advice.clone()), "NotSupported");
    assert_eq!(e.last(), Some(&Event::Ended));
    assert!(spawned.lock().unwrap().is_empty());
    drop(served);

    // Any other failure: one line, and the start goes on.
    let spawned = Arc::new(Mutex::new(Vec::new()));
    let served = serve(Outcome::Failed, &spawned);
    let (r, e) = update();
    match r {
        Ok(Updated::Skipped(line)) => {
            assert_eq!(line, "The launcher 0.3.0 could not be installed: Unable to pull the commit")
        }
        _ => panic!("a failure is one line: {:?}", r.err()),
    }
    assert!(e.contains(&Event::At(0.1)));
    assert_eq!(e.last(), Some(&Event::Ended));
    assert!(spawned.lock().unwrap().is_empty());
    drop(served);

    // A start unseen: the portal is asked nothing, nothing is shown, and the start goes on.
    let spawned = Arc::new(Mutex::new(Vec::new()));
    let called = Arc::new(Mutex::new(Vec::new()));
    let served = serve_counted(Outcome::Done, &spawned, &called);
    let (r, e) = update_with(&["--hidden".to_string()]);
    assert!(matches!(r, Ok(Updated::Deferred)), "{:?}", r.err());
    assert!(e.is_empty(), "nothing on the splash: {:?}", e);
    assert!(called.lock().unwrap().is_empty(), "the portal asked: {:?}", called.lock().unwrap());
    drop(served);

    let _ = daemon.kill();
    let _ = daemon.wait();
    let _ = std::fs::remove_dir_all(&dir);
}
