use super::configs::{self, Setup};
use super::install::{self, Installer, MARKER};
use super::launch;
use super::*;
use fastrsc_cli::json::{self, Map, Value};
use fastrsc_cli::release::{Artifact, Runtime};
use fastrsc_cli::site::{Character, Me};
use num_bigint::BigUint;
use std::fs;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

const T1: &str = "abcdefghij0123456789";
const T2: &str = "bcdefghij0123456789a";

pub(crate) fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "fastrsc-gui-test-{}-{}-{}",
        name,
        std::process::id(),
        fastrsc_cli::files::random_u64()
    ));
    fs::create_dir_all(&d).unwrap();
    fs::canonicalize(d).unwrap()
}

fn read(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {}", p.display(), e))
}

fn write(p: &Path, text: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn client(
    id: &str,
    name: &str,
    runtime: Option<&str>,
    main: &str,
    folder: Option<&str>,
    by_hand: bool,
    examples: Option<&str>,
    scripts: Option<&str>,
    accounts: Option<&str>,
) -> Client {
    Client {
        id: id.into(),
        name: name.into(),
        version: "v3".into(),
        runtime: runtime.map(Into::into),
        main: main.into(),
        folder: folder.map(Into::into),
        accounts: accounts.map(Into::into),
        realms: vec![],
        artifacts: vec![],
        by_hand,
        examples: examples.map(Into::into),
        scripts: scripts.map(Into::into),
    }
}

fn setup(token: &str, played: Option<&str>, names: &[&str]) -> Setup {
    Setup {
        token: token.into(),
        port: 43595,
        characters: names.iter().map(|n| n.to_string()).collect(),
        played: played.map(Into::into),
        rsa_exponent: BigUint::from(65537u32),
        rsa_modulus: BigUint::from(1234567u32),
    }
}

fn owner(p: &Path) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let m = fs::metadata(p).unwrap().permissions().mode();
        let b = |bit: u32, c: char| if m & bit != 0 { c } else { '-' };
        format!("{}{}{}", b(0o400, 'r'), b(0o200, 'w'), b(0o100, 'x'))
    }
    #[cfg(not(unix))]
    {
        let _ = p;
        String::new()
    }
}

// ---- the Java launcher's vectors ----

fn vectors() -> Map {
    let path = format!("{}/tests/vectors/clients.json", env!("CARGO_MANIFEST_DIR"));
    json::object(&read(Path::new(&path))).unwrap()
}

fn opt(m: &Map, k: &str) -> Option<String> {
    m.string_or(k, None)
}

fn strings(v: &Value) -> Vec<String> {
    match v {
        Value::List(l) => l.iter().map(|s| if let Value::Str(s) = s { s.clone() } else { panic!("{:?}", s) }).collect(),
        other => panic!("not strings: {:?}", other),
    }
}

/// Every file and folder under `root` but itself, as the Java vectors list them.
fn tree(root: &Path) -> Vec<Value> {
    fn walk(root: &Path, at: &Path, out: &mut Vec<(String, bool, PathBuf)>) {
        for e in fs::read_dir(at).unwrap().flatten() {
            let p = e.path();
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            let dir = p.is_dir();
            out.push((rel, dir, p.clone()));
            if dir {
                walk(root, &p, out);
            }
        }
    }
    let mut all = Vec::new();
    walk(root, root, &mut all);
    all.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    let hide = root.display().to_string();
    all.into_iter()
        .map(|(rel, dir, p)| {
            Value::List(vec![
                Value::Str(if dir { format!("{}/", rel) } else { rel }),
                Value::Str(if dir { String::new() } else { read(&p).replace(&hide, "<root>") }),
                Value::Str(owner(&p)),
            ])
        })
        .collect()
}

#[cfg(unix)]
#[test]
fn client_folders_are_readied_as_the_java_launcher_readies_them() {
    let v = vectors();
    let root = temp("vectors");
    for s in v.maps("scenarios").unwrap() {
        let name = s.string("name").unwrap();
        let at = root.join(&name);
        let hide = |s: &str| s.replace(&at.display().to_string(), "<root>");
        let c = s.map("client").unwrap();
        let client = Client {
            id: c.string("id").unwrap(),
            name: c.string("name").unwrap(),
            version: c.string("version").unwrap(),
            runtime: opt(c, "runtime"),
            main: c.string("main").unwrap(),
            folder: opt(c, "folder"),
            accounts: opt(c, "accounts"),
            realms: vec![],
            artifacts: vec![],
            by_hand: c.is_true("byHand"),
            examples: opt(c, "examples"),
            scripts: opt(c, "scripts"),
        };
        let install = at.join("clients").join(&client.id).join(&client.version);
        for (k, t) in &s.map("install").unwrap().0 {
            write(&resolve(&install, k), &strings(&Value::List(vec![t.clone()]))[0]);
        }
        let folders = at.join("FastRSC/Kimchi");
        for (i, st) in s.maps("steps").unwrap().into_iter().enumerate() {
            for (k, t) in &st.map("edits").unwrap().0 {
                write(&resolve(&at, k), &strings(&Value::List(vec![t.clone()]))[0]);
            }
            for d in st.strings("deletes").unwrap() {
                fs::remove_file(resolve(&at, &d)).unwrap();
            }
            let setup = match st.get("setup") {
                Some(Value::Map(su)) => Some(Setup {
                    token: su.string("token").unwrap(),
                    port: su.number("port").unwrap() as u16,
                    characters: su.strings("characters").unwrap(),
                    played: opt(su, "played"),
                    rsa_exponent: su.string("exponent").unwrap().parse().unwrap(),
                    rsa_modulus: su.string("modulus").unwrap().parse().unwrap(),
                }),
                _ => None,
            };
            let java = opt(st, "java").map(PathBuf::from);
            let windows = st.is_true("windows");
            let folder = launch::folder(&client, &install, java.as_deref(), &folders, setup.as_ref(), windows)
                .unwrap_or_else(|e| panic!("{} step {}: {}", name, i, e));
            let want = st.map("result").unwrap();
            let what = format!("{} step {}", name, i);
            assert_eq!(hide(&folder.display().to_string()), want.string("folder").unwrap(), "{}", what);
            let command: Vec<String> = launch::command(&client, &install, java.as_deref(), Some(&folder))
                .unwrap()
                .iter()
                .map(|a| hide(a))
                .collect();
            assert_eq!(command, want.strings("command").unwrap(), "{}", what);
            let played =
                launch::played(&client, Some(&folder), setup.as_ref().and_then(|s| s.played.as_deref())).unwrap();
            assert_eq!(played, want.strings("played").unwrap(), "{}", what);
            let got = tree(&at);
            let Some(Value::List(expected)) = want.get("tree") else { panic!("{}: no tree", what) };
            for (g, e) in got.iter().zip(expected.iter()) {
                assert_eq!(g, e, "{}", what);
            }
            assert_eq!(got.len(), expected.len(), "{}: {:?}", what, got);
        }
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_vectors_key_is_the_launchers_own() {
    let v = vectors();
    let s = &v.maps("scenarios").unwrap()[0];
    let su = s.maps("steps").unwrap()[0].map("setup").unwrap().clone();
    let keys = fastrsc_cli::tunnel::launcher_keys();
    assert_eq!(su.string("modulus").unwrap(), keys.modulus.to_string());
    let d = Directory::default();
    let made = Setup::of(&d, "kimchi", T1, 43595, Some("Wren"));
    assert_eq!(made.rsa_exponent, BigUint::from(65537u32));
    assert_eq!(made.rsa_modulus.bits(), 512, "rsc-c's limit");
    assert!(made.characters.is_empty(), "signed out: no characters");
}

// ---- MachineStoreTest ----

#[test]
fn two_realms_clients_share_no_path_and_a_regenerate_leaves_a_folder_of_no_realm_alone() {
    let dir = temp("realms");
    let places = Places::of(&|_| None, "linux", "x64", &dir, None);
    let folders = dir.join("FastRSC");
    assert_eq!(places.folders, folders);
    let idle = client(
        "idlersc",
        "IdleRSC",
        Some("jdk-27"),
        "IdleRSC.jar",
        Some("IdleRSC"),
        false,
        None,
        Some("scripts"),
        Some("idlersc"),
    );
    let java = client(
        "java",
        "Java client",
        Some("jdk-27"),
        "Open_RSC_Client.jar",
        Some("Java"),
        false,
        None,
        None,
        Some("java"),
    );
    let idle_install = dir.join("clients/idlersc/v3");
    let java_install = dir.join("clients/java/v3");
    write(&idle_install.join("Cache/config.txt"), "stock\n");
    write(&java_install.join("Cache/config.txt"), "stock\n");
    let old = folders.join("IdleRSC/accounts/Wren.properties");
    write(&old, "account-name=Wren\naccount-password=old\n");

    let mut made = Vec::new();
    for (realm, port) in [("kimchi", 43595), ("radium", 43596)] {
        let mut s = setup(T1, Some("Wren"), &["Wren"]);
        s.port = port;
        let j = Some(Path::new("/j/java"));
        made.push(launch::folder(&idle, &idle_install, j, &realm_folders(&places, realm), Some(&s), false).unwrap());
        made.push(launch::folder(&java, &java_install, j, &realm_folders(&places, realm), Some(&s), false).unwrap());
    }
    assert_eq!(
        made,
        vec![
            folders.join("Kimchi/IdleRSC"),
            folders.join("Kimchi/Java"),
            folders.join("Radium/IdleRSC"),
            folders.join("Radium/Java")
        ]
    );
    assert_eq!(read(&folders.join("Kimchi/Java/Cache/port.txt")), "43595\n");
    assert_eq!(read(&folders.join("Radium/Java/Cache/port.txt")), "43596\n");
    assert_eq!(read(&folders.join("Kimchi/IdleRSC/Cache/port.txt")), "43595\n");
    assert_eq!(read(&folders.join("Kimchi/IdleRSC/Cache/config.txt")), "stock\n", "the install's Cache laid out");
    assert!(
        read(&folders.join("Radium/IdleRSC/accounts/Wren.properties")).contains("account-server-custom-port=43596\n")
    );

    let release =
        Release { format: 1, serial: 1, tag: "v3".into(), launcher: None, runtimes: vec![], clients: vec![idle, java] };
    fastrsc_cli::client_configs::token_everywhere(Some(&release), &folders, T2).unwrap();
    for realm in ["Kimchi", "Radium"] {
        assert!(
            read(&folders.join(realm).join("IdleRSC/accounts/Wren.properties"))
                .contains(&format!("account-password={}\n", T2))
        );
    }
    assert_eq!(read(&old), "account-name=Wren\naccount-password=old\n", "a client's folder of no realm is left alone");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_client_is_started_with_no_secret_in_its_arguments_and_a_native_one_is_its_program_or_its_windows_build() {
    let c = client("java", "Java client", None, "Open_RSC_Client.jar", None, false, None, None, None);
    assert_eq!(
        launch::command(&c, Path::new("/i"), Some(Path::new("/j/java")), None).unwrap(),
        vec!["/j/java", "-jar", "/i/Open_RSC_Client.jar"]
    );
    assert_eq!(
        launch::command(&c, Path::new("/i"), None, None).unwrap_err(),
        "Java client has no runtime for this system."
    );
    let dir = temp("native");
    let p = client("plutonium", "Plutonium", None, "plutonium", None, false, None, None, None);
    let unix = dir.join("unix");
    write(&unix.join("plutonium"), "");
    assert_eq!(launch::command(&p, &unix, None, None).unwrap(), vec![unix.join("plutonium").display().to_string()]);
    let windows = dir.join("windows");
    write(&windows.join("plutonium.exe"), "");
    assert_eq!(
        launch::command(&p, &windows, None, None).unwrap(),
        vec![windows.join("plutonium.exe").display().to_string()]
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_client_the_user_runs_by_hand_gets_its_folder_with_the_token_and_nothing_else_of_theirs_touched() {
    let dir = temp("by-hand");
    let c = client(
        "plutonium",
        "Plutonium",
        None,
        "plutonium",
        Some("Plutonium"),
        true,
        Some("scripts"),
        Some("scripts"),
        Some("plutonium"),
    );
    let install = dir.join("clients/plutonium/v3");
    write(&install.join("plutonium"), "");
    fs::create_dir_all(install.join("data")).unwrap();
    write(
        &install.join("settings.toml"),
        "[server]\naddress = \"game.example:43235\"\n\n[data]\ndirectory = \"data\"\n",
    );
    let folders = dir.join("FastRSC");
    let mine = folders.join("Plutonium/scripts/mine.py");
    write(&mine, "print('mine')\n");
    let f = launch::folder(&c, &install, None, &folders, Some(&setup(T1, Some("Wren"), &["Wren", "Robin"])), false)
        .unwrap();
    let wren = f.join("accounts/Wren.toml");
    let text = read(&wren);
    assert!(
        text.contains(&format!("user = \"Wren\"\npass = \"{}\"\nautologin = true\nenabled = true\n", T1)),
        "{}",
        text
    );
    assert!(text.ends_with("\n[script]\nname = \"skip_tutorial.py\"\n"), "{}", text);
    assert!(read(&f.join("accounts/Robin.toml")).contains("enabled = false\n"));
    write(&wren, "[account]\nuser = \"Wren\"\npass = \"old\"\nenabled = false\n\n[script]\nname = \"x.py\"\n");
    write(&f.join("accounts/Mine.toml"), "[account]\nuser = \"Mine\"\n");
    launch::folder(&c, &install, None, &folders, Some(&setup(T2, None, &["Wren", "Robin"])), false).unwrap();
    assert_eq!(
        read(&wren),
        format!("[account]\nuser = \"Wren\"\npass = \"{}\"\nenabled = false\n\n[script]\nname = \"x.py\"\n", T2),
        "only the password's line is the launcher's"
    );
    assert_eq!(read(&f.join("accounts/Mine.toml")), format!("[account]\nuser = \"Mine\"\npass = \"{}\"\n", T2));
    assert_eq!(
        read(&f.join("settings.toml")),
        "[server]\naddress = \"127.0.0.1:43595\"\n\n[data]\ndirectory = \"data\"\n"
    );
    assert_eq!(read(&install.join("data/RSA.json")), "{\"Exponent\":\"65537\",\"Modulus\":\"1234567\"}\n");
    assert_eq!(f, folders.join("Plutonium"));
    assert!(f.join("scripts").is_dir());
    assert_eq!(read(&mine), "print('mine')\n");
    #[cfg(unix)]
    assert_eq!(owner(&wren), "rw-");
    let run = read(&f.join("run-plutonium.sh"));
    assert!(
        run.ends_with(&format!("cd \"$dir\" && exec '{}' \"$@\"\n", install.join("plutonium").display())),
        "{}",
        run
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn each_realms_client_folder_holds_that_realms_characters_alone() {
    let dir = temp("each-realm");
    let ch = |a: &str, r: &str| Character {
        account: a.into(),
        realm: r.into(),
        combat_level: 3,
        total_level: 32,
        online: None,
    };
    let d = Directory {
        realms: vec![],
        worlds: vec![],
        me: Some(Me {
            user: "user".into(),
            user_label: "user".into(),
            session_label: "box".into(),
            characters: vec![ch("Wren", "kimchi"), ch("Robin", "kimchi"), ch("Wren", "radium"), ch("Ash", "radium")],
            worlds: vec![],
        }),
    };
    let c = client(
        "plutonium",
        "Plutonium",
        None,
        "plutonium",
        Some("Plutonium"),
        true,
        Some("scripts"),
        Some("scripts"),
        Some("plutonium"),
    );
    let install = dir.join("clients/plutonium/v3");
    fs::create_dir_all(&install).unwrap();
    let places = Places::of(&|_| None, "linux", "x64", Path::new("/h/u"), Some(&dir.join("home")));
    let login = Login { token: T1, token_file: Path::new("/t"), directory: &d };
    let kimchi = launch::folder(
        &c,
        &install,
        None,
        &realm_folders(&places, "kimchi"),
        Some(&setup_of(&login, "kimchi", 43595, "Robin")),
        false,
    )
    .unwrap();
    let radium = launch::folder(
        &c,
        &install,
        None,
        &realm_folders(&places, "radium"),
        Some(&setup_of(&login, "radium", 43596, "Ash")),
        false,
    )
    .unwrap();
    let accounts = |f: &Path| {
        let mut n: Vec<String> = fs::read_dir(f.join("accounts"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        n.sort();
        n
    };
    assert_eq!(accounts(&kimchi), vec!["Robin.toml", "Wren.toml"]);
    assert_eq!(accounts(&radium), vec!["Ash.toml", "Wren.toml"]);
    assert!(read(&kimchi.join("accounts/Robin.toml")).contains("enabled = true\n"));
    assert!(read(&kimchi.join("accounts/Wren.toml")).contains("enabled = false\n"));
    assert!(read(&radium.join("accounts/Wren.toml")).contains("enabled = false\n"));
    assert!(read(&kimchi.join("settings.toml")).contains("address = \"127.0.0.1:43595\"\n"));
    assert!(read(&radium.join("settings.toml")).contains("address = \"127.0.0.1:43596\"\n"));
    fs::remove_dir_all(dir).unwrap();
}

fn setup_of(login: &Login, realm: &str, port: u16, played: &str) -> Setup {
    let mut s = super::setup(login, realm, port, Some(played));
    s.rsa_exponent = BigUint::from(65537u32);
    s.rsa_modulus = BigUint::from(1234567u32);
    s
}

#[test]
fn each_client_is_pointed_at_the_realms_port() {
    let dir = temp("ports");
    let folders = dir.join("FastRSC");
    let install = dir.join("i");
    fs::create_dir_all(&install).unwrap();
    let s = setup(T1, Some("Wren"), &["Wren"]);
    let java = folders.join("Java");
    configs::write(Some("java"), &java, &install, &s).unwrap();
    assert_eq!(read(&java.join("Cache/ip.txt")), "127.0.0.1\n");
    assert_eq!(read(&java.join("Cache/port.txt")), "43595\n");
    let idle = folders.join("IdleRSC");
    configs::write(Some("idlersc"), &idle, &install, &s).unwrap();
    let account = read(&idle.join("accounts/Wren.properties"));
    assert!(
        account.contains("account-name=Wren\n") && account.contains(&format!("account-password={}\n", T1)),
        "{}",
        account
    );
    let apos = folders.join("APOS");
    write(&apos.join("bot.properties"), "font=x\nhost=game.example\n");
    configs::write(Some("apos"), &apos, &install, &s).unwrap();
    assert_eq!(read(&apos.join("bot.properties")), "font=x\nhost=127.0.0.1\nport=43595\n");
    assert!(read(&apos.join("accounts/Wren.properties")).ends_with(&format!("username=Wren\npassword={}\n", T1)));
    let rsc = folders.join("rsc-c");
    configs::write(Some("rsc-c"), &rsc, &install, &s).unwrap();
    assert_eq!(read(&rsc.join("worlds.cfg")), "FastRSC 127.0.0.1 43595 00010001 0012d687\n", "whole 32-bit words");
    let options = read(&rsc.join("options.ini"));
    assert!(options.contains(&format!("password = {}\n", T1)) && options.contains("username = Wren\n"), "{}", options);
    assert_eq!(configs::rsc_hex(&BigUint::from(0u32)), "00000000");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_bot_is_started_past_its_account_selector_for_the_character_played() {
    let dir = temp("selector");
    let folders = dir.join("FastRSC");
    let j = Some(Path::new("/j/java"));
    let idle = client(
        "idlersc",
        "IdleRSC",
        Some("jdk-27"),
        "IdleRSC.jar",
        Some("IdleRSC"),
        false,
        None,
        Some("scripts"),
        Some("idlersc"),
    );
    let f = launch::folder(
        &idle,
        &dir.join("clients/idlersc/v3"),
        j,
        &folders,
        Some(&setup(T1, Some("Mr Wren"), &["Mr Wren", "Robin"])),
        false,
    )
    .unwrap();
    assert_eq!(launch::played(&idle, Some(&f), Some("Mr Wren")).unwrap(), vec!["--auto-start", "--account", "Mr Wren"]);
    assert_eq!(launch::played(&idle, Some(&f), Some("mr wren")).unwrap(), vec!["--auto-start", "--account", "Mr Wren"]);
    assert!(launch::played(&idle, Some(&f), Some("Nobody")).unwrap().is_empty(), "no file: the selector, as by hand");
    assert!(launch::played(&idle, Some(&f), None).unwrap().is_empty());
    let apos =
        client("apos", "APOS", Some("jdk-27"), "bot.jar", Some("APOS"), false, None, Some("script"), Some("apos"));
    let a = launch::folder(
        &apos,
        &dir.join("clients/apos/v3"),
        j,
        &folders,
        Some(&setup(T1, Some("Wren"), &["Wren"])),
        false,
    )
    .unwrap();
    assert_eq!(launch::played(&apos, Some(&a), Some("Wren")).unwrap(), vec!["--username=Wren"]);
    assert!(
        launch::played(&apos, Some(&a), Some("Robin")).unwrap().is_empty(),
        "APOS stops on a --username of no file"
    );
    let java = client(
        "java",
        "Java client",
        Some("jdk-27"),
        "Open_RSC_Client.jar",
        Some("Java"),
        false,
        None,
        None,
        Some("java"),
    );
    assert!(launch::played(&java, Some(&folders.join("Java")), Some("Wren")).unwrap().is_empty());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_stock_scripts_sources_are_laid_out_and_updated_without_undoing_the_users_work() {
    let dir = temp("examples");
    let v1 = dir.join("v1/scripts");
    write(&v1.join("a.py"), "a1");
    write(&v1.join("b.py"), "b1");
    write(&v1.join("sub/c.py"), "c1");
    let ex = dir.join("FastRSC/Plutonium/examples");
    launch::examples(&v1, &ex).unwrap();
    assert_eq!(read(&ex.join("a.py")), "a1");
    assert_eq!(read(&ex.join("sub/c.py")), "c1");
    write(&ex.join("b.py"), "b mine");
    write(&ex.join("mine.py"), "mine");
    let v2 = dir.join("v2/scripts");
    write(&v2.join("a.py"), "a2");
    write(&v2.join("b.py"), "b2");
    launch::examples(&v2, &ex).unwrap();
    assert_eq!(read(&ex.join("a.py")), "a2", "an untouched file is the release's");
    assert_eq!(read(&ex.join("b.py")), "b mine", "an edited file is kept");
    assert_eq!(read(&ex.join("mine.py")), "mine", "an added file is kept");
    assert!(!ex.join("sub/c.py").exists(), "a dropped file the user left alone goes");
    write(&v2.join("b.py"), "b3");
    launch::examples(&v2, &ex).unwrap();
    assert_eq!(read(&ex.join("b.py")), "b mine", "still the user's");
    fs::remove_dir_all(dir).unwrap();
}

// ---- zips, checks and progress ----

/// A zip of `entries` (name, bytes, Unix mode or none), each deflated.
pub(crate) fn zip(entries: &[(&str, &[u8], Option<u32>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data, mode) in entries {
        let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(data).unwrap();
        let packed = e.finish().unwrap();
        let mut crc = crc32fast::Hasher::new();
        crc.update(data);
        let crc = crc.finalize();
        let local = out.len() as u32;
        let head = |sig: u32, central: bool| {
            let mut h = Vec::new();
            h.extend_from_slice(&sig.to_le_bytes());
            if central {
                h.extend_from_slice(&(if mode.is_some() { 0x031e_u16 } else { 0x0014 }).to_le_bytes());
            }
            h.extend_from_slice(&20u16.to_le_bytes());
            h.extend_from_slice(&0x0800u16.to_le_bytes());
            h.extend_from_slice(&8u16.to_le_bytes());
            h.extend_from_slice(&0u32.to_le_bytes());
            h.extend_from_slice(&crc.to_le_bytes());
            h.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            h.extend_from_slice(&(data.len() as u32).to_le_bytes());
            h.extend_from_slice(&(name.len() as u16).to_le_bytes());
            h.extend_from_slice(&0u16.to_le_bytes());
            if central {
                h.extend_from_slice(&[0; 6]);
                h.extend_from_slice(&(mode.unwrap_or(0) << 16).to_le_bytes());
                h.extend_from_slice(&local.to_le_bytes());
            }
            h.extend_from_slice(name.as_bytes());
            h
        };
        out.extend(head(0x0403_4b50, false));
        out.extend(&packed);
        central.extend(head(0x0201_4b50, true));
    }
    let at = out.len() as u32;
    out.extend(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&at.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

pub(crate) fn artifact(asset: &str, bytes: &[u8]) -> Artifact {
    use sha2::Digest;
    Artifact {
        os: "any".into(),
        arch: "any".into(),
        tag: "v1".into(),
        asset: asset.into(),
        sha256: fastrsc_cli::release::hex(&sha2::Sha256::digest(bytes)),
        size: bytes.len() as i64,
    }
}

#[test]
fn several_installs_are_one_measure_weighted_by_size() {
    let mut jar = artifact("fastrsc-launcher.jar", b"");
    jar.size = 1_000;
    let mut runtime = artifact("runtime-linux-x64.zip", b"x");
    runtime.size = 9_000;
    let mut other = artifact("client.zip", b"y");
    other.size = 5_000;
    let seen = Mutex::new(Vec::new());
    let p = install::across(vec![jar.clone(), runtime.clone()], |f| seen.lock().unwrap().push(f));
    p(&jar, 0.5);
    p(&jar, 1.0);
    p(&other, 1.0);
    p(&runtime, 0.5);
    p(&runtime, 1.0);
    drop(p);
    assert_eq!(seen.into_inner().unwrap(), vec![0.05, 0.1, 0.55, 1.0]);
}

#[test]
fn checking_and_unpacking_are_measured_to_the_end_and_keep_unix_modes() {
    let dir = temp("unzip");
    let mut seed = 1u64;
    let mut noise = |n: usize| {
        (0..n)
            .map(|_| {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                (seed >> 33) as u8
            })
            .collect::<Vec<u8>>()
    };
    let blobs: Vec<(String, Vec<u8>)> = (0..20).map(|i| (format!("lib/f{}", i), noise(40_000))).collect();
    let mut entries: Vec<(&str, &[u8], Option<u32>)> =
        blobs.iter().map(|(n, b)| (n.as_str(), b.as_slice(), None)).collect();
    entries.push(("bin/", b"", Some(0o040755)));
    entries.push(("bin/tool", b"#!/bin/sh\n", Some(0o100755)));
    entries.push(("bin/link", b"tool", Some(0o120777)));
    let bytes = zip(&entries);
    let z = dir.join("a.zip");
    fs::write(&z, &bytes).unwrap();
    let mut unpacked = Vec::new();
    install::unzip(&z, &dir.join("into"), &mut |f| unpacked.push(f)).unwrap();
    assert!(unpacked.len() > 10, "unpacking measured as it goes");
    assert!(unpacked.windows(2).all(|w| w[1] >= w[0]));
    assert_eq!(*unpacked.last().unwrap(), 1.0);
    assert_eq!(fs::read(dir.join("into/lib/f7")).unwrap(), blobs[7].1);
    #[cfg(unix)]
    {
        assert_eq!(owner(&dir.join("into/bin/tool")), "rwx", "an executable stays one");
        assert_eq!(owner(&dir.join("into/lib/f1")), "rw-");
        assert!(fs::symlink_metadata(dir.join("into/bin/link")).unwrap().is_file(), "a link is unpacked as a file");
    }
    let a = artifact("a.zip", &bytes);
    let mut checked = Vec::new();
    install::check(&z, &a, &mut |f| checked.push(f)).unwrap();
    assert_eq!(*checked.last().unwrap(), 1.0);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_file_not_the_one_signed_and_an_archive_reaching_out_are_refused() {
    let dir = temp("refused");
    let bytes = zip(&[("a.txt", b"a", None)]);
    let z = dir.join("a.zip");
    fs::write(&z, &bytes).unwrap();
    let a = artifact("a.zip", &bytes);
    let mut swapped = bytes.clone();
    let last = swapped.len() - 30;
    swapped[last] ^= 1;
    fs::write(&z, &swapped).unwrap();
    assert_eq!(install::check(&z, &a, &mut |_| {}).unwrap_err(), "a.zip is not the file the release signed");
    fs::write(&z, b"short").unwrap();
    assert_eq!(
        install::check(&z, &a, &mut |_| {}).unwrap_err(),
        format!("a.zip is 5 bytes, not the release's {}", bytes.len())
    );
    for evil in ["../evil.txt", "/etc/evil", "a/../../evil", "./", "a/.."] {
        fs::write(&z, zip(&[(evil, b"x", None)])).unwrap();
        assert_eq!(
            install::unzip(&z, &dir.join("into"), &mut |_| {}).unwrap_err(),
            format!("the archive's entry {} lands outside its folder", evil)
        );
    }
    assert!(!dir.join("evil.txt").exists());
    fs::write(&z, zip(&[("a/../b.txt", b"x", None)])).unwrap();
    install::unzip(&z, &dir.join("into"), &mut |_| {}).unwrap();
    assert_eq!(read(&dir.join("into/b.txt")), "x", "a path that stays inside is taken");
    fs::remove_dir_all(dir).unwrap();
}

// ---- installs from a loopback site ----

/// A website on loopback serving `files` by path: `/moved/<x>` answers 302 to `/release/<x>`, `/chunked/<x>` its file
/// chunked, an unknown path 404. The paths asked, in order.
pub(crate) struct Site {
    pub(crate) base: String,
    asked: Arc<Mutex<Vec<String>>>,
}

pub(crate) fn serve(files: Vec<(String, Vec<u8>)>) -> Site {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = asked.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let mut head = Vec::new();
            let mut b = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") && s.read(&mut b).map(|n| n == 1).unwrap_or(false) {
                head.push(b[0]);
            }
            let line = String::from_utf8_lossy(&head).lines().next().unwrap_or("").to_string();
            let path = line.split(' ').nth(1).unwrap_or("").to_string();
            seen.lock().unwrap().push(path.clone());
            let file = |p: &str| files.iter().find(|(n, _)| n == p).map(|(_, b)| b.clone());
            if let Some(rest) = path.strip_prefix("/moved/") {
                let _ = s.write_all(
                    format!("HTTP/1.1 302 Found\r\nLocation: /release/{}\r\nContent-Length: 0\r\n\r\n", rest)
                        .as_bytes(),
                );
            } else if let Some(body) = path.strip_prefix("/chunked/").and_then(file) {
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n");
                for c in body.chunks(7000) {
                    let _ = s.write_all(format!("{:x}\r\n", c.len()).as_bytes());
                    let _ = s.write_all(c);
                    let _ = s.write_all(b"\r\n");
                }
                let _ = s.write_all(b"0\r\n\r\n");
            } else if let Some(body) = path.strip_prefix("/release/").and_then(file) {
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes());
                let _ = s.write_all(&body);
            } else {
                let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
            }
        }
    });
    Site { base, asked }
}

fn leftovers(dir: &Path) -> Vec<String> {
    let mut n: Vec<String> = fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    n.sort();
    n
}

#[test]
fn an_artifact_is_downloaded_checked_unpacked_and_closed_by_its_marker_and_a_refused_one_leaves_nothing() {
    let dir = temp("install");
    let bytes = zip(&[("bin/idlersc", b"#!/bin/sh\n", None), ("Cache/x", b"x", None)]);
    let site = serve(vec![("client.zip".into(), bytes.clone())]);
    for (folder, how) in [("release", "plain"), ("moved", "a redirect"), ("chunked", "chunked")] {
        let api = SiteApi::new(&site.base, &format!("{}/{}/", site.base, folder), None);
        let mut c =
            client("idlersc", "IdleRSC", None, "bin/idlersc", Some("IdleRSC"), false, None, None, Some("idlersc"));
        c.version = format!("v-{}", folder);
        let a = artifact("client.zip", &bytes);
        let seen = Mutex::new(Vec::new());
        let progress = |_: &Artifact, f: f64| seen.lock().unwrap().push(f);
        let installer = Installer::new(&api, &dir.join("clients"), &progress);
        assert!(!installer.installed(&c, &a));
        let at = installer.install(&c, &a).unwrap_or_else(|e| panic!("{}: {}", how, e));
        assert_eq!(at, dir.join("clients/idlersc").join(&c.version));
        assert_eq!(read(&at.join(MARKER)), format!("{}\n", a.sha256), "{}", how);
        assert_eq!(read(&at.join("Cache/x")), "x");
        #[cfg(unix)]
        assert_eq!(owner(&at.join("bin/idlersc")), "rwx", "its program made executable");
        assert!(installer.installed(&c, &a));
        let seen = seen.into_inner().unwrap();
        assert!(seen.windows(2).all(|w| w[1] >= w[0]), "{}: {:?}", how, seen);
        assert!(seen.iter().any(|f| (install::DOWNLOAD..install::DOWNLOAD + install::CHECK).contains(f)), "{:?}", seen);
        assert_eq!(*seen.last().unwrap(), 1.0);
        assert_eq!(
            leftovers(&dir.join("clients/idlersc")),
            vec![c.version.clone()],
            "{}: the other versions removed",
            how
        );
    }
    assert!(site.asked.lock().unwrap().contains(&"/release/client.zip".to_string()), "the redirect followed");

    let api = SiteApi::new(&site.base, &format!("{}/release/", site.base), None);
    let installer = Installer::new(&api, &dir.join("clients"), &|_, _| {});
    let c = client("apos", "APOS", None, "apos", Some("APOS"), false, None, None, None);
    let mut wrong = artifact("client.zip", &bytes);
    wrong.sha256 = "0".repeat(64);
    assert_eq!(installer.install(&c, &wrong).unwrap_err(), "client.zip is not the file the release signed");
    assert!(leftovers(&dir.join("clients/apos")).is_empty(), "no install, no download, no staging left");
    let mut smaller = artifact("client.zip", &bytes);
    smaller.size -= 1;
    assert_eq!(
        installer.install(&c, &smaller).unwrap_err(),
        format!("client.zip is larger than the release's {} bytes", smaller.size)
    );
    assert_eq!(installer.install(&c, &artifact("gone.zip", b"")).unwrap_err(), "gone.zip: HTTP 404");
    assert!(leftovers(&dir.join("clients/apos")).is_empty());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_zip_that_is_the_clients_main_file_is_kept_as_it_was_signed() {
    let dir = temp("install-packed");
    let bytes = zip(&[("walk.wasm", b"\0asm", None)]);
    let site = serve(vec![("walker.zip".into(), bytes.clone())]);
    let api = SiteApi::new(&site.base, &format!("{}/release/", site.base), None);
    let installer = Installer::new(&api, &dir.join("clients"), &|_, _| {});
    let c = client("walker", "Walker", None, "walker.zip", None, false, None, None, None);
    let at = installer.install(&c, &artifact("walker.zip", &bytes)).unwrap();
    assert_eq!(fs::read(at.join("walker.zip")).unwrap(), bytes);
    assert!(!at.join("walk.wasm").exists(), "not unpacked");
    #[cfg(unix)]
    assert_eq!(owner(&at.join("walker.zip")), "rw-", "not made executable");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_runtime_is_installed_once_per_content_its_programs_executable_and_its_other_builds_removed() {
    let dir = temp("runtime");
    let bytes = zip(&[("bin/java", b"java", None), ("lib/jspawnhelper", b"h", None), ("lib/modules", b"m", None)]);
    let site = serve(vec![("runtime-linux-x64.zip".into(), bytes.clone())]);
    let api = SiteApi::new(&site.base, &format!("{}/release/", site.base), None);
    let rt =
        Runtime { id: "jdk-27".into(), artifact: artifact("runtime-linux-x64.zip", &bytes), java: "bin/java".into() };
    let runtimes = dir.join("runtimes");
    let old = runtimes.join("jdk-27-0123456789ab");
    write(&old.join(MARKER), "x\n");
    let other = runtimes.join("jdk-28-0123456789ab");
    write(&other.join(MARKER), "x\n");
    assert!(!install::runtime_installed(&rt, &runtimes));
    let installer = Installer::new(&api, &dir.join("clients"), &|_, _| {});
    let java = installer.install_runtime(&rt, &runtimes).unwrap();
    assert_eq!(java, runtimes.join(format!("jdk-27-{}", &rt.artifact.sha256[..12])).join("bin/java"));
    #[cfg(unix)]
    {
        assert_eq!(owner(&java), "rwx");
        assert_eq!(owner(&java.parent().unwrap().parent().unwrap().join("lib/jspawnhelper")), "rwx");
        assert_eq!(owner(&java.parent().unwrap().parent().unwrap().join("lib/modules")), "rw-");
    }
    assert!(!old.exists() && other.exists(), "its other build goes, another runtime's stays");
    let asked = site.asked.lock().unwrap().len();
    assert!(install::runtime_installed(&rt, &runtimes));
    installer.install_runtime(&rt, &runtimes).unwrap();
    assert_eq!(site.asked.lock().unwrap().len(), asked, "installed: nothing downloaded");
    let mut bad = rt.clone();
    bad.java = "bin/javaw.exe".into();
    assert_eq!(installer.install_runtime(&bad, &runtimes).unwrap_err(), "the runtime jdk-27 has no bin/javaw.exe");
    fs::remove_dir_all(dir).unwrap();
}

// ---- Play and Open folder ----

fn release_of(clients: Vec<Client>, runtimes: Vec<Runtime>) -> Release {
    Release { format: 1, serial: 1, tag: "v1".into(), launcher: None, runtimes, clients }
}

#[cfg(unix)]
#[test]
fn play_installs_readies_the_folder_and_starts_the_client_for_the_character() {
    let dir = temp("play");
    let program = b"#!/bin/sh\nprintf '%s\\n' \"$@\" > args.txt\nprintf '%s\\n' \"$FASTRSC_CHARACTER\" \"$FASTRSC_AUTOLOGIN\" \"$FASTRSC_TOKEN_FILE\" >> args.txt\necho started\n";
    let bytes = zip(&[("idlersc", program, Some(0o100755))]);
    let site = serve(vec![("client-idlersc.zip".into(), bytes.clone())]);
    let api = SiteApi::new(&site.base, &format!("{}/release/", site.base), None);
    let places = Places::of(&|_| None, "linux", "x64", Path::new("/h/u"), Some(&dir));
    let cx = Context { site: &api, places: &places, client_java: None };
    let mut c =
        client("idlersc", "IdleRSC", None, "idlersc", Some("IdleRSC"), false, None, Some("scripts"), Some("idlersc"));
    c.artifacts = vec![Artifact { os: "linux".into(), ..artifact("client-idlersc.zip", &bytes) }];
    let release = release_of(vec![c.clone()], vec![]);
    let ch =
        Character { account: "Wren".into(), realm: "kimchi".into(), combat_level: 3, total_level: 32, online: None };
    let d = Directory {
        me: Some(Me { user: "u".into(), user_label: "u".into(), session_label: "l".into(), characters: vec![ch], worlds: vec![] }),
        ..Default::default()
    };
    let token_file = dir.join("FastRSC/.token");
    let login = Login { token: T1, token_file: &token_file, directory: &d };
    let events = Mutex::new(Vec::new());
    let say = |e: Event| events.lock().unwrap().push(e);

    let outcome = play(&cx, &release, &c, "kimchi", 43595, "Wren", &login, &say).unwrap();
    let PlayOutcome::Started { said, .. } = outcome else { panic!("{:?}", outcome) };
    assert_eq!(said, "IdleRSC: Wren.");
    let events = events.into_inner().unwrap();
    assert_eq!(events.first(), Some(&Event::Began("Installing IdleRSC…".into())));
    assert_eq!(events.last(), Some(&Event::Ended));
    assert_eq!(events[events.len() - 2], Event::At(1.0));
    let folder = dir.join("FastRSC/Kimchi/IdleRSC");
    let args = folder.join("args.txt");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !read_or_empty(&args).ends_with(".token\n") && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(
        read(&args),
        format!("--auto-start\n--account\nWren\nWren\n1\n{}\n", token_file.display()),
        "its account on its command line, the character and the launch's login in its environment"
    );
    assert!(read(&folder.join("accounts/Wren.properties")).contains(&format!("account-password={}\n", T1)));
    assert!(!read(&folder.join("run-idlersc.sh")).contains(launch::AUTOLOGIN), "a start by hand logs in by hand");
    let log = dir.join("data/logs/idlersc-kimchi-Wren.log");
    while !read_or_empty(&log).contains("started") && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(read(&log), "started\n");

    let again = Mutex::new(Vec::new());
    play(&cx, &release, &c, "kimchi", 43595, "Wren", &login, &|e| again.lock().unwrap().push(e)).unwrap();
    assert!(again.into_inner().unwrap().is_empty(), "installed: no install shown");
    while read_or_empty(&log) != "started\nstarted\n" && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(read(&log), "started\nstarted\n", "appended to");

    let mut by_hand = c.clone();
    by_hand.by_hand = true;
    let outcome = play(&cx, &release, &by_hand, "kimchi", 43595, "Wren", &login, &|_| {}).unwrap();
    assert_eq!(
        outcome,
        PlayOutcome::ByHand {
            said: format!("IdleRSC is ready in {}: run run-idlersc.sh there.", folder.display()),
            folder: folder.clone(),
            unopened: format!(
                "IdleRSC is ready in {}, which could not be opened: run run-idlersc.sh there.",
                folder.display()
            ),
        }
    );

    let opened = open_folder(&cx, Some(&release), Some(&c), Some("kimchi"), 43595, &login, &|_| {}).unwrap().unwrap();
    assert_eq!(opened.said.as_deref(), Some(format!("IdleRSC's folder: {}", folder.display()).as_str()));
    let home = open_folder(&cx, None, None, None, 0, &login, &|_| {}).unwrap().unwrap();
    assert_eq!((home.folder.clone(), home.said), (dir.join("FastRSC"), None));
    assert_eq!(home.unopened, format!("Open {} in your file manager.", dir.join("FastRSC").display()));
    let mut no_folder = c.clone();
    no_folder.folder = None;
    assert_eq!(open_folder(&cx, Some(&release), Some(&no_folder), Some("kimchi"), 0, &login, &|_| {}).unwrap(), None);
    fs::remove_dir_all(dir).unwrap();
}

fn read_or_empty(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_default()
}

#[test]
fn play_says_why_it_cannot_start() {
    let dir = temp("refusals");
    let api = SiteApi::new("http://127.0.0.1:9/", "http://127.0.0.1:9/release/", None);
    let places = Places::of(&|_| None, "linux", "x64", Path::new("/h/u"), Some(&dir));
    let cx = Context { site: &api, places: &places, client_java: None };
    let d = Directory::default();
    let login = Login { token: T1, token_file: Path::new("/t"), directory: &d };
    let mut c =
        client("java", "Java client", Some("jdk-27"), "client.jar", Some("Java"), false, None, None, Some("java"));
    let release = release_of(vec![c.clone()], vec![]);
    assert_eq!(
        play(&cx, &release, &c, "kimchi", 43595, "Wren", &login, &|_| {}).unwrap_err(),
        "Java client has no build for this system."
    );
    let bytes = b"jar".to_vec();
    c.artifacts = vec![artifact("client.jar", &bytes)];
    let installed = dir.join("data/clients/java/v3");
    write(&installed.join("client.jar"), "jar");
    write(&installed.join(MARKER), &format!("{}\n", c.artifacts[0].sha256));
    assert_eq!(
        play(&cx, &release, &c, "kimchi", 43595, "Wren", &login, &|_| {}).unwrap_err(),
        "Java client has no runtime for this system."
    );
    assert_eq!(
        prepare_folder(&cx, &release, &c, "kimchi", 43595, &login, &|_| {}).unwrap_err(),
        "Java client has no runtime for this system."
    );
    let java = PathBuf::from("/nowhere/java");
    let cx = Context { client_java: Some(&java), ..cx };
    let err = play(&cx, &release, &c, "kimchi", 43595, "Wren", &login, &|_| {}).unwrap_err();
    assert!(err.starts_with("Java client could not start: Cannot run program \"/nowhere/java\""), "{}", err);
    assert!(install_runtimes(&cx, &release, &|_| panic!("nothing to install")).is_ok(), "--client-java: no runtime");

    assert_eq!(refusal(false, true, true, "kimchi", 1).as_deref(), Some("Sign in first."));
    assert_eq!(refusal(true, false, true, "kimchi", 1).as_deref(), Some("No release of the clients."));
    assert_eq!(refusal(true, true, false, "kimchi", 1).as_deref(), Some("Pick a character."));
    assert_eq!(refusal(true, true, true, "kimchi", 0).as_deref(), Some("Kimchi has no port: see Settings."));
    assert_eq!(refusal(true, true, true, "kimchi", 43595), None);
    assert_eq!(starting(&c), "Starting Java client…");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_runtimes_install_at_the_start_as_one_measure() {
    let dir = temp("runtimes");
    let a = zip(&[("bin/java", b"a", None)]);
    let b = zip(&[("bin/java", b"bb", None), ("lib/x", &[7u8; 3000], None)]);
    let site = serve(vec![("rt-a.zip".into(), a.clone()), ("rt-b.zip".into(), b.clone())]);
    let api = SiteApi::new(&site.base, &format!("{}/release/", site.base), None);
    let places = Places::of(&|_| None, "linux", "x64", Path::new("/h/u"), Some(&dir));
    let cx = Context { site: &api, places: &places, client_java: None };
    let rt = |id: &str, asset: &str, bytes: &[u8], os: &str| Runtime {
        id: id.into(),
        artifact: Artifact { os: os.into(), ..artifact(asset, bytes) },
        java: "bin/java".into(),
    };
    let release = release_of(
        vec![
            client("one", "One", Some("jdk-a"), "a.jar", None, false, None, None, None),
            client("two", "Two", Some("jdk-a"), "a.jar", None, false, None, None, None),
            client("three", "Three", Some("jdk-b"), "b.jar", None, false, None, None, None),
            client("four", "Four", None, "four", None, false, None, None, None),
        ],
        vec![
            rt("jdk-a", "rt-a.zip", &a, "linux"),
            rt("jdk-b", "rt-b.zip", &b, "any"),
            rt("jdk-b", "rt-w.zip", b"w", "windows"),
        ],
    );
    let events = Mutex::new(Vec::new());
    install_runtimes(&cx, &release, &|e| events.lock().unwrap().push(e)).unwrap();
    let events = events.into_inner().unwrap();
    assert_eq!(events.first(), Some(&Event::Began("Installing the runtime…".into())));
    assert_eq!(events.last(), Some(&Event::Ended));
    let fractions: Vec<f64> =
        events.iter().filter_map(|e| if let Event::At(f) = e { Some(*f) } else { None }).collect();
    assert!(fractions.windows(2).all(|w| w[1] >= w[0]), "{:?}", fractions);
    assert!((fractions.last().unwrap() - 1.0).abs() < 1e-9);
    assert!(install::runtime_installed(&release.runtimes[0], &runtimes(&places)));
    assert!(install::runtime_installed(&release.runtimes[1], &runtimes(&places)));
    assert_eq!(site.asked.lock().unwrap().len(), 2, "each runtime once");
    let again = Mutex::new(Vec::new());
    install_runtimes(&cx, &release, &|e| again.lock().unwrap().push(e)).unwrap();
    assert!(again.into_inner().unwrap().is_empty(), "installed: nothing shown");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_java_client_goes_without_gnomes_session_variable_only_on_a_linux_desktop_with_no_gnome_shell() {
    use super::launch::drops_gnome_session;
    assert!(drops_gnome_session(true, true, false), "Cinnamon: the variable set, no gnome-shell");
    assert!(!drops_gnome_session(true, true, true), "GNOME keeps it");
    assert!(!drops_gnome_session(true, false, false), "nothing to drop");
    assert!(!drops_gnome_session(false, true, false), "Linux alone");
}
