//! The window on Slint's testing backend: each screen as the tunnel's state makes it, driven by clicks and keys as a
//! player drives it. One test function, as the backend is set up once a process.

use fastrsc_gui::app::{self, App};
use fastrsc_gui::tunnel::State;
use fastrsc_gui::{Focus, Shared};
use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, Model, SharedString};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("fastrsc-gui-test-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn app(home: &Path) -> Shared {
    let o = fastrsc_gui::options::parse(&["--home".into(), home.to_string_lossy().into_owned()]).unwrap();
    let places = fastrsc_cli::places::Places::current(Some(home));
    let token = Arc::new(
        fastrsc_cli::token::MachineToken::load(&fastrsc_cli::token::file(None, &places.folders)).expect("a token"),
    );
    let a = App::new(o, places, token);
    fastrsc_gui::set_app(Some(a.clone()));
    app::wire(&a);
    a.borrow_mut().shown_main = true;
    a.borrow().main.show().unwrap();
    a
}

const REALMS: &str = r#""realms":[{"realm":"kimchi","label":"Kimchi","authenticClients":false},{"realm":"radium","label":"Radium","authenticClients":true}]"#;
const WORLDS: &str = r#""worlds":[{"world":1,"realm":"kimchi","name":"Kimchi 1","live":true,"players":1204,"full":false},{"world":2,"realm":"kimchi","name":"Kimchi 2","live":true,"players":87,"full":false},{"world":1,"realm":"radium","name":"Radium 1","live":true,"players":300,"full":true}]"#;

fn signed_out(version: i64, code: Option<&str>) -> State {
    State::parse(&format!(
        r#"{{"version":{},"signedIn":false,"code":{},"read":true,{},{},"me":null,"ports":{{"kimchi":43595,"radium":43594}},"portFailures":{{}},"games":0}}"#,
        version,
        code.map(|c| format!("\"{}\"", c)).unwrap_or("null".into()),
        REALMS,
        WORLDS
    ))
    .unwrap()
}

fn signed_in(version: i64, names: &[&str], games: i64) -> State {
    let chars: Vec<String> = names
        .iter()
        .map(|n| {
            format!(
                r#"{{"account":"{}","realm":"kimchi","combatLevel":3,"totalLevel":30,"online":{}}}"#,
                n,
                if *n == "Wren" { "2" } else { "null" }
            )
        })
        .collect();
    State::parse(&format!(
        r#"{{"version":{},"signedIn":true,"code":null,"read":true,{},{},"me":{{"user":{{"name":"Ann"}},"session":{{"label":"x"}},"characters":[{}],"worlds":[{{"world":1,"realm":"kimchi","link":"wss://w/ws/k"}},{{"world":2,"realm":"kimchi","link":"wss://w/ws/k"}},{{"world":1,"realm":"radium","link":"wss://w/ws/r"}}]}},"ports":{{"kimchi":43595,"radium":43594}},"portFailures":{{}},"games":{}}}"#,
        version,
        REALMS,
        WORLDS,
        chars.join(","),
        games
    ))
    .unwrap()
}

/// Two places the same to a hundredth of a pixel: a layout's sums round differently.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

/// The least width the window takes, as it gives it to the system.
fn least_width(w: &slint::Window) -> f32 {
    use i_slint_core::layout::Orientation;
    let c = i_slint_core::window::WindowInner::from_pub(w).component();
    i_slint_core::item_tree::ItemTreeRc::borrow_pin(&c).as_ref().layout_info(Orientation::Horizontal).min as f32
}

fn find(w: &impl ComponentHandle, label: &str) -> ElementHandle {
    ElementHandle::find_by_accessible_label(w, label).next().unwrap_or_else(|| panic!("no element labelled {:?}", label))
}


fn key(w: &slint::Window, text: impl Into<SharedString>) {
    let text = text.into();
    w.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    w.dispatch_event(WindowEvent::KeyReleased { text });
}

/// Each control Tab reaches from where the keyboard is, in order, until it comes round again.
fn tab_order(w: &slint::Window, f: impl Fn() -> String) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for _ in 0..40 {
        key(w, Key::Tab);
        let l = f();
        if out.first() == Some(&l) {
            break;
        }
        out.push(l);
    }
    out
}

fn status(a: &Shared) -> String {
    a.borrow().main.get_status().to_string()
}


fn names(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn clipboard() -> Option<String> {
    i_slint_core::context::with_existing_context(|ctx| {
        ctx.platform().clipboard_text(i_slint_core::platform::Clipboard::DefaultClipboard)
    })
    .ok()
    .flatten()
}

fn rows(a: &Shared) -> Vec<(String, String, String, bool)> {
    a.borrow()
        .main
        .get_rows()
        .iter()
        .map(|r| (r.name.to_string(), r.world.to_string(), r.online.to_string(), r.selected))
        .collect()
}

fn ctrl(w: &slint::Window, text: &str) {
    w.dispatch_event(WindowEvent::KeyPressed { text: Key::Control.into() });
    key(w, text);
    w.dispatch_event(WindowEvent::KeyReleased { text: Key::Control.into() });
}

#[test]
fn the_window() {
    i_slint_backend_testing::init_integration_test_with_mock_time();
    let home = temp("window");
    let a = app(&home);
    let main = a.borrow().main.clone_strong();
    let focus = || main.global::<Focus>().get_label().to_string();
    let w = main.window();

    // Signed out, before a code: its shape dim, Copy off.
    a.borrow_mut().apply(signed_out(1, None));
    assert!(!main.get_signed_in());
    assert!(!main.get_code_shown());
    assert_eq!(find(&main, "Copy").accessible_enabled(), Some(false));

    // The code: shown, Copy on; Tab through the code, Copy and the link.
    a.borrow_mut().apply(signed_out(2, Some("KQ7M-3XWP")));
    assert!(main.get_code_shown());
    assert_eq!(main.get_code(), "KQ7M-3XWP");
    assert_eq!(find(&main, "Copy").accessible_enabled(), Some(true));
    assert_eq!(tab_order(w, focus), names(&["Sign-in code", "Copy", "fastrsc.spud.best/link"]));
    mock_elapsed_time(Duration::from_millis(50));
    let copy_width = find(&main, "Copy").size().width;
    let gap = find(&main, "Copy").absolute_position().x
        - (find(&main, "Sign-in code").absolute_position().x + find(&main, "Sign-in code").size().width);

    // A double click on the code selects it whole, the hyphen too: Ctrl+C copies all of it.
    let code = find(&main, "Sign-in code");
    let at = code.absolute_position();
    let size = code.size();
    let p = slint::LogicalPosition::new(at.x + size.width * 0.2, at.y + size.height / 2.0);
    for _ in 0..2 {
        w.dispatch_event(WindowEvent::PointerMoved { position: p });
        w.dispatch_event(WindowEvent::PointerPressed { position: p, button: PointerEventButton::Left });
        mock_elapsed_time(Duration::from_millis(20));
        w.dispatch_event(WindowEvent::PointerReleased { position: p, button: PointerEventButton::Left });
        mock_elapsed_time(Duration::from_millis(20));
    }
    ctrl(w, "c");
    assert_eq!(clipboard().as_deref(), Some("KQ7M-3XWP"));

    // Copy: the code whole, Copied for a second.
    i_slint_core::context::with_existing_context(|ctx| {
        ctx.platform().set_clipboard_text("", i_slint_core::platform::Clipboard::DefaultClipboard)
    })
    .unwrap();
    find(&main, "Copy").mock_single_click(PointerEventButton::Left);
    assert_eq!(clipboard().as_deref(), Some("KQ7M-3XWP"));
    assert!(ElementHandle::find_by_accessible_label(&main, "Copied").next().is_some());
    mock_elapsed_time(Duration::from_millis(1100));
    assert!(ElementHandle::find_by_accessible_label(&main, "Copied").next().is_none());

    // Signed in: the account, the realms' tabs, the characters, the first standing in for the remembered one.
    a.borrow_mut().apply(signed_in(3, &["Wren", "Alice", "Bob the Bot"], 0));
    assert!(main.get_signed_in());
    assert_eq!(status(&a), app::SIGNED_IN);
    assert_eq!(main.get_account(), "Ann");
    assert_eq!(main.get_realms().iter().map(|r| r.to_string()).collect::<Vec<_>>(), names(&["Kimchi", "Radium"]));
    assert_eq!(main.get_realm(), 0);
    assert_eq!(
        rows(&a),
        vec![
            ("Wren".into(), "Default (1)".into(), "world 2".into(), true),
            ("Alice".into(), "Default (1)".into(), "—".into(), false),
            ("Bob the Bot".into(), "Default (1)".into(), "—".into(), false),
        ]
    );
    {
        let mut b = a.borrow_mut();
        b.release = Some(release());
        b.show_directory();
    }
    // Kimchi's worlds take no authentic client: IdleRSC, then Custom.
    assert_eq!(main.get_clients().iter().map(|c| c.shown.to_string()).collect::<Vec<_>>(), names(&["IdleRSC", "Custom"]));
    main.set_update_shown(true);
    mock_elapsed_time(Duration::from_millis(50));
    let mut order = tab_order(w, focus);
    let k = order.iter().position(|l| l == "Restart to update").unwrap();
    order.rotate_left(k);
    assert_eq!(
        order,
        names(&[
            "Restart to update",
            "Ann",
            "Kimchi",
            "Radium",
            "Search",
            "Characters",
            "World",
            "Set selected",
            "Set all",
            "Client",
            "Folder",
            "Play"
        ])
    );

    // Rows chosen: one, with Ctrl another, the lead remembered.
    a.borrow_mut().press(1, false, false);
    a.borrow_mut().press(2, true, false);
    assert_eq!(rows(&a).iter().map(|r| r.3).collect::<Vec<_>>(), vec![false, true, true]);
    assert_eq!(a.borrow().settings.get("character"), Some("Bob the Bot"));
    let saved = std::fs::read_to_string(home.join("config/settings.properties")).unwrap();
    assert!(saved.contains("character=Bob the Bot"), "{}", saved);
    assert_eq!(a.borrow().selected_names(), "Alice\nBob the Bot");

    // Set selected: World 2 written to both files.
    main.set_world_current(2);
    main.invoke_set_selected();
    let file = |n: &str| std::fs::read_to_string(home.join("FastRSC/Kimchi/characters").join(format!("{}.properties", n)));
    assert!(file("Alice").unwrap().contains("kimchi.world=2") || file("Alice").unwrap().contains("world=2"), "{:?}", file("Alice"));
    assert!(file("Bob the Bot").is_ok());
    assert!(file("Wren").is_err());
    assert_eq!(rows(&a)[1].1, "2    87");

    // Set all: asked first; Cancel writes nothing, Set all writes every row shown.
    main.set_world_current(0);
    main.invoke_set_all();
    let confirm = a.borrow().confirm.as_ref().unwrap().clone_strong();
    assert_eq!(confirm.get_question(), "Set the world of all 3 characters shown to Default (1)?");
    find(&confirm, "Cancel").mock_single_click(PointerEventButton::Left);
    assert!(a.borrow().confirm.is_none());
    assert!(file("Wren").is_err());
    main.invoke_set_all();
    let confirm = a.borrow().confirm.as_ref().unwrap().clone_strong();
    confirm.show().unwrap();
    key(confirm.window(), Key::Escape);
    assert!(a.borrow().confirm.is_none(), "Esc says no");
    assert!(file("Wren").is_err());
    main.invoke_set_all();
    let confirm = a.borrow().confirm.as_ref().unwrap().clone_strong();
    assert_eq!(
        tab_order(confirm.window(), || confirm.global::<Focus>().get_label().to_string()),
        names(&["Set all", "Cancel"])
    );
    find(&confirm, "Set all").mock_single_click(PointerEventButton::Left);
    assert!(file("Wren").unwrap().contains("default"));
    assert_eq!(rows(&a).iter().map(|r| r.1.clone()).collect::<Vec<_>>(), vec!["Default (1)"; 3]);

    // The search: the characters whose name holds it, the selection kept by name.
    main.invoke_search_edited("BOB".into());
    assert_eq!(rows(&a).iter().map(|r| (r.0.clone(), r.3)).collect::<Vec<_>>(), vec![("Bob the Bot".to_string(), true)]);
    main.invoke_search_edited("".into());
    assert_eq!(rows(&a).len(), 3);

    // Custom: what a client of the user's own connects with, Play off.
    main.set_client_current(1);
    main.invoke_client_chosen(1);
    assert!(main.get_custom());
    let d: Vec<(String, String)> = main.get_details().iter().map(|d| (d.name.to_string(), d.shown.to_string())).collect();
    assert_eq!(d[0], ("Host".to_string(), "127.0.0.1".to_string()));
    assert_eq!(d[1], ("Port".to_string(), "43595".to_string()));
    assert_eq!(d[2], ("Username".to_string(), "Bob the Bot".to_string()));
    assert_eq!(d[3].1, a.borrow().token.token());
    assert!(d[5].1.contains('…') && d[5].1.chars().count() == 21);
    assert_eq!(main.invoke_detail(5), fastrsc_cli::tunnel::launcher_keys().modulus.to_string());
    assert_eq!(find(&main, "Play").accessible_enabled(), Some(false));
    // The Copy buttons: each column's on one line, every one as wide as the sign-in code's.
    mock_elapsed_time(Duration::from_millis(50));
    let places = |label: &str| -> Vec<(f32, f32, f32)> {
        ElementHandle::find_by_accessible_label(&main, label)
            .map(|e| (e.absolute_position().x, e.absolute_position().y, e.size().width))
            .collect()
    };
    let copies = places("Copy");
    assert_eq!(copies.len(), 6);
    for (i, c) in copies.iter().enumerate() {
        assert!(near(c.0, copies[i % 2].0), "Copy {} on its column's line: {:?}", i, copies);
        assert!(near(c.2, copy_width), "Copy {} as wide as the others: {:?}", i, copies);
    }
    assert!(copies[1].0 > copies[0].0);
    // The password's eye: in its field, on the keyboard's way; Show and Hide move nothing.
    let eye = places("Show password");
    assert_eq!(eye.len(), 1);
    assert_eq!(find(&main, "Show password").accessible_role(), Some(i_slint_core::items::AccessibleRole::Button));
    find(&main, "Show password").mock_single_click(PointerEventButton::Left);
    mock_elapsed_time(Duration::from_millis(50));
    assert!(main.get_reveal());
    assert_eq!(places("Copy"), copies, "every Copy where it was");
    assert_eq!(places("Hide password"), eye, "the eye where it was");
    find(&main, "Hide password").invoke_accessible_default_action();
    mock_elapsed_time(Duration::from_millis(50));
    assert!(!main.get_reveal());
    assert_eq!(places("Show password"), eye);
    // The window no narrower than the details: at its least width every Copy within the card, as far right as Play at
    // most. Wider, the two of a row stay where they were, the width over after the second.
    let least = least_width(w);
    assert!(least >= 620.0, "{}", least);
    let size = w.size().to_logical(w.scale_factor());
    let between = |c: &[(f32, f32, f32)]| find(&main, "Port").absolute_position().x - (c[0].0 + c[0].2);
    let at = |width: f32| {
        w.set_size(slint::LogicalSize::new(width, size.height));
        mock_elapsed_time(Duration::from_millis(50));
        places("Copy")
    };
    let narrow = at(least);
    let play = find(&main, "Play");
    let right = play.absolute_position().x + play.size().width;
    for c in &narrow {
        assert!(c.0 + c.2 <= right + 0.01, "Copy past Play's edge {} at {}: {:?}", right, least, narrow);
    }
    assert!(between(&narrow) > 0.0, "{:?}", narrow);
    let wide = at(2000.0);
    assert_eq!(wide, at(size.width), "every Copy where it was");
    assert_eq!(wide, narrow, "every Copy where it was at the least width");
    let (w0, n0) = (between(&wide), between(&narrow));
    assert!(near(w0, n0), "the gap between a row's two fixed: {} and {}", w0, n0);
    w.set_size(size);
    mock_elapsed_time(Duration::from_millis(50));
    assert_eq!(a.borrow().settings.get("client.kimchi"), Some("custom"));
    main.set_client_current(0);
    main.invoke_client_chosen(0);
    assert!(!main.get_custom());

    // Restart to update: off while a game is connected through the window's own tunnel.
    a.borrow_mut().apply(signed_in(4, &["Wren", "Alice", "Bob the Bot"], 2));
    assert!(!main.get_update_enabled());
    a.borrow_mut().apply(signed_in(5, &["Wren", "Alice", "Bob the Bot"], 0));
    assert!(main.get_update_enabled());

    // The website's failure said until it is read again; the tunnel's end until its next word.
    let mut s = signed_in(6, &["Wren", "Alice", "Bob the Bot"], 0);
    s.site_failure = Some("The website cannot be reached.".into());
    a.borrow_mut().apply(s);
    assert_eq!(status(&a), "The website cannot be reached.");
    assert!(main.get_status_danger());
    a.borrow_mut().apply(signed_in(7, &["Wren", "Alice", "Bob the Bot"], 0));
    assert_eq!(status(&a), " ");

    // The settings: the token, each realm's port, Start at login, the version and Licences; a port refused, then saved.
    // Start at login on an autostart entry of the test's own, never the system's.
    let entry = fastrsc_cli::login_item::FileEntry::Autostart(home.join("autostart/io.github.fastrsc.Launcher.desktop"));
    a.borrow_mut().login = fastrsc_gui::login::Item::File(entry.clone());
    app::settings_window(&a);
    let sw = a.borrow().settings_window.as_ref().unwrap().clone_strong();
    assert_eq!(
        tab_order(sw.window(), || sw.global::<Focus>().get_label().to_string()),
        names(&[
            "Machine token", "Copy", "Regenerate", "Radium port", "Kimchi port", "Start at login", "Licences", "Save",
        ])
    );
    assert!(!sw.get_start_at_login());
    find(&sw, "Start at login").invoke_accessible_default_action();
    assert!(sw.get_start_at_login());
    let own = fastrsc_gui::login::own();
    assert!(entry.starts(&own), "the entry starts this program: {:?}", entry.program());
    let written = std::fs::read_to_string(entry.file()).unwrap();
    assert!(written.contains(" --hidden\n"), "{}", written);
    find(&sw, "Start at login").invoke_accessible_default_action();
    assert!(!sw.get_start_at_login());
    assert!(!entry.file().exists());
    assert_eq!(sw.get_login_note(), "");
    // What the system has, read each time the settings open: an entry made elsewhere shows.
    entry.write(&own).unwrap();
    sw.hide().unwrap();
    app::settings_window(&a);
    let sw = a.borrow().settings_window.as_ref().unwrap().clone_strong();
    assert!(sw.get_start_at_login());
    assert!(!sw.get_login_buttons());
    entry.remove().unwrap();
    // Where the system cannot say (a LaunchAgent the user may have turned off in System Settings): Turn on and Turn
    // off, each saying what came of it.
    let agent = fastrsc_cli::login_item::FileEntry::LaunchAgent(home.join("LaunchAgents/io.github.fastrsc.Launcher.plist"));
    a.borrow_mut().login = fastrsc_gui::login::Item::File(agent.clone());
    sw.hide().unwrap();
    app::settings_window(&a);
    let sw = a.borrow().settings_window.as_ref().unwrap().clone_strong();
    assert!(sw.get_login_buttons());
    assert_eq!(
        tab_order(sw.window(), || sw.global::<Focus>().get_label().to_string()),
        names(&[
            "Machine token", "Copy", "Regenerate", "Radium port", "Kimchi port", "Turn on", "Turn off", "Licences", "Save",
        ])
    );
    assert_eq!(sw.get_login_note(), "");
    find(&sw, "Turn on").invoke_accessible_default_action();
    assert_eq!(sw.get_login_note(), fastrsc_gui::login::TURNED_ON);
    assert!(!sw.get_login_note_failed());
    assert!(agent.starts(&own));
    find(&sw, "Turn off").invoke_accessible_default_action();
    assert_eq!(sw.get_login_note(), fastrsc_gui::login::TURNED_OFF);
    assert!(!agent.file().exists());
    mock_elapsed_time(Duration::from_millis(50));
    // The field, not its label before it.
    let token = ElementHandle::find_by_accessible_label(&sw, "Machine token")
        .max_by(|a, b| a.absolute_position().x.total_cmp(&b.absolute_position().x))
        .unwrap();
    let copy = find(&sw, "Copy");
    assert!(near(copy.size().width, copy_width), "the token's Copy as wide as every other");
    // The field's edge is its text's, 6px of padding and its 1px line on.
    let edge = token.absolute_position().x + token.size().width + 7.0;
    assert!(near(copy.absolute_position().x - edge, gap), "as far from its value: {} and {}", copy.absolute_position().x - edge, gap);
    assert_eq!(sw.get_version(), fastrsc_cli::VERSION);
    assert_eq!(sw.get_token(), a.borrow().token.token());
    let ports = |r: &str, k: &str| {
        slint::ModelRc::new(slint::VecModel::from(vec![
            fastrsc_gui::PortRow { label: "Radium port".into(), port: r.into() },
            fastrsc_gui::PortRow { label: "Kimchi port".into(), port: k.into() },
        ]))
    };
    sw.invoke_save(ports("43594", "70000"));
    assert_eq!(status(&a), "Kimchi's port is a number from 1 to 65535.");
    assert!(sw.window().is_visible());
    sw.invoke_save(ports("43594", "47000"));
    assert!(!sw.window().is_visible());
    let saved = std::fs::read_to_string(home.join("config/settings.properties")).unwrap();
    assert!(saved.contains("port.kimchi=47000") && saved.contains("port.radium=43594"), "{}", saved);

    // Signed out by the website: the sign-in screen and its new code.
    a.borrow_mut().apply(signed_out(8, Some("ZZZZ-YYYY")));
    assert!(!main.get_signed_in());
    assert!(main.get_code_shown());
    assert_eq!(main.get_code(), "ZZZZ-YYYY");

    // The move into Applications offered: Not now, the default, Esc and the dialog closed each go on with the start.
    static WENT_ON: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    fn go(_: &Shared) {
        WENT_ON.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
    let went_on = || WENT_ON.load(std::sync::atomic::Ordering::SeqCst);
    let program = PathBuf::from("/Users/ann/Downloads/FastRSC.app/Contents/MacOS/FastRSC");
    fastrsc_gui::move_offer::ask(&a, program.clone(), go);
    let offer = a.borrow().confirm.as_ref().unwrap().clone_strong();
    assert_eq!(offer.get_question(), "Move FastRSC to Applications?");
    assert_eq!(
        tab_order(offer.window(), || offer.global::<Focus>().get_label().to_string()),
        names(&["Move", "Not now"])
    );
    assert_eq!(went_on(), 0, "the start waits for the answer");
    find(&offer, "Not now").mock_single_click(PointerEventButton::Left);
    assert!(a.borrow().confirm.is_none());
    assert_eq!(went_on(), 1);
    fastrsc_gui::move_offer::ask(&a, program.clone(), go);
    let offer = a.borrow().confirm.as_ref().unwrap().clone_strong();
    offer.show().unwrap();
    key(offer.window(), Key::Escape);
    assert_eq!(went_on(), 2, "Esc says Not now");
    fastrsc_gui::move_offer::ask(&a, program, go);
    let offer = a.borrow().confirm.as_ref().unwrap().clone_strong();
    offer.window().dispatch_event(WindowEvent::CloseRequested);
    assert!(a.borrow().confirm.is_none());
    assert_eq!(went_on(), 3, "the dialog closed says Not now");

    // A start in the tray (`--hidden`): its splash unseen until the user asks for the window, a failed start too, which
    // then shows what failed.
    let tray = |name: &str| {
        let h = temp(name);
        let o = fastrsc_gui::options::parse(&["--home".into(), h.to_string_lossy().into_owned(), "--hidden".into()])
            .unwrap();
        let places = fastrsc_cli::places::Places::current(Some(&h));
        let token = Arc::new(fastrsc_cli::token::MachineToken::load(&fastrsc_cli::token::file(None, &places.folders)).unwrap());
        (App::new(o, places, token), h)
    };
    let splash_seen = |t: &Shared| t.borrow().splash.as_ref().unwrap().window().is_visible();
    let (t, h) = tray("hidden-asked");
    assert!(t.borrow().hidden.get());
    assert!(!splash_seen(&t));
    app::reopen(&t);
    assert!(splash_seen(&t));
    assert!(!t.borrow().hidden.get());
    let _ = std::fs::remove_dir_all(&h);
    let (t, h) = tray("hidden-failed");
    let failed = "No release of the launcher could be read: offline";
    fastrsc_gui::start::splash_fail(&t.borrow(), failed);
    assert!(!splash_seen(&t));
    assert!(t.borrow().hidden.get());
    assert_eq!(t.borrow().retry_in.get(), 2 * fastrsc_gui::start::RETRY_FIRST, "tried again later, then later still");
    app::reopen(&t);
    assert!(splash_seen(&t));
    let s = t.borrow().splash.as_ref().unwrap().clone_strong();
    assert!(s.get_failed());
    assert_eq!(s.get_line(), failed);
    let _ = std::fs::remove_dir_all(&h);
    // A start found to be at login (macOS's login item, no arguments): the splash hidden, the move not now.
    let h = temp("login-launch");
    let o = fastrsc_gui::options::parse(&["--home".into(), h.to_string_lossy().into_owned()]).unwrap();
    let places = fastrsc_cli::places::Places::current(Some(&h));
    let token = Arc::new(fastrsc_cli::token::MachineToken::load(&fastrsc_cli::token::file(None, &places.folders)).unwrap());
    let t = App::new(o, places, token);
    t.borrow().splash.as_ref().unwrap().show().unwrap();
    fastrsc_gui::move_offer::ask(&t, PathBuf::from("/Users/ann/Downloads/FastRSC.app/Contents/MacOS/FastRSC"), go);
    let before = went_on();
    app::unseen(&t);
    assert!(t.borrow().hidden.get());
    assert!(!splash_seen(&t));
    assert!(t.borrow().confirm.is_none());
    assert_eq!(went_on(), before + 1, "the start goes on");
    let _ = std::fs::remove_dir_all(&h);

    let _ = std::fs::remove_dir_all(&home);
}

fn release() -> fastrsc_cli::release::Release {
    let zero = "0".repeat(64);
    let j = format!(
        r#"{{"format":1,"serial":1,"tag":"v1","runtimes":[],"clients":[{{"id":"idlersc","name":"IdleRSC","version":"1","main":"IdleRSC.jar","realms":[],"artifacts":[{{"asset":"idlersc.zip","sha256":"{z}","size":1}}]}},{{"id":"rsc-c","name":"rsc-c","version":"1","main":"rsc-c","realms":["authentic"],"artifacts":[{{"asset":"rsc-c.zip","sha256":"{z}","size":1}}]}}]}}"#,
        z = zero
    );
    fastrsc_cli::release::parse(&fastrsc_cli::json::object(&j).unwrap()).unwrap()
}
