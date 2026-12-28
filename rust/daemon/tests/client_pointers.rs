//! `fastrsc-client-pointers` against Java's `ClientPointerTool` on the same inputs: the example deployment in
//! `deploy/` (docs/deploy.md), each file pointed at the test data root and the repo's confs, under
//! ClientPointerToolTest's cases. Both tools run in the same directory; their standard output, standard error, exit
//! code and output trees are compared, every file byte for byte. An exception that leaves Java's `main` is compared by
//! its first line, the stack trace after it left out.
//!
//! Java is `FASTRSC_JAVA`, on `FASTRSC_DEPLOYMENT_JAR`, else the `fastrsc-deployment.jar` beside
//! `FASTRSC_SERVER_JAR`; a missing one fails.

#[path = "../../world/tests/common/mod.rs"]
mod common;

use num_bigint::BigUint;
use std::path::{Path, PathBuf};
use std::process::Command;

const HOST: &str = "game.example.org";
const RUST: &str = env!("CARGO_BIN_EXE_fastrsc-client-pointers");
const DEPLOY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../deploy");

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

/// The test data root, which each test checks for first: in the public mode it returns without one.
fn data_root() -> PathBuf {
    common::data_root().expect("the test data root")
}

/// A case's own directory, made afresh.
fn case(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("client-pointers").join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("the case's old directory");
    }
    std::fs::create_dir_all(&dir).expect("the case's directory");
    dir
}

/// Each `server_port=N` followed by `, ws_server_port=N-100`.
fn with_ws_ports(text: &str) -> String {
    let key = "server_port=";
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(key) {
        let digits = rest[at + key.len()..].bytes().take_while(u8::is_ascii_digit).count();
        let end = at + key.len() + digits;
        out.push_str(&rest[..end]);
        if digits > 0 {
            let port: i32 = rest[at + key.len()..end].parse().expect("a port");
            out.push_str(&format!(", ws_server_port={}", port - 100));
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The example file pointed at `root` and the repo's confs; its password file is never read. With
/// `upstream_websocket=true` in `extra`, each world is given a WebSocket port of its own, 100 below its game port.
fn example(dir: &Path, root: &Path, realm: &str, extra: &str) -> PathBuf {
    let deploy = std::fs::canonicalize(DEPLOY).expect("deploy/");
    let mut text = std::fs::read_to_string(deploy.join(format!("{realm}.properties")))
        .expect("the example properties")
        .replace("/srv/fastrsc/server", &root.display().to_string())
        .replace(&format!("/etc/fastrsc/{realm}.conf"), &deploy.join(format!("{realm}.conf")).display().to_string());
    if extra.contains("upstream_websocket=true") {
        text = with_ws_ports(&text);
    }
    let copy = dir.join(format!("{realm}.properties"));
    std::fs::write(&copy, text + extra).expect("the example's copy");
    copy
}

fn examples(dir: &Path, root: &Path, extra: &str) -> Vec<String> {
    ["radium", "kimchi"].iter().map(|realm| example(dir, root, realm, extra).display().to_string()).collect()
}

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(program: Command) -> Run {
    let mut program = program;
    let out = program.output().expect("the tool runs");
    Run {
        code: out.status.code().expect("an exit code"),
        stdout: String::from_utf8(out.stdout).expect("UTF-8 output"),
        stderr: String::from_utf8(out.stderr).expect("UTF-8 errors"),
    }
}

/// Every file and directory under `dir`, relative, sorted; none for a directory that is not there.
fn tree(dir: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Option<Vec<u8>>)>) {
        for entry in std::fs::read_dir(dir).expect("a directory") {
            let path = entry.expect("an entry").path();
            let relative = path.strip_prefix(base).expect("under the base").display().to_string();
            if path.is_dir() {
                out.push((relative + "/", None));
                walk(base, &path, out);
            } else {
                out.push((relative, Some(std::fs::read(&path).expect("a file"))));
            }
        }
    }
    let mut out = Vec::new();
    if dir.is_dir() {
        walk(dir, dir, &mut out);
    }
    out.sort();
    out
}

/// What a case compared.
struct Compared {
    files: usize,
    rust: Run,
}

/// Runs Java's tool then ours in `dir` with `args`, each into its own copy of `out` (`seed` laid into both first),
/// and compares them. Returns how many files were compared and the Rust run.
fn compare(dir: &Path, args: &[&str], out: Option<&str>, seed: &[(&str, &str)]) -> Compared {
    let mut runs = Vec::new();
    for (side, program) in [("java", None), ("rust", Some(RUST))] {
        let side_dir = dir.join(side);
        std::fs::create_dir_all(&side_dir).expect("the side's directory");
        for (file, text) in seed {
            let path = side_dir.join(file);
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("the seed's directory");
            std::fs::write(path, text).expect("the seed");
        }
        let mut command = match program {
            None => {
                let mut c = Command::new(java());
                c.arg("-cp").arg(jar()).arg("fastrsc.backbone.ClientPointerTool");
                c
            }
            Some(rust) => Command::new(rust),
        };
        command.current_dir(&side_dir).args(args);
        runs.push(run(command));
    }
    let rust = runs.pop().expect("rust's run");
    let java = runs.pop().expect("java's run");
    assert_eq!(rust.code, java.code, "exit codes; java's stderr: {}", java.stderr);
    assert_eq!(rust.stdout, java.stdout, "standard output");
    if java.stderr.starts_with("Exception in thread \"main\" ") {
        let mut lines = java.stderr.lines();
        let first = lines.next().expect("the exception's line");
        assert_eq!(rust.stderr, format!("{first}\n"), "an uncaught exception's line");
        for line in lines {
            assert!(line.starts_with('\t') || line.starts_with("Caused by: "), "a stack trace's line: {line}");
        }
    } else {
        assert_eq!(rust.stderr, java.stderr, "standard error");
    }
    let mut files = 0;
    if let Some(out) = out {
        let java_tree = tree(&dir.join("java").join(out));
        let rust_tree = tree(&dir.join("rust").join(out));
        let names = |t: &[(String, Option<Vec<u8>>)]| t.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
        assert_eq!(names(&rust_tree), names(&java_tree), "the output trees' files");
        for ((name, rust_bytes), (_, java_bytes)) in rust_tree.iter().zip(&java_tree) {
            if let (Some(r), Some(j)) = (rust_bytes, java_bytes) {
                assert!(
                    r == j,
                    "{name} differs:\n--- java\n{}\n--- rust\n{}",
                    String::from_utf8_lossy(j),
                    String::from_utf8_lossy(r)
                );
                files += 1;
            }
        }
    }
    eprintln!("compared {files} files");
    Compared { files, rust }
}

/// Both tools on the examples with `extra`, into `out`.
fn compare_examples(name: &str, extra: &str) -> (PathBuf, Compared) {
    let dir = case(name);
    let root = data_root();
    let props = examples(&dir, &root, extra);
    let mut args = vec![HOST, "out"];
    args.extend(props.iter().map(String::as_str));
    let compared = compare(&dir, &args, Some("out"), &[]);
    (dir, compared)
}

fn read(dir: &Path, file: &str) -> String {
    std::fs::read_to_string(dir.join("rust/out").join(file)).expect("an output file")
}

fn modulus() -> BigUint {
    fastrsc_prelogin::rsa::RsaKeys::load_public(&data_root()).expect("the data root's public key").1
}

#[test]
fn the_examples_point_each_family_at_the_worlds_that_take_it() {
    if common::data_root().is_none() {
        return;
    }
    let (dir, c) = compare_examples("examples", "");
    assert_eq!(c.files, 5 + 2 * 10 + 3);
    assert_eq!(c.rust.code, 0);
    let report: Vec<&str> = c.rust.stdout.lines().collect();
    assert_eq!(report.len(), 10);
    assert_eq!(
        report[0],
        "world 1: rscplus, custom, old clients; no web client: no WebSocket listener (want_feature_websockets, \
         upstream_websocket and both TLS files)"
    );
    assert!(report[5].starts_with("world 1001: custom; "), "{}", report[5]);
    let modulus = modulus();
    let rscplus = read(&dir, "rscplus/worlds/03_3.ini");
    assert!(rscplus.starts_with(&format!("name=3\nurl={HOST}\nport=43593\n")), "{rscplus}");
    assert!(rscplus.contains(&format!("\nrsa_pub_key={modulus}\n")), "{rscplus}");
    for n in [1, 2, 3, 4, 5, 1001, 1002, 1003, 1004, 1005] {
        assert_eq!(read(&dir, &format!("custom/{n}/ip.txt")), HOST);
        let port = if n < 1000 { 43590 + n } else { 43600 + n % 1000 };
        assert_eq!(read(&dir, &format!("custom/{n}/port.txt")), port.to_string());
    }
    let web = read(&dir, "web.txt");
    assert!(!web.contains("wss://"), "{web}");
    assert!(web.contains("# 1005: no WebSocket listener\n"), "{web}");
    let old = read(&dir, "old-clients.txt");
    assert!(
        old.contains(&format!("\nworld 2\nWinRune       members=true address={HOST} port=43592 version=2003 ")),
        "{old}"
    );
    assert!(old.contains(&format!(" rsaModulus={modulus}\nrsc-c         members {HOST} 43592 00010001 ")), "{old}");
    assert!(!old.contains("world 1001"), "{old}");
    assert!(!old.contains("#members"), "the old web builds need a WebSocket listener");
    let launcher = read(&dir, "launcher.txt");
    assert!(launcher.contains("ConfigCreator.java:33-70"), "{launcher}");
    assert!(launcher.contains("\n1      43591  -          yes                any version\n"), "{launcher}");
    assert!(launcher.contains("\n1005   43605  -          no                 any version\n"), "{launcher}");
}

/// Under `upstream_websocket: false`, the examples', no world opens a WebSocket port of its own however its TLS files
/// are set, so none has the web clients.
#[test]
fn a_world_of_upstream_websocket_off_has_no_web_client_with_its_tls_files() {
    if common::data_root().is_none() {
        return;
    }
    let tls = "\nrealm.radium.overrides = ssl_server_cert_path=/etc/fastrsc/tls/fullchain.pem, \
               ssl_server_key_path=/etc/fastrsc/tls/privkey.pem\n";
    let (dir, c) = compare_examples("tls-off", tls);
    assert_eq!(c.rust.code, 0);
    let web = read(&dir, "web.txt");
    assert!(!web.contains("wss://"), "{web}");
    assert!(web.contains("# 1: no WebSocket listener\n"), "{web}");
}

#[test]
fn a_world_with_its_tls_files_has_the_web_clients() {
    if common::data_root().is_none() {
        return;
    }
    let tls = "\nrealm.radium.overrides = ssl_server_cert_path=/etc/fastrsc/tls/fullchain.pem, \
               ssl_server_key_path=/etc/fastrsc/tls/privkey.pem, upstream_websocket=true\n";
    let (dir, c) = compare_examples("tls", tls);
    assert_eq!(c.rust.code, 0);
    let web = read(&dir, "web.txt");
    assert!(web.contains(&format!("\n1 wss://{HOST}:43491/\n")), "{web}");
    assert!(web.contains(&format!("\n5 wss://{HOST}:43495/\n")), "{web}");
    assert!(web.contains("# 1001: no WebSocket listener\n"), "{web}");
    let old = read(&dir, "old-clients.txt");
    assert!(
        old.contains(&format!(
            "\n177 web       #members,{HOST},43494,65537,{}\n38 web        #members,{HOST},43494\n",
            modulus()
        )),
        "{old}"
    );
}

#[test]
fn a_world_served_on_a_path_of_its_own_is_that_path_on_the_pages_origin() {
    if common::data_root().is_none() {
        return;
    }
    let tls = "\nrealm.radium.overrides = ssl_server_cert_path=/etc/fastrsc/tls/fullchain.pem, \
               ssl_server_key_path=/etc/fastrsc/tls/privkey.pem, ws_server_path=/ws/radium, upstream_websocket=true\n";
    let (dir, c) = compare_examples("ws-path", tls);
    assert_eq!(c.rust.code, 0);
    let web = read(&dir, "web.txt");
    assert!(web.contains("\n1 /ws/radium\n"), "{web}");
    assert!(web.contains("# 1001: no WebSocket listener\n"), "{web}");
}

/// DER: a tag, its length and its contents.
fn der(tag: u8, contents: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let n = contents.len();
    if n < 0x80 {
        out.push(n as u8);
    } else if n < 0x100 {
        out.extend([0x81, n as u8]);
    } else {
        out.extend([0x82, (n >> 8) as u8, n as u8]);
    }
    out.extend(contents);
    out
}

fn der_integer(n: &BigUint) -> Vec<u8> {
    let mut bytes = n.to_bytes_be();
    if bytes[0] & 0x80 != 0 {
        bytes.insert(0, 0);
    }
    der(0x02, &bytes)
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let v = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(v >> (18 - 6 * i) & 0x3f) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// A data root of the test data root's confs whose `client.pem` is OpenRSC's own live key.
#[test]
fn a_pair_a_live_world_refuses_is_refused() {
    if common::data_root().is_none() {
        return;
    }
    let dir = case("known-key");
    let root = dir.join("root");
    std::fs::create_dir_all(&root).expect("the root");
    for f in ["connections.conf", "globalrules.txt"] {
        std::fs::copy(data_root().join(f), root.join(f)).expect("a data root file");
    }
    let openrsc = BigUint::parse_bytes(
        concat!(
            "7112866275597968156550007489163685737528267584779959617759901583041864787078477876689003422509099353805015",
            "177703670715380710894892460637136582066351659813"
        )
        .as_bytes(),
        10,
    )
    .expect("the modulus");
    let rsa = der(0x30, &[der_integer(&openrsc), der_integer(&BigUint::from(65537u32))].concat());
    let algorithm =
        der(0x30, &[&[0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01][..], &[0x05, 0x00]].concat());
    let spki = der(0x30, &[algorithm, der(0x03, &[&[0u8][..], &rsa].concat())].concat());
    let body = base64(&spki).as_bytes().chunks(64).map(|l| String::from_utf8_lossy(l).into_owned()).collect::<Vec<_>>();
    std::fs::write(
        root.join("client.pem"),
        format!("-----BEGIN PUBLIC KEY-----\n{}\n-----END PUBLIC KEY-----\n", body.join("\n")),
    )
    .expect("client.pem");
    let props = examples(&dir, &root, "");
    let mut args = vec![HOST, "out"];
    args.extend(props.iter().map(String::as_str));
    let c = compare(&dir, &args, Some("out"), &[]);
    assert_eq!(c.rust.code, 1);
    assert!(c.rust.stderr.starts_with("world 1's data root holds OpenRSC's own live key"), "{}", c.rust.stderr);
}

#[test]
fn a_directory_with_files_or_a_world_twice_is_refused() {
    if common::data_root().is_none() {
        return;
    }
    let dir = case("refused");
    let root = data_root();
    let props = examples(&dir, &root, "");
    let mut args = vec![HOST, "out"];
    args.extend(props.iter().map(String::as_str));
    let c = compare(&dir, &args, Some("out"), &[("out/web.txt", "kept\n")]);
    assert_eq!(c.rust.code, 1);
    assert_eq!(c.files, 1);
    assert_eq!(std::fs::read_to_string(dir.join("rust/out/web.txt")).expect("web.txt"), "kept\n");
    assert_eq!(c.rust.stderr, "out has files already; the pointers go into a new or empty directory\n");

    // Path.of's form of the directory in the message: runs of / as one, no trailing /.
    let mut args = vec![HOST, "a//b/"];
    args.extend(props.iter().map(String::as_str));
    let c = compare(&dir.join("slashes"), &args, Some("a"), &[("a/b/web.txt", "kept\n")]);
    assert_eq!(c.rust.stderr, "a/b has files already; the pointers go into a new or empty directory\n");

    let twice = [HOST, "out", props[0].as_str(), props[0].as_str()];
    let c = compare(&dir.join("twice"), &twice, Some("out"), &[]);
    assert_eq!((c.rust.code, c.rust.stderr.as_str()), (1, "world 1 is in two of the files\n"));
}

#[test]
fn a_bad_host_a_missing_file_or_too_few_arguments_is_refused() {
    if common::data_root().is_none() {
        return;
    }
    let dir = case("arguments");
    let root = data_root();
    let props = examples(&dir, &root, "");
    // ASCII hosts only: Java writes a refused host to standard error in the locale's charset.
    for (i, host) in
        ["-game.example.org", "game.example.org.", "game example.org", "", "game_example.org"].iter().enumerate()
    {
        let mut args = vec![*host, "out"];
        args.extend(props.iter().map(String::as_str));
        let c = compare(&dir.join(format!("host-{i}")), &args, Some("out"), &[]);
        assert_eq!(c.rust.code, 1);
        assert_eq!(c.rust.stderr, format!("the host is a name or an IPv4 address: {host}\n"));
    }
    let c =
        compare(&dir.join("missing"), &[HOST, "out", props[0].as_str(), "nowhere/kimchi.properties"], Some("out"), &[]);
    assert_eq!(
        (c.rust.code, c.rust.stderr.as_str()),
        (1, "Exception in thread \"main\" java.nio.file.NoSuchFileException: nowhere/kimchi.properties\n")
    );
    let c = compare(&dir.join("directory"), &[HOST, "out", "."], Some("out"), &[]);
    assert_eq!(c.rust.code, 1);
    for few in [&[][..], &[HOST][..], &[HOST, "out"][..]] {
        let c = compare(&dir.join(format!("few-{}", few.len())), few, Some("out"), &[]);
        assert_eq!(
            (c.rust.code, c.rust.stderr.as_str()),
            (2, "usage: ClientPointerTool <host> <out dir> <deployment.properties>...\n")
        );
    }
}
