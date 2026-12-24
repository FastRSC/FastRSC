//! The operator's key and data root tools (`rsa-key-tool`, `data-root-tool`) against Java's `RsaKeyTool` and
//! `DataRootTool` on the deployment's jar: a pair either makes, the other reads and shows alike; a data root either
//! assembles from the same sources is the same tree and manifest, byte for byte, and either refuses what the other
//! refuses with the same words. Needs the deployment's jar (`FASTRSC_DEPLOYMENT_JAR`, or beside `FASTRSC_SERVER_JAR`),
//! `FASTRSC_JAVA` and the corpora's reference jar (`FASTRSC_REFERENCE_JAR`).

#[path = "../../world/tests/common/mod.rs"]
mod common;

use fastrsc_prelogin::rsa::RsaKeys;
use num_bigint::BigUint;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const RSA: &str = env!("CARGO_BIN_EXE_rsa-key-tool");
const DATA_ROOT: &str = env!("CARGO_BIN_EXE_data-root-tool");

fn required(variable: &str) -> String {
    std::env::var(variable).unwrap_or_else(|_| panic!("{variable} is not set: the comparison runs Java's tool"))
}

fn java() -> PathBuf {
    let java = PathBuf::from(required("FASTRSC_JAVA"));
    assert!(java.is_file(), "no java at {}", java.display());
    java
}

fn jar() -> PathBuf {
    let jar = match std::env::var("FASTRSC_DEPLOYMENT_JAR") {
        Ok(jar) => PathBuf::from(jar),
        Err(_) => PathBuf::from(required("FASTRSC_SERVER_JAR")).with_file_name("fastrsc-deployment.jar"),
    };
    assert!(jar.is_file(), "no deployment jar at {}", jar.display());
    jar
}

fn case(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("operator-tools-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the case's directory");
    dir
}

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(program: &mut Command) -> Run {
    let out = program.output().expect("the tool runs");
    Run {
        code: out.status.code().expect("an exit code"),
        stdout: String::from_utf8(out.stdout).expect("UTF-8 output"),
        stderr: String::from_utf8(out.stderr).expect("UTF-8 errors"),
    }
}

fn rust(tool: &str, args: &[&str]) -> Run {
    run(Command::new(tool).args(args))
}

fn java_tool(class: &str, args: &[&str]) -> Run {
    run(Command::new(java()).arg("-cp").arg(jar()).arg(class).args(args))
}

const JAVA_RSA: &str = "fastrsc.server.login.RsaKeyTool";
const JAVA_DATA_ROOT: &str = "fastrsc.server.DataRootTool";

fn path(p: &Path) -> &str {
    p.to_str().expect("a UTF-8 path")
}

/// A path under a tree, relative, with a file's bytes and mode; none for a directory.
type Entry = (String, Option<(Vec<u8>, u32)>);

/// Every file and directory under `dir`, relative, sorted, with each file's bytes and mode.
fn tree(dir: &Path) -> Vec<Entry> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<Entry>) {
        for entry in std::fs::read_dir(dir).expect("a directory") {
            let path = entry.expect("an entry").path();
            let relative = path.strip_prefix(base).expect("under the base").display().to_string();
            if path.is_dir() {
                out.push((relative + "/", None));
                walk(base, &path, out);
            } else {
                let mode = std::fs::metadata(&path).expect("a file").permissions().mode() & 0o777;
                out.push((relative, Some((std::fs::read(&path).expect("a file"), mode))));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

#[test]
fn a_rust_pair_is_a_working_pair_java_reads_and_shows_alike() {
    let dir = case("rust-pair");
    let pair = dir.join("pair");
    let made = rust(RSA, &["generate", path(&pair)]);
    assert_eq!(made.code, 0, "{}", made.stderr);
    let keys = RsaKeys::load(&pair).expect("the pair loads");
    assert_eq!(keys.modulus.bits(), 512);
    assert_eq!(keys.exponent, BigUint::from(65_537u32));
    let block = b"a login block";
    let mut plain = vec![0u8; 63];
    plain[63 - block.len()..].copy_from_slice(block);
    let cipher = keys.encrypt(&plain);
    assert!(keys.decrypt(&cipher).expect("it decrypts").as_slice().ends_with(block));
    let mode = std::fs::metadata(pair.join("server.pem")).expect("server.pem").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let shown = rust(RSA, &["show", path(&pair)]);
    let by_java = java_tool(JAVA_RSA, &["show", path(&pair)]);
    assert_eq!((by_java.code, &by_java.stdout), (0, &shown.stdout), "{}", by_java.stderr);
    assert!(made.stdout.ends_with(&shown.stdout));
    assert!(made.stdout.starts_with(&format!(
        "wrote {} and {} (512 bits)\n",
        pair.join("client.pem").display(),
        pair.join("server.pem").display()
    )));
}

#[test]
fn a_java_pair_shows_alike_and_neither_tool_writes_over_a_pair() {
    let dir = case("java-pair");
    let pair = dir.join("pair");
    let made = java_tool(JAVA_RSA, &["generate", path(&pair)]);
    assert_eq!(made.code, 0, "{}", made.stderr);
    let shown = rust(RSA, &["show", path(&pair)]);
    assert_eq!(shown.code, 0, "{}", shown.stderr);
    assert_eq!(shown.stdout, java_tool(JAVA_RSA, &["show", path(&pair)]).stdout);
    RsaKeys::load(&pair).expect("Java's pair loads");
    let before = tree(&pair);
    let again = rust(RSA, &["generate", path(&pair)]);
    let again_java = java_tool(JAVA_RSA, &["generate", path(&pair)]);
    assert_eq!((again.code, &again.stderr), (1, &again_java.stderr));
    assert_eq!(
        again.stderr,
        format!(
            "{} exists already; a pair is never overwritten. Move it away to make another.\n",
            pair.join("client.pem").display()
        )
    );
    assert_eq!(tree(&pair), before);
    // A server.pem alone is not written over either.
    let half = dir.join("half");
    std::fs::create_dir_all(&half).expect("half");
    std::fs::write(half.join("server.pem"), "kept\n").expect("server.pem");
    let refused = rust(RSA, &["generate", path(&half)]);
    assert_eq!((refused.code, &refused.stderr), (1, &java_tool(JAVA_RSA, &["generate", path(&half)]).stderr));
    assert_eq!(std::fs::read_to_string(half.join("server.pem")).expect("server.pem"), "kept\n");
}

#[test]
fn usage_errors_exit_2_with_javas_usage_lines() {
    for args in [vec![], vec!["make", "x"], vec!["show"], vec!["generate", "a", "512", "more"]] {
        let r = rust(RSA, &args);
        let j = java_tool(JAVA_RSA, &args);
        assert_eq!((r.code, &r.stderr), (2, &j.stderr), "{args:?}");
        assert_eq!(j.code, 2);
    }
    let dir = case("usage");
    let root = path(&dir.join("root")).to_string();
    for args in [
        vec![],
        vec!["assemble", root.as_str(), "--reference", "x.jar"],
        vec!["assemble", root.as_str(), "--reference", "x.jar", "--rsa", "pair", "--words"],
        vec!["assemble", root.as_str(), "--reference", "x.jar", "--rsa", "pair", "--conf", "a.conf"],
        vec!["check", root.as_str()],
        vec!["assemble", "--reference"],
    ] {
        let r = rust(DATA_ROOT, &args);
        let j = java_tool(JAVA_DATA_ROOT, &args);
        assert_eq!((r.code, &r.stderr), (2, &j.stderr), "{args:?}");
        assert_eq!(j.code, 2, "{args:?}");
    }
}

#[test]
fn refusals_are_javas_and_write_nothing() {
    let dir = case("refusals");
    let pair = dir.join("pair");
    assert_eq!(rust(RSA, &["generate", path(&pair)]).code, 0);
    let full = dir.join("full");
    std::fs::create_dir_all(&full).expect("full");
    std::fs::write(full.join("x"), "x").expect("x");
    let other = dir.join("other.jar");
    std::fs::write(&other, b"not the reference").expect("a jar");
    let missing = dir.join("none.jar");
    for (target, jar) in [(&full, &missing), (&dir.join("root-a"), &other), (&dir.join("root-b"), &missing)] {
        let args = ["assemble", path(target), "--reference", path(jar), "--rsa", path(&pair)];
        let r = rust(DATA_ROOT, &args);
        let j = java_tool(JAVA_DATA_ROOT, &args);
        assert_eq!((r.code, &r.stderr), (1, &j.stderr), "{args:?}");
        assert_eq!(j.code, 1);
        assert!(target == &full || !target.exists(), "{} was made", target.display());
    }
}

#[test]
fn both_tools_assemble_the_same_data_root() {
    let Some(reference) = common::reference_jar() else { return };
    let dir = case("assemble");
    let pair = dir.join("pair");
    assert_eq!(rust(RSA, &["generate", path(&pair)]).code, 0);
    let words = dir.join("words");
    std::fs::create_dir_all(&words).expect("words");
    std::fs::write(words.join("badwords.txt"), "darn\n").expect("badwords");
    std::fs::write(words.join("goodwords.txt"), "darning\n").expect("goodwords");
    let pictures = dir.join("sleepwords");
    std::fs::create_dir_all(&pictures).expect("sleepwords");
    std::fs::write(pictures.join("sleep_beta_2.png"), [3u8]).expect("a picture");
    std::fs::write(pictures.join("sleep_alpha_1.png"), [1u8, 2]).expect("a picture");
    let special = dir.join("special");
    std::fs::create_dir_all(&special).expect("special");
    std::fs::write(special.join("special_1.png"), [9u8]).expect("a picture");
    let assemble = |target: &Path| {
        vec![
            "assemble".to_string(),
            path(target).to_string(),
            "--reference".to_string(),
            path(&reference).to_string(),
            "--rsa".to_string(),
            path(&pair).to_string(),
            "--words".to_string(),
            path(&words).to_string(),
            "--sleepwords".to_string(),
            path(&pictures).to_string(),
            "--special-sleepwords".to_string(),
            path(&special).to_string(),
        ]
    };
    let (by_rust, by_java) = (dir.join("rust"), dir.join("java"));
    let ra = assemble(&by_rust);
    let ja = assemble(&by_java);
    let r = rust(DATA_ROOT, &ra.iter().map(String::as_str).collect::<Vec<_>>());
    let j = java_tool(JAVA_DATA_ROOT, &ja.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(r.code, 0, "{}", r.stderr);
    assert_eq!(j.code, 0, "{}", j.stderr);
    assert_eq!(r.stdout.replace(path(&by_rust), "<target>"), j.stdout.replace(path(&by_java), "<target>"));
    assert!(
        r.stdout
            .contains(": 134 files listed in fastrsc-data-root.manifest (3 sleep words), the word files beside them"),
        "{}",
        r.stdout
    );
    let (rt, jt) = (tree(&by_rust), tree(&by_java));
    assert_eq!(rt.len(), jt.len());
    for (a, b) in rt.iter().zip(&jt) {
        assert_eq!(a, b, "{}", a.0);
    }
    // A live boot takes it.
    fastrsc_server::host::live_check::data_root(&by_rust).unwrap_or_else(|e| panic!("{}", e.line()));
}
