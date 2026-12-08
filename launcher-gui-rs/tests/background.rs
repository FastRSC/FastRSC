//! The Flatpak's Start at login against a Background portal of the test's own, on a session bus of its own, by the
//! settings' Turn on and Turn off: each request carries `--hidden` in the Flatpak's command line, and the line under
//! them says what the portal answered, a refusal "Not allowed."; nothing of it is kept. Nothing reaches the desktop's
//! bus.
#![cfg(target_os = "linux")]

use fastrsc_cli::token::MachineToken;
use fastrsc_gui::SettingsWindow;
use fastrsc_gui::app::{self, App};
use fastrsc_gui::login::{self, Item};
use i_slint_backend_testing::ElementHandle;
use slint::ComponentHandle;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

struct Background {
    /// The portal's answer: 0 granted, 1 refused by the user.
    response: u32,
    asked: Arc<Mutex<Vec<(bool, Vec<String>)>>>,
}

#[zbus::interface(name = "org.freedesktop.portal.Background")]
impl Background {
    async fn request_background(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(connection)] c: &zbus::Connection,
        _parent: &str,
        options: HashMap<String, OwnedValue>,
    ) -> zbus::fdo::Result<OwnedObjectPath> {
        let autostart = options.get("autostart").and_then(|v| bool::try_from(v).ok()).unwrap_or(false);
        let commandline: Vec<String> = options
            .get("commandline")
            .and_then(|v| Vec::<String>::try_from(v.try_clone().ok()?).ok())
            .unwrap_or_default();
        self.asked.lock().unwrap().push((autostart, commandline));
        let token =
            options.get("handle_token").and_then(|v| String::try_from(v.try_clone().ok()?).ok()).unwrap_or_default();
        let sender = header.sender().map(|s| s.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
        let path = format!("/org/freedesktop/portal/desktop/request/{}/{}", sender, token);
        let granted = self.response == 0 && autostart;
        let mut results: HashMap<&str, Value> = HashMap::new();
        results.insert("background", Value::from(self.response == 0));
        results.insert("autostart", Value::from(granted));
        let emitter = SignalEmitter::new(c, ObjectPath::try_from(path.as_str()).unwrap()).unwrap();
        emitter.emit("org.freedesktop.portal.Request", "Response", &(self.response, results)).await?;
        Ok(OwnedObjectPath::try_from(path).unwrap())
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

#[test]
fn the_portal_is_asked_to_start_the_flatpak_hidden_and_a_refusal_is_off() {
    let dir = std::env::temp_dir().join(format!("fastrsc-gui-test-bus-{}", std::process::id()));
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

    i_slint_backend_testing::init_integration_test_with_mock_time();
    let home = dir.join("home");
    let o = fastrsc_gui::options::parse(&["--home".into(), home.to_string_lossy().into_owned()]).unwrap();
    let places = fastrsc_cli::places::Places::current(Some(&home));
    let token = Arc::new(MachineToken::load(&fastrsc_cli::token::file(None, &places.folders)).unwrap());
    let a = App::new(o, places, token);
    fastrsc_gui::set_app(Some(a.clone()));
    a.borrow_mut().login = Item::Portal;
    app::settings_window(&a);
    let sw = a.borrow().settings_window.as_ref().unwrap().clone_strong();
    assert!(sw.get_login_buttons(), "the portal cannot be asked: Turn on and Turn off, no box");
    assert_eq!(sw.get_login_note(), "");

    press(&sw, "Turn on");
    assert!(sw.get_login_note().starts_with("The system could not be asked: "), "no portal: {}", sw.get_login_note());
    assert!(sw.get_login_note_failed());
    let hidden = vec!["fastrsc-launcher".to_string(), "--hidden".to_string()];
    for (response, said) in [(0, "granted"), (1, "refused")] {
        let asked = Arc::new(Mutex::new(Vec::new()));
        let served = zbus::blocking::connection::Builder::session()
            .unwrap()
            .name("org.freedesktop.portal.Desktop")
            .unwrap()
            .serve_at("/org/freedesktop/portal/desktop", Background { response, asked: asked.clone() })
            .unwrap()
            .build()
            .unwrap();
        press(&sw, "Turn on");
        let (on, failed) = if response == 0 { (login::TURNED_ON, false) } else { (login::NOT_ALLOWED, true) };
        assert_eq!((sw.get_login_note().as_str(), sw.get_login_note_failed()), (on, failed), "{}", said);
        press(&sw, "Turn off");
        assert_eq!(sw.get_login_note(), login::TURNED_OFF, "{}", said);
        assert_eq!(*asked.lock().unwrap(), vec![(true, hidden.clone()), (false, hidden.clone())], "{}", said);
        drop(served);
    }
    assert!(sw.get_login_buttons());
    let kept = std::fs::read_to_string(home.join("config/settings.properties")).unwrap_or_default();
    assert!(!kept.to_lowercase().contains("login"), "nothing of the answers kept: {}", kept);
    let _ = daemon.kill();
    let _ = daemon.wait();
    let _ = std::fs::remove_dir_all(&dir);
}

/// `button` pressed, and the window's events run until the request's outcome shows, at most 20 s.
fn press(sw: &SettingsWindow, button: &str) {
    ElementHandle::find_by_accessible_label(sw, button).next().unwrap().invoke_accessible_default_action();
    assert_eq!(sw.get_login_note(), "", "{}: the line cleared while the request is out", button);
    fn poll(w: slint::Weak<SettingsWindow>, until: Instant) {
        slint::invoke_from_event_loop(move || {
            if w.upgrade().is_none_or(|w| !w.get_login_note().is_empty()) || Instant::now() > until {
                slint::quit_event_loop().unwrap();
            } else {
                poll(w, until);
            }
        })
        .unwrap();
    }
    poll(sw.as_weak(), Instant::now() + Duration::from_secs(20));
    slint::run_event_loop_until_quit().unwrap();
}
