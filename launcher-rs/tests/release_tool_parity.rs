//! fastrsc-release held to the Java launcher's ReleaseTool by the vectors its `ReleaseToolVectorsTest` wrote: each case
//! run in a folder of its files, and what it printed, exited with and left there the same, byte for byte (Ed25519
//! signatures are deterministic, so the signatures by the vectors' key too); the manifests it writes read by the
//! launcher's `release::verify`.

mod common;
use common::*;
use fastrsc_cli::json::Map;
use fastrsc_cli::release::{self, Seen};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "fastrsc-release-test-{}-{}-{}",
        name,
        std::process::id(),
        fastrsc_cli::files::random_u64()
    ));
    std::fs::create_dir_all(&d).expect("temp");
    d
}

/// fastrsc-release run in `dir`: its exit, its output and its error output, `dir` named in them as `<dir>`.
fn run(dir: &Path, args: &[String]) -> (i64, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_fastrsc-release")).args(args).current_dir(dir).output().expect("runs");
    let here = |s: &[u8]| {
        let s = String::from_utf8_lossy(s).into_owned();
        let real = dir.canonicalize().expect("real").display().to_string();
        s.replace(&real, "<dir>").replace(&dir.display().to_string(), "<dir>")
    };
    (out.status.code().unwrap_or(-1) as i64, here(&out.stdout), here(&out.stderr))
}

fn mode(p: &Path) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        format!("{:o}", std::fs::metadata(p).expect("metadata").permissions().mode() & 0o777)
    }
    #[cfg(not(unix))]
    {
        let _ = p;
        String::new()
    }
}

/// Every file under `dir`, by its path there, in the order of their paths' bytes.
fn walk(dir: &Path, rel: &str, out: &mut Vec<(String, PathBuf)>) {
    for e in std::fs::read_dir(dir.join(rel)).expect("read_dir") {
        let e = e.expect("entry");
        let name = e.file_name().to_string_lossy().into_owned();
        let r = if rel.is_empty() { name } else { format!("{}/{}", rel, name) };
        if e.file_type().expect("type").is_dir() {
            walk(dir, &r, out);
        } else {
            out.push((r, e.path()));
        }
    }
}

fn files_after(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    walk(dir, "", &mut out);
    out.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    out
}

fn strings(m: &Map, k: &str) -> Vec<String> {
    m.strings(k).unwrap_or_else(|e| panic!("{}", e))
}

/// A case's folder: its files written, the catalog among them as `catalog.json`.
fn lay_out(c: &Map) -> PathBuf {
    let dir = temp("case");
    for f in maps(c, "files") {
        let mut b = hex(f, "hex");
        b.extend(std::iter::repeat_n(b' ', n(f, "pad") as usize));
        let p = dir.join(s(f, "path"));
        std::fs::create_dir_all(p.parent().expect("parent")).expect("dirs");
        std::fs::write(p, b).expect("write");
    }
    dir
}

fn args(c: &Map) -> Vec<String> {
    let mut a = strings(c, "args");
    if b(c, "catalog") {
        a.extend(["--catalog".to_string(), "catalog.json".to_string()]);
    }
    a
}

#[test]
fn every_case_is_as_release_tool_made_it() {
    let v = vectors("release-tool");
    for c in maps(&v, "cases") {
        let name = s(c, "name");
        let dir = lay_out(c);
        let (exit, stdout, stderr) = run(&dir, &args(c));
        assert_eq!(exit, n(c, "exit"), "{}: the exit ({})", name, stderr);
        if exit == 2 {
            assert!(
                stderr.starts_with("usage: fastrsc-release keygen <key> | public <key> | spec "),
                "{}: {}",
                name,
                stderr
            );
        } else {
            assert_eq!(stderr.lines().next().unwrap_or(""), s(c, "stderr"), "{}: the error", name);
        }
        assert_eq!(stdout, s(c, "stdout"), "{}: the output", name);
        let got = files_after(&dir);
        let want = maps(c, "after");
        assert_eq!(
            got.iter().map(|f| f.0.clone()).collect::<Vec<_>>(),
            want.iter().map(|f| s(f, "path")).collect::<Vec<_>>(),
            "{}: the files left",
            name
        );
        for ((path, file), w) in got.iter().zip(want) {
            let bytes = std::fs::read(file).expect("read");
            assert_eq!(
                (bytes.len() as i64, tohex(&Sha256::digest(&bytes))),
                (n(w, "size"), s(w, "sha256")),
                "{}: {} is not ReleaseTool's: {}",
                name,
                path,
                String::from_utf8_lossy(&bytes[..bytes.len().min(4096)])
            );
            if cfg!(unix)
                && let Some(m) = opt_s(w, "mode")
            {
                assert_eq!(mode(file), m, "{}: {}'s mode", name, path);
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_key_is_made_as_release_tool_makes_one_and_reads_back() {
    let v = vectors("release-tool");
    let k = v.map("keygen").expect("keygen");
    let dir = temp("keygen");
    let (exit, public, err) = run(&dir, &["keygen".into(), "k/new.key".into()]);
    assert_eq!(exit, 0, "{}", err);
    let key = std::fs::read(dir.join("k/new.key")).expect("the key");
    assert_eq!(key.len() as i64, n(k, "length"));
    assert_eq!(tohex(&key[..16]), s(k, "head"));
    if cfg!(unix) {
        assert_eq!(mode(&dir.join("k/new.key")), s(k, "mode"));
    }
    assert_eq!(run(&dir, &["public".into(), "k/new.key".into()]).1, public, "public prints what keygen printed");
    let (again, _, _) = run(&dir, &["keygen".into(), "k/new.key".into()]);
    assert_eq!(again, 1, "keygen never writes over a key");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_it_publishes_and_signs_the_launcher_verifies() {
    use base64::Engine;
    let v = vectors("release-tool");
    let public =
        maps(&v, "cases").into_iter().find(|c| s(c, "name") == "public").map(|c| s(c, "stdout")).expect("public");
    let trusted = vec![base64::engine::general_purpose::STANDARD.decode(public.trim()).expect("base64")];
    for (case, manifest) in [("publish", "out/release.json"), ("sign over a signature", "m/release.json")] {
        let c = maps(&v, "cases").into_iter().find(|c| s(c, "name") == case).expect("the case");
        let dir = lay_out(c);
        assert_eq!(run(&dir, &args(c)).0, 0, "{}", case);
        let bytes = std::fs::read(dir.join(manifest)).expect("the manifest");
        let sig =
            std::fs::read_to_string(dir.join(manifest).with_file_name(release::SIGNATURE)).expect("the signature");
        let r = release::verify(&bytes, &sig, &trusted, &Seen::none()).unwrap_or_else(|e| panic!("{}: {}", case, e));
        assert!(r.serial > 0);
        assert!(release::verify(&bytes, &sig, &[vec![7u8; 32]], &Seen::none()).is_err(), "only by its own key");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn the_catalog_is_the_trees_unless_named() {
    let dir = temp("catalog");
    std::fs::write(dir.join("assets.txt"), "").expect("write");
    std::fs::create_dir_all(dir.join("files")).expect("dir");
    let catalog = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../tools/launcher/release-catalog.json"
    ))
    .expect("the tree's catalog");
    let launcher = fastrsc_cli::json::object(&catalog)
        .expect("json")
        .map("launcher")
        .expect("launcher")
        .strings("natives")
        .expect("natives")
        .remove(0);
    let (exit, _, err) = run(&dir, &["spec".into(), "assets.txt".into(), "files".into(), "v1".into()]);
    assert_eq!(exit, 1);
    assert_eq!(
        err.lines().next().unwrap_or(""),
        format!(
            "Exception in thread \"main\" java.lang.IllegalArgumentException: {} is not in the asset list",
            launcher
        )
    );
    let (exit, _, err) = run(
        &dir,
        &["spec".into(), "assets.txt".into(), "files".into(), "v1".into(), "--catalog".into(), "none.json".into()],
    );
    assert_eq!(
        (exit, err.lines().next().unwrap_or("")),
        (1, "Exception in thread \"main\" java.nio.file.NoSuchFileException: none.json")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_launcher_of_no_jar_is_specified_published_and_verified() {
    use base64::Engine;
    let v = vectors("release-tool");
    let dir = temp("no-jar");
    std::fs::write(dir.join("key"), hex(&v, "key")).expect("key");
    let assets = "cli-linux-x64.tar.gz linux x64\nfastrsc-linux-x64.tar.gz linux x64\nruntime-linux-x64.zip linux x64\n";
    std::fs::write(dir.join("assets.txt"), assets).expect("assets");
    std::fs::create_dir_all(dir.join("files")).expect("files");
    for name in ["cli-linux-x64.tar.gz", "fastrsc-linux-x64.tar.gz", "runtime-linux-x64.zip"] {
        std::fs::write(dir.join("files").join(name), name).expect("file");
    }
    std::fs::write(
        dir.join("catalog.json"),
        r#"{"launcher": {"natives": ["cli-linux-x64.tar.gz"], "packages": [{"kind": "program", "asset": "fastrsc-linux-x64.tar.gz"}]},
            "runtimes": [{"id": "jdk-27", "asset": "runtime-linux-x64.zip", "java": "bin/java"}], "clients": []}"#,
    )
    .expect("catalog");
    let a = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let (exit, spec, err) = run(&dir, &a(&["spec", "assets.txt", "files", "v1.2.3", "--catalog", "catalog.json"]));
    assert_eq!(exit, 0, "{}", err);
    let launcher = fastrsc_cli::json::object(&spec).expect("json").map("launcher").expect("launcher").clone();
    assert_eq!(
        launcher.0.iter().map(|e| e.0.as_str()).collect::<Vec<_>>(),
        ["version", "natives", "packages"],
        "{}",
        spec
    );
    assert_eq!(launcher.string("version").unwrap(), "1.2.3");
    std::fs::write(dir.join("files/spec.json"), &spec).expect("spec");
    let (exit, _, err) = run(&dir, &a(&["publish", "key", "files/spec.json", "out", "--serial", "1"]));
    assert_eq!(exit, 0, "{}", err);
    let bytes = std::fs::read(dir.join("out/release.json")).expect("manifest");
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains(r#""launcher":{"version":"1.2.3","natives":[{"os":"linux""#), "{}", text);
    let public = run(&dir, &a(&["public", "key"])).1;
    let trusted = vec![base64::engine::general_purpose::STANDARD.decode(public.trim()).expect("base64")];
    let sig = std::fs::read_to_string(dir.join("out/release.json.sig")).expect("sig");
    let r = release::verify(&bytes, &sig, &trusted, &Seen::none()).expect("verifies");
    let l = r.launcher.expect("a launcher");
    assert!(l.artifact.is_none() && l.runtime.is_none());
    assert_eq!(l.natives.len(), 1);
    assert_eq!(
        l.package_for("program", "linux", "x64").expect("the program package").artifact.asset,
        "fastrsc-linux-x64.tar.gz"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_artifacts_provenance_is_published_as_the_spec_gives_it() {
    use base64::Engine;
    let v = vectors("release-tool");
    let dir = temp("provenance");
    std::fs::write(dir.join("key"), hex(&v, "key")).expect("key");
    std::fs::create_dir_all(dir.join("files")).expect("files");
    std::fs::write(dir.join("files/walker.zip"), "walker").expect("file");
    let spec = r#"{"tag": "v1.2.3", "runtimes": [], "clients": [{"id": "walker", "name": "Walker", "version": "v1.2.3",
        "runtime": null, "main": "walker.zip", "realms": ["self-hosted"], "artifacts": [{"os": "any", "arch": "any",
        "file": "walker.zip", "provenance": {"commit": "0123456789abcdef0123456789abcdef01234567",
        "rustc": "rustc 1.98.1", "bakes": {"radium": "r1", "kimchi": "k1"}}}]}]}"#;
    std::fs::write(dir.join("files/spec.json"), spec).expect("spec");
    let a = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let (exit, _, err) = run(&dir, &a(&["publish", "key", "files/spec.json", "out", "--serial", "1"]));
    assert_eq!(exit, 0, "{}", err);
    let bytes = std::fs::read(dir.join("out/release.json")).expect("manifest");
    let text = String::from_utf8_lossy(&bytes);
    assert!(
        text.contains(
            r#""asset":"walker.zip","sha256":"#
        ) && text.contains(
            r#","provenance":{"commit":"0123456789abcdef0123456789abcdef01234567","rustc":"rustc 1.98.1","bakes":{"radium":"r1","kimchi":"k1"}}}"#
        ),
        "{}",
        text
    );
    let public = run(&dir, &a(&["public", "key"])).1;
    let trusted = vec![base64::engine::general_purpose::STANDARD.decode(public.trim()).expect("base64")];
    let sig = std::fs::read_to_string(dir.join("out/release.json.sig")).expect("sig");
    let r = release::verify(&bytes, &sig, &trusted, &Seen::none()).expect("verifies");
    assert_eq!(r.clients[0].artifacts[0].asset, "walker.zip");
    std::fs::write(
        dir.join("files/spec.json"),
        spec.replace(r#""provenance": {"commit""#, r#""provenance": "x", "p": {"commit""#),
    )
    .expect("spec");
    let (exit, _, err) = run(&dir, &a(&["publish", "key", "files/spec.json", "out2", "--serial", "1"]));
    assert_eq!(exit, 1, "a provenance that is no object is refused: {}", err);
    let _ = std::fs::remove_dir_all(&dir);
}
