//! The Bots entry on Slint's testing backend: offered where the release has the bot engine, its panel as the engine's
//! bots make it (Stopped, Running · N bots, Update ready and out of date with Restart bots), the selected character's bot
//! with its script picked and Run or Stop, Run and Stop through the engine's control port, and Sign out's question
//! while bots run here. One test function, as the backend is set up once a process.

use fastrsc_gui::Shared;
use fastrsc_gui::app::{self, App};
use fastrsc_gui::bots::{Bot, Listing};
use fastrsc_gui::tunnel::State;
use i_slint_backend_testing::ElementHandle;
use slint::{ComponentHandle, Model};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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

fn signed_in() -> State {
    State::parse(
        r#"{"version":3,"signedIn":true,"code":null,"read":true,"realms":[{"realm":"kimchi","label":"Kimchi","authenticClients":false}],"worlds":[{"world":1,"realm":"kimchi","name":"Kimchi 1","live":true,"players":12,"full":false},{"world":2,"realm":"kimchi","name":"Kimchi 2","live":true,"players":3,"full":false}],"me":{"user":{"name":"Ann"},"session":{"label":"x"},"characters":[{"account":"Wren","realm":"kimchi","combatLevel":3,"totalLevel":30,"online":null},{"account":"Alice","realm":"kimchi","combatLevel":3,"totalLevel":30,"online":null}],"worlds":[{"world":1,"realm":"kimchi","link":"wss://w/ws/k"},{"world":2,"realm":"kimchi","link":"wss://w/ws/k"}]},"ports":{"kimchi":43595},"portFailures":{},"games":0}"#,
    )
    .unwrap()
}

/// A release of IdleRSC and, with `engine`, the bot engine at that version and the walker.
fn release(engine: Option<&str>) -> fastrsc_cli::release::Release {
    let z = "0".repeat(64);
    let mut clients = vec![format!(
        r#"{{"id":"idlersc","name":"IdleRSC","version":"v1","main":"IdleRSC.jar","realms":[],"artifacts":[{{"asset":"idlersc.zip","sha256":"{z}","size":1}}]}}"#
    )];
    if let Some(v) = engine {
        clients.push(format!(
            r#"{{"id":"bots","name":"Bots","version":"{v}","main":"fastrsc-bots","realms":["self-hosted"],"artifacts":[{{"asset":"fastrsc-bots.zip","sha256":"{z}","size":1}}]}}"#
        ));
        clients.push(format!(
            r#"{{"id":"walker","name":"Walker","version":"{v}","main":"walker.zip","realms":["self-hosted"],"artifacts":[{{"asset":"walker.zip","sha256":"{z}","size":1}}]}}"#
        ));
    }
    let j = format!(r#"{{"format":1,"serial":1,"tag":"v1","runtimes":[],"clients":[{}]}}"#, clients.join(","));
    fastrsc_cli::release::parse(&fastrsc_cli::json::object(&j).unwrap()).unwrap()
}

fn bot(character: &str, script: &str, state: &str, why: &str, status: Option<&str>) -> Bot {
    Bot {
        character: character.into(),
        realm: "kimchi".into(),
        world: 1,
        script: script.into(),
        running: state != "stopped",
        state: state.into(),
        why: why.into(),
        status: status.map(Into::into),
    }
}

fn shown(a: &Shared) -> (String, bool, String, String) {
    let m = a.borrow().main.clone_strong();
    let button = ElementHandle::find_by_accessible_label(&m, "Stop").next().map(|_| "Stop").unwrap_or("Run");
    (m.get_engine_line().to_string(), m.get_restart_shown(), m.get_bot_line().to_string(), button.to_string())
}

fn picked(a: &Shared) -> String {
    let m = a.borrow().main.clone_strong();
    m.get_scripts().row_data(m.get_script_current() as usize).map(|c| c.value.to_string()).unwrap_or_default()
}

/// A bot engine's control port on loopback, recorded in `data` as the engine records itself: each request's line and
/// body kept, `GET /bots` answered `bots`.
fn engine(data: &Path, bots: &str) -> Arc<Mutex<Vec<(String, String)>>> {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = seen.clone();
    let bots = bots.to_string();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let mut head = Vec::new();
            let mut b = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") && s.read(&mut b).map(|n| n == 1).unwrap_or(false) {
                head.push(b[0]);
            }
            let head = String::from_utf8_lossy(&head).into_owned();
            let length = head
                .lines()
                .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap()))
                .unwrap_or(0usize);
            let mut body = vec![0u8; length];
            s.read_exact(&mut body).unwrap();
            let line = head.lines().next().unwrap_or("").to_string();
            let json = if line.starts_with("GET /bots ") { bots.clone() } else { "{}".into() };
            if !line.starts_with("GET ") {
                kept.lock().unwrap().push((line, String::from_utf8(body).unwrap()));
            }
            let _ = s.write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                    json.len(),
                    json
                )
                .as_bytes(),
            );
        }
    });
    std::fs::create_dir_all(data).unwrap();
    std::fs::write(
        data.join("engine.properties"),
        format!("pid={}\nport={}\nsecret=s3cret\n", std::process::id(), port),
    )
    .unwrap();
    seen
}

/// The window's events run until `done`, at most 20 s.
fn until(done: fn(&Shared) -> bool) {
    fn poll(done: fn(&Shared) -> bool, end: Instant) {
        slint::invoke_from_event_loop(move || {
            let mut finished = Instant::now() > end;
            fastrsc_gui::with_app(|a| finished |= done(a));
            if finished {
                slint::quit_event_loop().unwrap();
            } else {
                poll(done, end);
            }
        })
        .unwrap();
    }
    poll(done, Instant::now() + Duration::from_secs(20));
    slint::run_event_loop_until_quit().unwrap();
}

#[test]
fn the_bots_entry() {
    i_slint_backend_testing::init_integration_test_with_mock_time();
    let home = temp("bots");
    let a = app(&home);
    let main = a.borrow().main.clone_strong();
    let lab = a.borrow().places.folders.join("lab");
    a.borrow_mut().apply(signed_in());
    let clients = || main.get_clients().iter().map(|c| c.shown.to_string()).collect::<Vec<_>>();

    // A release with no bot engine: no Bots.
    {
        let mut b = a.borrow_mut();
        b.release = Some(release(None));
        b.show_directory();
    }
    assert_eq!(clients(), vec!["IdleRSC", "Custom"]);
    // With it: Bots before Custom, the panel off until it is chosen.
    {
        let mut b = a.borrow_mut();
        b.release = Some(release(Some("v1.5.0")));
        b.show_directory();
    }
    assert_eq!(clients(), vec!["IdleRSC", "Bots", "Custom"]);
    assert!(!main.get_bots());
    assert!(!lab.exists(), "made on first use");
    main.set_client_current(1);
    main.invoke_client_chosen(1);
    assert!(main.get_bots());
    assert_eq!(a.borrow().settings.get("client.kimchi"), Some("bots"));

    // Chosen, the scripts folder is made with its starters, which the picker offers after the examples, one of the
    // user's picked; no engine runs.
    assert!(lab.join("woodcutter.ts").is_file());
    let scripts = || main.get_scripts().iter().map(|c| c.shown.to_string()).collect::<Vec<_>>();
    let examples: Vec<String> =
        fastrsc_cli::lab::examples().iter().map(|e| e.trim_end_matches(".ts").to_string()).collect();
    let with_examples =
        |mine: &[&str]| examples.iter().cloned().chain(mine.iter().map(|m| m.to_string())).collect::<Vec<_>>();
    assert_eq!(scripts(), with_examples(&["miner", "woodcutter"]));
    assert!(!picked(&a).starts_with("examples/"), "{}", picked(&a));
    assert!(ElementHandle::find_by_accessible_label(&main, "Copy to my scripts").next().is_none());
    assert_eq!(shown(&a), ("Stopped".into(), false, "".into(), "Run".into()));
    for b in ["Open bots page", "Edit scripts", "Run", "Folder", "Script"] {
        assert!(ElementHandle::find_by_accessible_label(&main, b).next().is_some(), "{}", b);
    }
    assert!(ElementHandle::find_by_accessible_label(&main, "Play").next().is_none());
    assert!(ElementHandle::find_by_accessible_label(&main, "Restart bots").next().is_none());

    // The engine runs Wren's bot and Alice's: the selected character's bot, its own script picked.
    std::fs::create_dir_all(lab.join("lib")).unwrap();
    std::fs::write(lab.join("lib/miner.ts"), "").unwrap();
    let running = fastrsc_cli::running::Running { pid: std::process::id(), port: 1, secret: "s".into() };
    let wren = bot("Wren", "woodcutter.ts", "running", "", Some("Chopping willows"));
    let alice = bot("Alice", "lib/miner.ts", "waiting", "connection lost: again in 4 s", None);
    let at = |version: &str, outdated: bool, bots: Vec<Bot>| {
        Some((running.clone(), Listing { version: version.into(), outdated, bots, sync: None }))
    };
    a.borrow_mut().engine_heard(at("1.5.0", false, vec![wren.clone(), alice.clone()]));
    assert_eq!(scripts(), with_examples(&["lib/miner", "miner", "woodcutter"]));
    assert_eq!(a.borrow().names[a.borrow().lead as usize], "Wren");
    assert_eq!(
        shown(&a),
        ("Running · 2 bots".into(), false, "Running · woodcutter · Chopping willows".into(), "Stop".into())
    );
    assert_eq!(picked(&a), "woodcutter.ts");
    a.borrow_mut().press(1, false, false);
    assert_eq!(shown(&a).2, "Waiting · lib/miner · connection lost: again in 4 s");
    assert_eq!(picked(&a), "lib/miner.ts");
    // A script picked stays picked as the engine's bots change, and is kept.
    let woodcutter = scripts().iter().position(|s| s == "woodcutter").unwrap() as i32;
    main.set_script_current(woodcutter);
    main.invoke_script_chosen(woodcutter);
    a.borrow_mut().engine_heard(at(
        "1.5.0",
        false,
        vec![wren.clone(), bot("Alice", "lib/miner.ts", "running", "", None)],
    ));
    assert_eq!(picked(&a), "woodcutter.ts");
    assert_eq!(a.borrow().settings.get("bots.script"), Some("woodcutter.ts"));

    // A newer engine in the release: Update ready, Restart bots; and one a server refused.
    {
        let mut b = a.borrow_mut();
        b.release = Some(release(Some("v1.6.0")));
        b.show_directory();
    }
    assert_eq!(shown(&a).0, "Update ready");
    assert!(shown(&a).1);
    assert!(ElementHandle::find_by_accessible_label(&main, "Restart bots").next().is_some());
    a.borrow_mut().engine_heard(at("1.6.0", false, vec![wren.clone()]));
    assert_eq!((shown(&a).0.as_str(), shown(&a).1), ("Running · 1 bot", false));
    let mut halted = bot("Wren", "woodcutter.ts", "stopped", "This bot engine is out of date", None);
    halted.running = true;
    a.borrow_mut().engine_heard(at("1.6.0", true, vec![halted]));
    a.borrow_mut().press(0, false, false);
    assert_eq!(
        shown(&a),
        (
            "This bot engine is out of date".into(),
            true,
            "Stopped · This bot engine is out of date".into(),
            "Run".into()
        )
    );

    // Sign out asks while bots run here, and only then.
    a.borrow_mut().engine_heard(at("1.6.0", false, vec![wren.clone(), alice.clone()]));
    main.invoke_sign_out();
    let confirm = a.borrow().confirm.as_ref().map(|c| c.clone_strong()).expect("a question");
    assert_eq!(confirm.get_question(), "This also stops 2 bots running on this machine.");
    assert_eq!((confirm.get_caption().as_str(), confirm.get_yes().as_str()), ("Sign out", "Sign out"));
    confirm.invoke_answer(false);
    assert!(a.borrow().confirm.is_none());
    a.borrow_mut().engine_heard(None);
    assert_eq!(shown(&a), ("Stopped".into(), false, "".into(), "Run".into()));
    main.invoke_sign_out();
    assert!(a.borrow().confirm.is_none(), "no bots, no question");

    // Run and Stop through the engine's control port: the character's world (the launcher's choice for default), its
    // realm and the script picked.
    let data = a.borrow().places.data.clone();
    let seen = engine(
        &data,
        r#"{"version":"1.6.0","outdated":false,"bots":[{"character":"Wren","realm":"kimchi","world":1,"script":"woodcutter.ts","running":true,"state":"starting","why":""}]}"#,
    );
    a.borrow_mut().characters.write("Alice", "kimchi", "2").unwrap();
    a.borrow_mut().show_directory();
    a.borrow_mut().press(1, false, false);
    let miner = scripts().iter().position(|s| s == "lib/miner").unwrap() as i32;
    main.set_script_current(miner);
    main.invoke_script_chosen(miner);
    main.invoke_run_bot();
    assert!(!main.get_bots_enabled(), "off while the engine is asked");
    until(|a| a.borrow().main.get_bots_enabled());
    a.borrow_mut().press(0, false, false);
    assert_eq!(shown(&a), ("Running · 1 bot".into(), false, "Starting · woodcutter".into(), "Stop".into()));
    main.invoke_stop_bot();
    until(|a| a.borrow().main.get_bots_enabled());
    let seen = seen.lock().unwrap().clone();
    let bodies: Vec<(String, fastrsc_cli::json::Map)> =
        seen.into_iter().map(|(l, b)| (l, fastrsc_cli::json::object(&b).unwrap())).collect();
    assert_eq!(bodies.len(), 2, "{:?}", bodies);
    assert_eq!(bodies[0].0, "POST /bots/run HTTP/1.1");
    let run = &bodies[0].1;
    assert_eq!(
        (run.string("character"), run.string("realm"), run.number("world"), run.string("script")),
        (Ok("Alice".into()), Ok("kimchi".into()), Ok(2), Ok("lib/miner.ts".into()))
    );
    assert_eq!(bodies[1].0, "POST /bots/stop HTTP/1.1");
    assert_eq!(bodies[1].1.string("character"), Ok("Wren".into()));
    assert_eq!(main.get_status(), " ", "nothing failed");
    let _ = std::fs::remove_dir_all(&home);
}
