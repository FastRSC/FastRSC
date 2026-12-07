//! Whether the desktop shows a tray (window::tray_host), on a session bus of the test's own: none without a
//! StatusNotifierWatcher, none while the watcher has no host, a tray once it has one. Nothing reaches the desktop's bus.
#![cfg(target_os = "linux")]

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

struct Watcher {
    host: bool,
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        self.host
    }
}

#[test]
fn a_tray_shows_only_where_a_status_notifier_host_is_registered() {
    let mut daemon = Command::new("dbus-daemon")
        .args(["--session", "--nofork", "--print-address"])
        .stdout(Stdio::piped())
        .spawn()
        .expect("dbus-daemon, for a session bus of the test's own");
    let mut address = String::new();
    BufReader::new(daemon.stdout.take().unwrap()).read_line(&mut address).unwrap();
    // Before any connection: the whole test process is on the private bus.
    unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", address.trim()) };

    assert!(!fastrsc_gui::window::tray_host(), "no watcher");
    for (host, said) in [(false, "a watcher with no host"), (true, "a watcher with a host")] {
        let served = zbus::blocking::connection::Builder::session()
            .unwrap()
            .name("org.kde.StatusNotifierWatcher")
            .unwrap()
            .serve_at("/StatusNotifierWatcher", Watcher { host })
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(fastrsc_gui::window::tray_host(), host, "{}", said);
        drop(served);
    }
    let _ = daemon.kill();
    let _ = daemon.wait();
}
