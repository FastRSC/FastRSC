use super::*;
use crate::clients::tests::{artifact, client, serve, temp, zip};
use fastrsc_cli::site::SiteApi;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

fn bot(character: &str, state: &str, why: &str, status: Option<&str>) -> Bot {
    Bot {
        character: character.into(),
        realm: "kimchi".into(),
        world: 1,
        script: "woodcutter.ts".into(),
        running: state != "stopped",
        state: state.into(),
        why: why.into(),
        status: status.map(Into::into),
    }
}

fn listing(version: &str, outdated: bool, bots: Vec<Bot>) -> Listing {
    Listing { version: version.into(), outdated, bots, sync: None }
}

#[test]
fn the_engines_bots_are_read_as_its_control_port_gives_them() {
    let l = Listing::parse(
        r#"{"version":"1.4.0","outdated":false,"bots":[{"character":"Wren","realm":"kimchi","world":2,"script":"lib/chop.ts","running":true,"state":"running","why":"","status":"Chopping willows"},{"character":"Ash","realm":"radium","world":1,"script":"miner.ts","running":false,"state":"stopped","why":"kicked"}]}"#,
    )
    .unwrap();
    assert_eq!(l.version, "1.4.0");
    assert!(!l.outdated);
    assert_eq!(
        l.bots[0],
        Bot {
            character: "Wren".into(),
            realm: "kimchi".into(),
            world: 2,
            script: "lib/chop.ts".into(),
            running: true,
            state: "running".into(),
            why: "".into(),
            status: Some("Chopping willows".into()),
        }
    );
    assert_eq!(l.bots[1].status, None);
    assert_eq!(l.at_work(), 1);
    assert_eq!(l.bot("wren", "Kimchi").map(|b| b.world), Some(2));
    assert_eq!(l.bot("Wren", "radium"), None);
    assert!(Listing::parse(r#"{"bots":[{"character":"Wren"}]}"#).is_err());
}

#[test]
fn the_engine_is_stopped_starting_running_with_its_bots_an_update_or_out_of_date() {
    let two = listing(
        "1.4.0",
        false,
        vec![bot("A", "running", "", None), bot("B", "waiting", "x", None), bot("C", "stopped", "", None)],
    );
    assert_eq!(Engine::of(None, false, Some("1.4.0")), Engine::Stopped);
    assert_eq!(Engine::of(None, true, Some("1.4.0")), Engine::Starting);
    assert_eq!(Engine::of(Some(&two), true, Some("1.5.0")), Engine::Starting, "restarting");
    assert_eq!(Engine::of(Some(&two), false, Some("1.4.0")), Engine::Running(2));
    assert_eq!(Engine::of(Some(&two), false, None), Engine::Running(2), "no release's engine to update to");
    assert_eq!(Engine::of(Some(&two), false, Some("1.3.9")), Engine::Running(2), "an older release's");
    assert_eq!(Engine::of(Some(&two), false, Some("1.5.0")), Engine::UpdateReady);
    let refused = listing("1.4.0", true, vec![]);
    assert_eq!(Engine::of(Some(&refused), false, Some("1.5.0")), Engine::OutOfDate);
    assert_eq!(Engine::of(Some(&refused), false, Some("1.4.0")), Engine::OutOfDate);

    let lines: Vec<(String, bool)> = [
        Engine::Stopped,
        Engine::Starting,
        Engine::Running(0),
        Engine::Running(1),
        Engine::Running(1200),
        Engine::UpdateReady,
        Engine::OutOfDate,
    ]
    .iter()
    .map(|e| (e.line(), e.restart()))
    .collect();
    assert_eq!(
        lines,
        vec![
            ("Stopped".into(), false),
            ("Starting…".into(), false),
            ("Running · 0 bots".into(), false),
            ("Running · 1 bot".into(), false),
            ("Running · 1,200 bots".into(), false),
            ("Update ready".into(), true),
            ("This bot engine is out of date".into(), true),
        ]
    );
}

#[test]
fn the_release_offers_bots_with_the_engine_and_the_walker_for_this_system() {
    let mut engine = client("bots", "Bots", None, "fastrsc-bots", None, false, None, None, None);
    engine.version = "v1.5.0".into();
    let mut walker = client("walker", "Walker", None, "walker.zip", None, false, None, None, None);
    walker.artifacts = vec![artifact("walker.zip", b"w")];
    let mut r = Release {
        format: 1,
        serial: 1,
        tag: "v1.5.0".into(),
        launcher: None,
        runtimes: vec![],
        clients: vec![engine, walker],
    };
    assert!(!offered(Some(&r), "linux", "x64"), "no engine for this system");
    let mut linux = artifact("fastrsc-bots-linux-x64.zip", b"e");
    (linux.os, linux.arch) = ("linux".into(), "x64".into());
    r.clients[0].artifacts = vec![linux];
    assert!(offered(Some(&r), "linux", "x64"));
    assert!(!offered(Some(&r), "windows", "x64"));
    assert!(!offered(None, "linux", "x64"));
    assert_eq!(release_version(Some(&r)).as_deref(), Some("1.5.0"));
    r.clients.remove(1);
    assert!(!offered(Some(&r), "linux", "x64"), "no walker");
}

#[test]
fn the_selected_characters_bot_is_one_line_and_its_button_stop_while_it_runs() {
    assert_eq!(bot_line(None), "");
    assert_eq!(bot_line(Some(&bot("W", "starting", "", None))), "Starting · woodcutter");
    assert_eq!(bot_line(Some(&bot("W", "running", "", None))), "Running · woodcutter");
    assert_eq!(
        bot_line(Some(&bot("W", "running", "", Some("Chopping willows")))),
        "Running · woodcutter · Chopping willows"
    );
    assert_eq!(
        bot_line(Some(&bot("W", "waiting", "connection lost: again in 4 s", None))),
        "Waiting · woodcutter · connection lost: again in 4 s"
    );
    assert_eq!(bot_line(Some(&bot("W", "stopped", "stopped", None))), "Stopped");
    assert_eq!(bot_line(Some(&bot("W", "stopped", "", None))), "Stopped");
    assert_eq!(bot_line(Some(&bot("W", "stopped", "kicked", None))), "Stopped · kicked");
    assert!(!stoppable(None));
    assert!(stoppable(Some(&bot("W", "running", "", None))));
    assert!(stoppable(Some(&bot("W", "waiting", "", None))));
    assert!(!stoppable(Some(&bot("W", "stopped", "", None))));
    let mut halted = bot("W", "stopped", "This bot engine is out of date", None);
    halted.running = true;
    assert!(!stoppable(Some(&halted)), "stopped, wanted running for the next engine: Run");
}

#[test]
fn sign_out_asks_only_while_bots_run_here() {
    assert_eq!(sign_out_question(0), None);
    assert_eq!(sign_out_question(1).as_deref(), Some("This also stops 1 bot running on this machine."));
    assert_eq!(sign_out_question(12).as_deref(), Some("This also stops 12 bots running on this machine."));
}

#[test]
fn the_scripts_folder_is_made_once_as_the_engine_lays_it_out_and_its_scripts_listed_after_the_examples() {
    let dir = temp("lab");
    let lab = dir.join("lab");
    assert_eq!(scripts(&lab), Vec::<String>::new(), "none yet");
    assert_eq!(make_lab(&lab), Ok(true));
    for (name, text) in fastrsc_cli::lab::STARTERS {
        assert_eq!(std::fs::read_to_string(lab.join(name)).unwrap(), *text);
    }
    assert!(lab.join(".fastrsc/types/bot.d.ts").is_file() && lab.join("tsconfig.json").is_file());
    std::fs::write(lab.join("woodcutter.ts"), "mine").unwrap();
    assert_eq!(make_lab(&lab), Ok(false));
    assert_eq!(std::fs::read_to_string(lab.join("woodcutter.ts")).unwrap(), "mine", "the user's, never written again");
    std::fs::remove_file(lab.join("miner.ts")).unwrap();
    for f in ["lib/walk.ts", "a.ts", "types.d.ts", "notes.md", ".fastrsc/types/bot.ts", "node_modules/x/y.ts"] {
        let p = lab.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "").unwrap();
    }
    assert_eq!(scripts(&lab), vec!["a.ts", "lib/walk.ts", "woodcutter.ts"]);
    let c = choices(&lab);
    assert_eq!(c[..2], ["examples/fighter.ts", "examples/fishcook.ts"], "the examples first");
    assert_eq!(c[c.len() - 3..], ["a.ts", "lib/walk.ts", "woodcutter.ts"]);
    assert!(is_example("examples/woodcutter.ts") && !is_example("woodcutter.ts"));
    assert_eq!(shown_script("lib/walk.ts"), "lib/walk");
    assert_eq!(shown_script("examples/woodcutter.ts"), "examples/woodcutter");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_sync_is_read_from_the_engine_and_said_in_a_line() {
    let l = Listing::parse(
        r#"{"version":"1","bots":[],"sync":{"state":"on","conflicts":[{"path":"a.ts","copy":"a (account).ts"},{"path":"b.ts","copy":"b (account).ts"}],"local":[{"path":"big.ts","why":"more than 128 KiB"}]}}"#,
    )
    .unwrap();
    let s = l.sync.unwrap();
    assert_eq!(s.conflicts[0], ("a.ts".into(), "a (account).ts".into()));
    assert_eq!(
        s.line(),
        "On · a.ts paused until a (account).ts is deleted (and 1 more) · big.ts stays here: more than 128 KiB"
    );
    let line = |state: &str| ScriptSync { state: state.into(), ..ScriptSync::default() }.line();
    assert_eq!(line("on"), "On");
    assert_eq!(line("waiting"), "Waiting for the website");
    assert_eq!(line("signed out"), "Signed out");
    assert_eq!(line("off"), "", "no line while it is off");
    assert_eq!(Listing::parse(r#"{"version":"1","bots":[]}"#).unwrap().sync, None, "an engine that does not say");
}

/// Each request's head and body, as the stand-in kept them.
type Kept = Arc<Mutex<Vec<(String, String)>>>;

/// An engine's control port on loopback: each request's head and body kept, each answered by `answer`.
fn control_port(answer: impl Fn(&str, &str) -> (u16, String) + Send + 'static) -> (Control, Kept) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = seen.clone();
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
                .find_map(|l| {
                    l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap())
                })
                .unwrap_or(0);
            let mut body = vec![0u8; length];
            s.read_exact(&mut body).unwrap();
            let body = String::from_utf8(body).unwrap();
            let (status, json) = answer(head.lines().next().unwrap_or(""), &body);
            kept.lock().unwrap().push((head, body));
            let _ = s.write_all(
                format!(
                    "HTTP/1.1 {} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                    status,
                    json.len(),
                    json
                )
                .as_bytes(),
            );
        }
    });
    (Control { port, secret: "s3cret".into() }, seen)
}

#[test]
fn the_control_client_speaks_the_engines_routes_with_its_secret_from_loopback() {
    let (c, seen) = control_port(|line, _| match line {
        "GET /bots HTTP/1.1" => (200, r#"{"version":"1.4.0","outdated":true,"bots":[]}"#.into()),
        "POST /bots/stop HTTP/1.1" => (400, r#"{"error":"refused","message":"no bot Ghost"}"#.into()),
        _ => (200, "{}".into()),
    });
    assert_eq!(c.list().unwrap(), listing("1.4.0", true, vec![]));
    c.run("Wren", "kimchi", 2, "lib/chop.ts").unwrap();
    assert_eq!(c.stop("Ghost"), Err("no bot Ghost".into()));
    c.stop_engine().unwrap();
    let seen = seen.lock().unwrap().clone();
    let lines: Vec<&str> = seen.iter().map(|(h, _)| h.lines().next().unwrap()).collect();
    assert_eq!(
        lines,
        vec!["GET /bots HTTP/1.1", "POST /bots/run HTTP/1.1", "POST /bots/stop HTTP/1.1", "POST /engine/stop HTTP/1.1"]
    );
    for (head, _) in &seen {
        assert!(head.contains("\r\nAuthorization: Bearer s3cret\r\n"), "{}", head);
        assert!(head.contains(&format!("\r\nHost: 127.0.0.1:{}\r\n", c.port)), "{}", head);
        assert!(!head.to_ascii_lowercase().contains("\r\norigin:"), "{}", head);
    }
    let body = |i: usize| json::object(&seen[i].1).unwrap();
    let run = body(1);
    assert_eq!(
        (run.string("character"), run.string("realm"), run.number("world"), run.string("script")),
        (Ok("Wren".into()), Ok("kimchi".into()), Ok(2), Ok("lib/chop.ts".into()))
    );
    assert_eq!(body(2).string("character"), Ok("Ghost".into()));
    assert_eq!(seen[3].1, "");
    assert_eq!(c.page(), format!("http://127.0.0.1:{}/#s3cret", c.port));
    assert_eq!(c.lab_page(), format!("http://127.0.0.1:{}/lab#s3cret", c.port));
}

fn places(dir: &Path) -> Places {
    Places::of(&|_| None, "linux", "x64", dir, Some(dir))
}

#[test]
fn the_engine_and_the_walker_are_installed_as_clients_and_the_engine_given_the_walker_kept_packed() {
    let dir = temp("bots-install");
    let p = places(&dir);
    let engine_zip = zip(&[("fastrsc-bots", b"#!/bin/sh\n", Some(0o100755))]);
    let walker_zip = zip(&[("walk.wasm", b"\0asm", None), ("walker.json", b"{}", None)]);
    let site = serve(vec![
        ("fastrsc-bots-linux-x64.zip".into(), engine_zip.clone()),
        ("walker.zip".into(), walker_zip.clone()),
    ]);
    let api = SiteApi::new(&site.base, &format!("{}/release/", site.base), None);
    let cx = Context { site: &api, places: &p, client_java: None };
    let mut engine = client("bots", "Bots", None, "fastrsc-bots", None, false, None, None, None);
    engine.artifacts = vec![artifact("fastrsc-bots-linux-x64.zip", &engine_zip)];
    let mut walker = client("walker", "Walker", None, "walker.zip", None, false, None, None, None);
    walker.artifacts = vec![artifact("walker.zip", &walker_zip)];
    let sha = walker.artifacts[0].sha256.clone();
    let r = Release {
        format: 1,
        serial: 1,
        tag: "v3".into(),
        launcher: None,
        runtimes: vec![],
        clients: vec![engine, walker],
    };
    let said = Mutex::new(Vec::new());
    let events = |e: clients::Event| {
        if let clients::Event::Began(t) = e {
            said.lock().unwrap().push(t);
        }
    };
    let i = install(&cx, &r, &events).unwrap();
    assert_eq!(*said.lock().unwrap(), vec!["Installing Bots…".to_string(), "Installing Walker…".to_string()]);
    let clients_dir = p.clients();
    assert_eq!(
        i,
        Installed {
            program: clients_dir.join("bots/v3/fastrsc-bots"),
            walker: clients_dir.join("walker/v3/walker.zip"),
            walker_sha256: sha.clone(),
        }
    );
    assert_eq!(std::fs::read(&i.walker).unwrap(), walker_zip, "kept as it was signed");
    let lab = dir.join("FastRSC/lab");
    let plain = vec![
        i.program.display().to_string(),
        "run".into(),
        "--site".into(),
        "https://fastrsc.example".into(),
        "--folder".into(),
        lab.display().to_string(),
        "--walker".into(),
        i.walker.display().to_string(),
        "--walker-sha256".into(),
        sha,
    ];
    assert_eq!(command(&i, "https://fastrsc.example", &lab, None), plain);
    let mut homed = plain.clone();
    homed.extend(["--home".into(), dir.display().to_string()]);
    assert_eq!(
        command(&i, "https://fastrsc.example", &lab, Some(&dir)),
        homed,
        "the window's --home, the engine's too"
    );
    said.lock().unwrap().clear();
    install(&cx, &r, &events).unwrap();
    assert!(said.lock().unwrap().is_empty(), "installed once");
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(unix)]
#[test]
fn a_started_engine_is_waited_for_on_its_control_port_and_one_that_ends_says_why() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp("bots-start");
    let p = places(&dir);
    let log = dir.join("logs/fastrsc-bots.log");
    let program = |name: &str, text: &str| {
        let f = dir.join(name);
        std::fs::write(&f, text).unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        f.display().to_string()
    };

    let failing =
        program("failing", "#!/bin/sh\necho 'fastrsc-bots: --walker and --walker-sha256 are wanted' >&2\nexit 1\n");
    assert_eq!(
        start(&p, &[failing], &log, Duration::from_secs(20)),
        Err("The bot engine ended: fastrsc-bots: --walker and --walker-sha256 are wanted".into())
    );

    // A stand-in engine: it writes its pid and arguments, then waits; this test records it in the data folder as the
    // engine records itself, on a control port of the test's.
    let args = dir.join("args");
    let standing = program(
        "standing",
        &format!(
            "#!/bin/sh\necho \"$$ $*\" > {}.part\nmv {}.part {}\nexec sleep 60\n",
            args.display(),
            args.display(),
            args.display()
        ),
    );
    let (c, _) = control_port(|_, _| (200, r#"{"version":"1.4.0","outdated":false,"bots":[]}"#.into()));
    let data = p.data.clone();
    let port = c.port;
    let recorder = std::thread::spawn(move || {
        let end = Instant::now() + Duration::from_secs(20);
        while !args.exists() {
            assert!(Instant::now() < end, "the stand-in never ran");
            std::thread::sleep(Duration::from_millis(20));
        }
        let said = std::fs::read_to_string(&args).unwrap();
        let (pid, rest) = said.trim().split_once(' ').unwrap();
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("engine.properties"), format!("pid={}\nport={}\nsecret=s3cret\n", pid, port)).unwrap();
        (pid.parse::<u32>().unwrap(), rest.to_string())
    });
    let r = start(&p, &[standing, "run".into(), "--site".into(), "x".into()], &log, Duration::from_secs(20)).unwrap();
    let (pid, rest) = recorder.join().unwrap();
    assert_eq!((r.pid, r.port, r.secret.as_str()), (pid, port, "s3cret"));
    assert_eq!(rest, "run --site x");
    assert!(running::pid_alive(pid), "it runs on apart from the window");
    unsafe {
        libc::kill(pid as i32, libc::SIGTERM);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
