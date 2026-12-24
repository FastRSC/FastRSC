//! The host's pure parts against the Java server's: `HostVectorsTest` made `vectors/host.txt` from `Countdown`,
//! `Journal`, `ServerLog`, `Instant`, `Main.overrides`, `DataRootManifest`, `UnsupportedSettings` and
//! `Settings.wsServerPath`, and each line here is made again and compared.
#![cfg(feature = "host")]

use fastrsc_server::countdown;
use fastrsc_server::host::args::{self, BadArguments};
use fastrsc_server::host::data_root_manifest::{self, DataRootManifest, Unreadable};
use fastrsc_server::host::server_log::{self, ServerLog};
use fastrsc_server::host::{host_settings, unsupported_settings};
use fastrsc_server::ops::journal;
use fastrsc_world::config::{ConfSettings, ConfigParser};
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

fn text(s: &str) -> String {
    if s.is_empty() { "\"\"".to_string() } else { s.bytes().map(|b| format!("{b:02x}")).collect() }
}

fn plain(hex: &str) -> Option<String> {
    match hex {
        "-" => None,
        "\"\"" => Some(String::new()),
        _ => {
            let bytes: Vec<u8> =
                (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex")).collect();
            Some(String::from_utf8(bytes).expect("UTF-8"))
        }
    }
}

/// Java's `AbstractMap.toString`.
fn map(m: &BTreeMap<String, String>) -> String {
    format!("{{{}}}", m.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(", "))
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("host-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

fn write(root: &Path, path: &str, content: &str) {
    let file = root.join(path);
    std::fs::create_dir_all(file.parent().expect("a parent")).expect("the directories");
    std::fs::write(file, content).expect("the file");
}

struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn the_hosts_pure_parts_do_as_javas() {
    let path = format!("{}/tests/vectors/host.txt", env!("CARGO_MANIFEST_DIR"));
    let all = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let dir = scratch("vectors");
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut levels: Vec<String> = Vec::new();
    let mut logged: Vec<String> = Vec::new();
    let mut args_file = PathBuf::new();
    let mut shas = 0;
    let root = dir.join("root");
    let listed = ["client.pem", "plugins.jar", "conf/server/a.txt", "conf/server/data/b.bin", "conf/z", "top.conf"];
    let mut files: BTreeMap<String, String> = BTreeMap::new();
    let data = dir.join("data");
    write(&data, "Tokened.tok", "t");
    for (at, line) in all.lines().enumerate() {
        let f: Vec<&str> = line.split('\t').collect();
        let at = at + 1;
        *counts.entry(f[0].to_string()).or_default() += 1;
        match f[0] {
            "update" => {
                let reason = plain(f[2]);
                let made = countdown::update_message(f[1].parse().unwrap(), reason.as_deref());
                assert_eq!(f[3], text(&made), "line {at}");
            }
            "time" => assert_eq!(f[2], text(&countdown::format_time(f[1].parse().unwrap())), "line {at}"),
            "level" => {
                let l = plain(f[1]).unwrap();
                let level = journal::level(&l);
                assert_eq!((f[2], f[3]), (level.name(), level.prefix()), "line {at}: {l}");
                levels.push(l);
            }
            "logged" => logged.push(plain(f[1]).unwrap()),
            "logfile" => {
                let name = plain(f[1]).unwrap();
                let file = server_log::file(&dir, &name);
                assert_eq!(f[2], text(file.file_name().unwrap().to_str().unwrap()), "line {at}");
            }
            "instant" => {
                assert_eq!(f[3], server_log::instant(f[1].parse().unwrap(), f[2].parse().unwrap()), "line {at}")
            }
            "argsfile" => {
                args_file = dir.join("live.conf");
                std::fs::write(&args_file, plain(f[1]).unwrap()).unwrap();
            }
            "args" => {
                let n: usize = f[1].parse().unwrap();
                // No argument leaves its field empty.
                let from = if n == 0 { 3 } else { 2 + n };
                let given: Vec<String> = f[2..2 + n]
                    .iter()
                    .map(|a| if *a == "FILE" { args_file.to_str().unwrap().to_string() } else { plain(a).unwrap() })
                    .collect();
                let got = match args::overrides(&given) {
                    Ok(o) => ("ok", text(&map(&o))),
                    Err(BadArguments::Refused(e)) => ("refused", text(&e)),
                    Err(BadArguments::Io(e)) => panic!("line {at}: {e}"),
                };
                assert_eq!((f[from], f[from + 1]), (got.0, got.1.as_str()), "line {at}");
            }
            "manifest" => {
                let root = dir.join(format!("manifest{at}"));
                write(&root, data_root_manifest::FILE, &plain(f[1]).unwrap());
                match DataRootManifest::read(&root) {
                    Ok(read) => {
                        let read = read.expect("the manifest is there");
                        let got = ["ok".to_string(), text(&read.source), text(&read.jar), text(&map(&read.files))];
                        assert_eq!(f[2..].to_vec(), got, "line {at}");
                    }
                    Err(Unreadable::Malformed(e)) => assert_eq!(f[2..].to_vec(), ["refused", &text(&e)], "line {at}"),
                    Err(Unreadable::Io(e)) => panic!("line {at}: {e}"),
                }
            }
            "sha" => {
                let path = listed[shas];
                shas += 1;
                let content = plain(f[1]).unwrap();
                assert_eq!(format!("the file {path}"), content);
                write(&root, path, &content);
                let sha = data_root_manifest::sha256_of(&root.join(path)).unwrap();
                assert_eq!(f[2], sha, "line {at}");
                files.insert(path.to_string(), sha);
            }
            "written" => {
                let manifest =
                    DataRootManifest::new(data_root_manifest::SOURCE, data_root_manifest::JAR, files.clone()).unwrap();
                assert_eq!(f[1], text(&manifest.text()), "line {at}");
                write(&root, data_root_manifest::FILE, &manifest.text());
            }
            "differences" => {
                let manifest = DataRootManifest::read(&root).unwrap().unwrap();
                if f[1] == "1" {
                    std::fs::remove_file(root.join("plugins.jar")).unwrap();
                    write(&root, "conf/server/a.txt", "changed");
                    write(&root, "conf/server/new.txt", "new");
                    write(&root, "conf/deep/er/new.txt", "new");
                    write(&root, "ipbans.txt", "the deployment's");
                    write(&root, "top.conf", "changed");
                }
                assert_eq!(f[2], text(&manifest.differences(&root).unwrap().join("|")), "line {at}");
            }
            "unsupported" => {
                let keys = plain(f[1]).unwrap();
                let mut set: BTreeMap<String, String> = BTreeMap::new();
                for pair in keys[1..keys.len() - 1].split(", ").filter(|p| !p.is_empty()) {
                    let (k, v) = pair.split_once('=').unwrap();
                    set.insert(k.to_string(), v.to_string());
                }
                let config = ConfigParser::parse(&ConfSettings::empty().r#override(&set), &data, "vectors").unwrap();
                let refusals = unsupported_settings::refusals(&config, &data);
                assert_eq!(f[2], text(&refusals.join("|")), "line {at}: {keys}");
            }
            "wspath" => {
                let mut set: BTreeMap<String, String> = BTreeMap::new();
                if let Some(path) = plain(f[1]) {
                    set.insert("ws_server_path".to_string(), path);
                }
                let got = match host_settings::ws_server_path(&ConfSettings::empty().r#override(&set)) {
                    Ok(path) => ("ok", text(&path)),
                    Err(e) => ("refused", text(&e.message)),
                };
                assert_eq!((f[2], f[3]), (got.0, got.1.as_str()), "line {at}");
            }
            other => panic!("line {at}: no line {other}"),
        }
    }
    // The log's lines for the same texts, each after its instant.
    let written = Arc::new(Mutex::new(Vec::new()));
    let stamp = Box::new(|| server_log::instant(0, 0));
    let log = ServerLog::to(
        dir.join("vectors.log"),
        Box::new(Sink(written.clone())),
        "Vectors",
        server_log::HELD,
        stamp,
        false,
    )
    .unwrap();
    for l in &levels {
        log.line(l);
    }
    log.line("caf\u{e9} \u{2603} \u{1f600}");
    log.close();
    let written = String::from_utf8(written.lock().unwrap().clone()).unwrap();
    let lines: Vec<&str> =
        written.split('\n').filter(|l| !l.is_empty()).map(|l| l.split_once(' ').expect("an instant").1).collect();
    assert_eq!(logged, lines);
    let expected: [(&str, usize); 14] = [
        ("update", 68),
        ("time", 28),
        ("level", 35),
        ("logged", 36),
        ("logfile", 5),
        ("instant", 30),
        ("argsfile", 1),
        ("args", 17),
        ("manifest", 22),
        ("sha", 6),
        ("written", 1),
        ("differences", 2),
        ("unsupported", 15),
        ("wspath", 15),
    ];
    for (kind, n) in expected {
        assert_eq!(Some(&n), counts.get(kind), "{kind}");
    }
    assert_eq!(expected.len(), counts.len());
    std::fs::remove_dir_all(&dir).expect("the scratch directory removed");
}
