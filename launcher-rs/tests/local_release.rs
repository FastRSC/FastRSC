//! tools/launcher/local-release, a test release of the launcher's natives, the catalog's clients given and a published
//! release's runtimes and clients: its manifest read by the launcher's `release::verify` under the key it printed, each
//! file it names beside it with those bytes, and the base release taken only as signed and published.
#![cfg(unix)]

use fastrsc_cli::release::{self, Release, Seen};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

const TOOL: &str = env!("CARGO_BIN_EXE_fastrsc-release");

fn local_release() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tools/launcher/local-release")
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "fastrsc-local-release-{}-{}-{}",
        name,
        std::process::id(),
        fastrsc_cli::files::random_u64()
    ));
    std::fs::create_dir_all(&d).expect("temp");
    d
}

fn put(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, bytes).expect("write");
    p
}

fn sha(bytes: &[u8]) -> String {
    release::hex(&Sha256::digest(bytes))
}

/// A folder served on loopback as a release is, each file at `/<name>`, but those `swapped` serves instead.
struct Served {
    url: String,
    swapped: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

fn serve(dir: PathBuf) -> Served {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://127.0.0.1:{}/", listener.local_addr().expect("addr").port());
    let swapped: Arc<Mutex<HashMap<String, Vec<u8>>>> = Arc::default();
    let s = swapped.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            let Ok(mut conn) = conn else { continue };
            let mut reader = BufReader::new(conn.try_clone().expect("clone"));
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() {
                continue;
            }
            let mut header = String::new();
            while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
                header.clear();
            }
            let name = line.split(' ').nth(1).unwrap_or("/").trim_start_matches('/').to_string();
            let body = s.lock().unwrap().get(&name).cloned().or_else(|| std::fs::read(dir.join(&name)).ok());
            let _ = match body {
                Some(b) => conn
                    .write_all(
                        format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len())
                            .as_bytes(),
                    )
                    .and_then(|_| conn.write_all(&b)),
                None => conn.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            };
        }
    });
    Served { url, swapped }
}

/// local-release run: its exit, its output and its error output.
fn run(args: &[String]) -> (bool, String, String) {
    let out = Command::new("python3").arg("-I").arg(local_release()).args(args).output().expect("python3 runs");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

/// The release in `dir`, verified under `public`, each file it names beside it with the bytes it names.
fn read(dir: &Path, public: &str) -> Release {
    use base64::Engine;
    let key = base64::engine::general_purpose::STANDARD.decode(public.trim()).expect("a key");
    let manifest = std::fs::read(dir.join("release.json")).expect("release.json");
    let sig = std::fs::read_to_string(dir.join("release.json.sig")).expect("release.json.sig");
    let r = release::verify(&manifest, &sig, &[key], &Seen::none()).expect("signed by the key printed");
    let mut files: Vec<&release::Artifact> = r.runtimes.iter().map(|r| &r.artifact).collect();
    files.extend(r.clients.iter().flat_map(|c| c.artifacts.iter()));
    files.extend(r.launcher.iter().flat_map(|l| l.natives.iter()));
    for a in files {
        let bytes = std::fs::read(dir.join(&a.asset)).unwrap_or_else(|_| panic!("{} beside the manifest", a.asset));
        assert_eq!((sha(&bytes), bytes.len() as i64), (a.sha256.clone(), a.size), "{}", a.asset);
    }
    r
}

/// A published release in `dir`, signed by a key of its own: a runtime for Linux and Windows, the Java client, Plutonium
/// for Linux and Windows, and an older Bots; its key's public half.
fn base(dir: &Path) -> String {
    let files = dir.with_extension("files");
    std::fs::create_dir_all(&files).expect("the base's files");
    for (name, bytes) in [
        ("runtime-linux-x64.zip", &b"linux runtime"[..]),
        ("runtime-windows-x64.zip", b"windows runtime"),
        ("client-java.zip", b"java"),
        ("plutonium-linux-x64.zip", b"plutonium linux"),
        ("plutonium-windows-x64.zip", b"plutonium windows"),
        ("fastrsc-bots-linux-x64.zip", b"older bots"),
    ] {
        put(&files, name, bytes);
    }
    let f = |name: &str, os: &str, arch: &str| {
        format!(r#"{{"os":"{os}","arch":"{arch}","file":"{}"}}"#, files.join(name).display())
    };
    let spec = format!(
        r#"{{"tag":"v0.1.7","runtimes":[{},{}],"clients":[
            {{"id":"java","name":"Java client","version":"v0.1.7","runtime":"jdk-27","main":"Open_RSC_Client.jar",
              "realms":[],"folder":"Java","accounts":"java","artifacts":[{}]}},
            {{"id":"plutonium","name":"Plutonium","version":"v0.1.7","runtime":null,"main":"plutonium",
              "realms":["authentic"],"folder":"Plutonium","byHand":true,"artifacts":[{},{}]}},
            {{"id":"bots","name":"Bots","version":"v0.1.7","runtime":null,"main":"fastrsc-bots",
              "realms":["self-hosted"],"artifacts":[{}]}}]}}"#,
        f("runtime-linux-x64.zip", "linux", "x64").replace(r#"{"os""#, r#"{"id":"jdk-27","java":"bin/java","os""#),
        f("runtime-windows-x64.zip", "windows", "x64")
            .replace(r#"{"os""#, r#"{"id":"jdk-27","java":"bin/javaw.exe","os""#),
        f("client-java.zip", "any", "any"),
        f("plutonium-linux-x64.zip", "linux", "x64"),
        f("plutonium-windows-x64.zip", "windows", "x64"),
        f("fastrsc-bots-linux-x64.zip", "linux", "x64"),
    );
    let spec_file = put(&files, "spec.json", spec.as_bytes());
    let key = dir.with_extension("key");
    let public = Command::new(TOOL).arg("keygen").arg(&key).output().expect("keygen");
    let published =
        Command::new(TOOL).arg("publish").arg(&key).arg(&spec_file).arg(dir).args(["--serial", "4"]).output();
    assert!(published.expect("publish").status.success());
    String::from_utf8(public.stdout).expect("utf-8").trim().to_string()
}

#[test]
fn a_test_release_carries_the_clients_given_and_the_base_releases_runtimes_and_clients_as_signed() {
    let work = temp("work");
    let given = temp("given");
    let bots = put(&given, "fastrsc-bots-linux-x64.zip", b"newer bots");
    let walker = put(&given, "walker.zip", b"walker");
    let provenance = r#"{"commit":"c0ffee","rustc":"rustc 1.0.0","bakes":{"kimchi":"ab"}}"#;
    put(&given, "walker.zip.provenance.json", provenance.as_bytes());
    let cli = put(&given, "fastrsc-cli-linux-x64.tar.gz", b"cli");
    let base_dir = work.join("base");
    let base_key = base(&base_dir);
    let served = serve(base_dir);
    let out = work.join("rel");
    let mine = |extra: &[&str]| {
        let mut a = args(&[
            out.to_str().unwrap(),
            "--version",
            "0.2.9",
            "--tool",
            TOOL,
            "--native",
            &format!("linux-x64={}", cli.display()),
            "--asset",
            &format!("fastrsc-bots-linux-x64.zip={}", bots.display()),
            "--asset",
            &format!("walker.zip={}", walker.display()),
        ]);
        a.extend(args(extra));
        a
    };

    let (ok, public, err) = run(&mine(&["--base", &served.url, "--base-key", &base_key, "--base-system", "linux-x64"]));
    assert!(ok, "{}", err);
    let r = read(&out, &public);
    assert_eq!((r.serial, r.tag.as_str()), (1, "v0.2.9"));
    let l = r.launcher.as_ref().expect("a launcher");
    assert_eq!((l.version.as_str(), l.natives.len()), ("0.2.9", 1));
    assert_eq!(l.natives[0].sha256, sha(b"cli"));
    // The base's runtime and clients for Linux and any system, as it published them; Bots, given, is this release's.
    let runtimes: Vec<(&str, &str, &str)> =
        r.runtimes.iter().map(|r| (r.id.as_str(), r.artifact.asset.as_str(), r.java.as_str())).collect();
    assert_eq!(runtimes, vec![("jdk-27", "runtime-linux-x64.zip", "bin/java")]);
    let clients: Vec<(&str, &str, Vec<&str>)> = r
        .clients
        .iter()
        .map(|c| (c.id.as_str(), c.version.as_str(), c.artifacts.iter().map(|a| a.asset.as_str()).collect()))
        .collect();
    assert_eq!(
        clients,
        vec![
            ("java", "v0.1.7", vec!["client-java.zip"]),
            ("plutonium", "v0.1.7", vec!["plutonium-linux-x64.zip"]),
            ("bots", "v0.2.9", vec!["fastrsc-bots-linux-x64.zip"]),
            ("walker", "v0.2.9", vec!["walker.zip"]),
        ]
    );
    let plutonium = &r.clients[1];
    assert!(plutonium.by_hand && plutonium.folder.as_deref() == Some("Plutonium"), "the base's fields kept");
    // The catalog's fields of a client given.
    let engine = &r.clients[2];
    assert_eq!(
        (engine.main.as_str(), engine.runtime.as_deref(), engine.realms.clone()),
        ("fastrsc-bots", None, vec!["self-hosted".to_string()])
    );
    assert_eq!(engine.artifacts[0].sha256, sha(b"newer bots"));
    assert_eq!((engine.artifacts[0].os.as_str(), engine.artifacts[0].arch.as_str()), ("linux", "x64"));
    assert_eq!((r.clients[3].artifacts[0].os.as_str(), r.clients[3].main.as_str()), ("any", "walker.zip"));
    let manifest = std::fs::read_to_string(out.join("release.json")).expect("release.json");
    assert!(
        manifest.contains(&format!(r#""provenance":{provenance}"#)),
        "walker.zip's provenance beside it: {manifest}"
    );
    assert!(!out.join(".files").exists() && !out.join(".spec.json").exists(), "its work removed");

    // No base: the clients given alone.
    let (ok, public, err) = run(&mine(&[]));
    assert!(ok, "{}", err);
    let r = read(&out, &public);
    assert!(r.runtimes.is_empty());
    assert_eq!(r.clients.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), vec!["bots", "walker"]);

    // A base signed by a key not trusted, one whose file is not the one it names, and a file no catalog entry has.
    let (ok, _, err) = run(&mine(&["--base", &served.url]));
    assert!(!ok && err.contains("none of the keys trusted"), "{}", err);
    served.swapped.lock().unwrap().insert("client-java.zip".into(), b"javb".to_vec());
    let (ok, _, err) = run(&mine(&["--base", &served.url, "--base-key", &base_key]));
    assert!(!ok && err.contains("client-java.zip: not the size and SHA-256 its manifest names"), "{}", err);
    let mut odd = mine(&[]);
    odd.extend(args(&["--asset", &format!("client-browser.zip={}", walker.display())]));
    let (ok, _, err) = run(&odd);
    assert!(!ok && err.contains("no runtime or client of the catalog has that asset"), "{}", err);

    for d in [work, given] {
        let _ = std::fs::remove_dir_all(d);
    }
}
