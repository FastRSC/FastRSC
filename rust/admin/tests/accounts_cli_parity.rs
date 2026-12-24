//! `AccountsCli` and `UsersCli` against Java's: the same command lines run through Java's `main`, a JVM each, and
//! through [`accounts_cli::run`] and [`users_cli::run`], each side on a database of its own, and their exit codes,
//! standard output and standard error compared. Masked: an instant (the commands stamp bans and mutes by the system's
//! clock), the side's own directory, the frames of an uncaught throwable's stack trace, which Java prints below its
//! first line and Rust does not, and the random values each side draws (a user's handle, a session's cookie).

#[path = "../../backbone/tests/common/mod.rs"]
mod common;
mod parity_kit;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use common::Postgres;
use fastrsc_admin::{accounts_cli, users_cli};
use fastrsc_backbone::database::{self, Config, Database};

/// The command lines after the config file, `{dir}` the side's own directory.
const SCRIPT: &[&[&str]] = &[
    &[],
    &["lookup"],
    &["create", "Bob", "--password-file", "{dir}/pw", "--ip", "10.0.0.1"],
    &["create", "Bob", "--password-file", "{dir}/pw"],
    &["name", "Bob"],
    &["name", "Fresh"],
    &["name", "Mod Bob"],
    &["name", "x"],
    &["create", "Mod Bob", "--password-file", "{dir}/pw"],
    &["create", "Short", "--password-file", "{dir}/short"],
    &["create", "Gone", "--password-file", "{dir}/missing"],
    &["group", "Bob", "moderator"],
    &["group", "Bob", "radium", "3"],
    &["group", "Bob", "owner"],
    &["group", "Bob", "Wizard"],
    &["group", "Bob", "0", "--owner"],
    &["group", "Nobody", "3"],
    &["ban", "Bob", "-1"],
    &["ban", "Bob", "30", "--by", "a mod"],
    &["ban", "Bob", "0"],
    &["ban", "Bob", "-5"],
    &["ban", "Bob", "30", "--realm", "kimchi"],
    &["ban", "Bob"],
    &["ban", "Bob", "soon"],
    &["ban", "Bob", "5", "--color", "red"],
    &["ban", "Bob", "5", "--by"],
    &["unban", "Bob", "--realm", "kimchi"],
    &["unban", "Bob"],
    &["unban", "Bob"],
    &["unban", "Nobody"],
    &["mute", "Bob", "-1", "--global-chat"],
    &["mute", "Bob", "10"],
    &["mute", "Bob", "0"],
    &["mute", "Bob", "-2"],
    &["mute", "Bob", "5", "--realm", "radium"],
    &["password", "Bob", "--password-file", "{dir}/pw2"],
    &["password", "Bob", "--password-file", "{dir}/short"],
    &["password", "Nobody", "--password-file", "{dir}/pw2"],
    &["rename", "Bob", "Robert", "--reason", "asked"],
    &["rename", "Robert", "Robert"],
    &["rename", "Nobody", "Someone"],
    &["rename", "Robert", "Mod Rob"],
    &["rename", "Robert", "Rob Two", "--inappropriate", "--by", "a mod"],
    &["lookup", "rob two"],
    &["lookup", "Nobody"],
    &["create", "SHAR", "--password-file", "{dir}/pw"],
    &["name", "Shar"],
    &["create", "Shar", "--password-file", "{dir}/pw", "--admin-only"],
    &["rename", "Rob Two", "shar"],
    &["create", "Kid", "--user", "account:Rob Two"],
    &["create", "Kid Two", "--user", "account:Nobody"],
    &["create", "Kid Three", "--user", "#999"],
    &["lookup", "Kid"],
    &["create", "Bot One", "--password-file", "{dir}/pw"],
    &["create", "Bot Two", "--password-file", "{dir}/pw"],
    &["tokens", "{dir}/names", "--out", "{dir}/tokens.tsv", "--days", "7"],
    &["tokens", "{dir}/names", "--out", "{dir}/tokens.tsv", "--days", "0"],
    &["tokens", "{dir}/names", "--out", "{dir}/tokens.tsv", "--days", "many"],
    &["tokens", "{dir}/names"],
    &["tokens", "{dir}/nobody", "--out", "{dir}/none.tsv"],
    &["tokens", "{dir}/missing", "--out", "{dir}/none.tsv"],
    &["explode", "Bob"],
    &["lookup", "Bot One", "extra"],
];

/// `UsersCli`'s command lines, run after [`SCRIPT`] on the accounts it made.
const USERS: &[&[&str]] = &[
    &[],
    &["show"],
    &["show", "account:Rob Two"],
    &["show", "#1"],
    &["show", "#999"],
    &["show", "handle:nope"],
    &["show", "account:Nobody"],
    &["new", "Fresh User"],
    &["new", "  "],
    &["show", "label:Fresh User"],
    &["link", "label:Fresh User", "discord", "1001"],
    &["link", "account:Bot One", "discord", "1001"],
    &["link", "account:Bot One", "discord", "1001", "--move"],
    &["show", "discord:1001"],
    &["unlink", "account:Bot One", "discord"],
    &["unlink", "account:Bot One", "discord"],
    &["link", "account:Bot One", "discord"],
    &["group", "account:Bot Two", "Moderator"],
    &["group", "account:Bot Two", "owner"],
    &["group", "account:Bot Two", "Wizard"],
    &["online-limit", "account:Bot Two", "3"],
    &["online-limit", "account:Bot Two", "default"],
    &["online-limit", "account:Bot Two", "many"],
    &["give", "Bot Two", "label:Fresh User"],
    &["give", "Bot Two", "label:Fresh User", "--last"],
    &["give", "Nobody", "label:Fresh User"],
    &["delete-user", "account:Kid"],
    &["policy"],
    &["policy", "--default-online-limit", "5", "--create-burst", "4"],
    &["policy", "--accounts-need-login", "maybe"],
    &["policy", "--default-online-limit"],
    &["session", "account:Bot One"],
    &["session", "account:Bot One", "--hours", "25"],
    &["session", "account:Bot One", "--hours", "x"],
    &["session", "account:Nobody"],
    &["show", "account:Bot One"],
    &["explode"],
    &["show", "#1", "--color"],
];

struct Ran {
    code: i32,
    out: String,
    err: String,
}

/// A side's directory: its config file on its own database, the data root of empty confs, and the files the commands
/// read.
fn side(root: &Path, name: &str, pg: &Postgres, database: &str) -> PathBuf {
    let dir = root.join(name);
    let data = dir.join("root");
    std::fs::create_dir_all(&data).expect("the data root");
    std::fs::write(data.join("connections.conf"), "").expect("written");
    std::fs::write(data.join("empty.conf"), "").expect("written");
    let url = format!("jdbc:postgresql://{}/{database}", pg.host());
    let lines = [
        format!("database.url = {url}"),
        "database.user = postgres".to_string(),
        "database.pool = 2".to_string(),
        "realms = radium, kimchi".to_string(),
        "world.1.name = Authentic 1".to_string(),
        "world.1.realm = radium".to_string(),
        "world.1.data_root = root".to_string(),
        "world.1.conf = empty.conf".to_string(),
        "world.6.name = Cabbage 1".to_string(),
        "world.6.realm = kimchi".to_string(),
        "world.6.data_root = root".to_string(),
        "world.6.conf = empty.conf".to_string(),
        String::new(),
    ];
    std::fs::write(dir.join("tools.properties"), lines.join("\n")).expect("written");
    std::fs::write(dir.join("pw"), "hunter22\n").expect("written");
    std::fs::write(dir.join("pw2"), "newpass1\r\nignored\n").expect("written");
    std::fs::write(dir.join("short"), "abc\n").expect("written");
    std::fs::write(dir.join("names"), "Bot One\n# a comment\n\n  bot two  \n").expect("written");
    std::fs::write(dir.join("nobody"), "Nobody\n").expect("written");
    dir
}

fn args(dir: &Path, line: &[&str]) -> Vec<String> {
    let d = dir.to_str().expect("a path");
    std::iter::once(format!("{d}/tools.properties")).chain(line.iter().map(|a| a.replace("{dir}", d))).collect()
}

fn java(jar: &Path, class: &str, dir: &Path, line: &[&str]) -> Ran {
    let ran = Command::new(common::java())
        .arg("-Duser.timezone=UTC")
        .arg("-cp")
        .arg(jar)
        .arg(class)
        .args(args(dir, line))
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()
        .expect("java starts");
    Ran {
        code: ran.status.code().expect("an exit code"),
        out: String::from_utf8(ran.stdout).expect("UTF-8"),
        err: String::from_utf8(ran.stderr).expect("UTF-8"),
    }
}

type Main = fn(&[String], &mut dyn std::io::Write, &mut dyn std::io::Write) -> i32;

fn rust(main: Main, dir: &Path, line: &[&str]) -> Ran {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = main(&args(dir, line), &mut out, &mut err);
    Ran { code, out: String::from_utf8(out).expect("UTF-8"), err: String::from_utf8(err).expect("UTF-8") }
}

/// `Instant.toString`'s shape, `yyyy-mm-ddThh:mm:ss[.fraction]Z`, as `<instant>`.
fn instants(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        let date = b.len() >= i + 20
            && b[i..i + 4].iter().all(u8::is_ascii_digit)
            && b[i + 4] == b'-'
            && b[i + 7] == b'-'
            && b[i + 10] == b'T'
            && b[i + 13] == b':'
            && b[i + 16] == b':';
        if date && let Some(z) = s[i..].find('Z') {
            out.push_str("<instant>");
            i += z + 1;
            continue;
        }
        let c = s[i..].chars().next().expect("a character");
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// What one side said, masked: its directory as `<dir>`, an instant, and a stack trace's frames.
fn shown(r: &Ran, dir: &Path) -> String {
    let d = dir.to_str().expect("a path");
    let err: Vec<&str> = r
        .err
        .lines()
        .filter(|l| !l.starts_with("\tat ") && !l.starts_with("\t... ") && !l.starts_with("Caused by: "))
        .collect();
    let text = format!("exit {}\n-- out\n{}-- err\n{}\n", r.code, r.out, err.join("\n"));
    instants(&text.replace(d, "<dir>"))
}

#[test]
fn the_commands_say_what_javas_say() {
    let Some(bin) = common::pg_bin() else { return };
    let Some(server) = common::server_jar() else { return };
    let jar = parity_kit::deployment_jar(&server);
    let pg = Postgres::start(&bin);
    let scratch = |prefix: &str| -> Config {
        let server = Config::of(&pg.host(), "postgres", "postgres", None, "fastrsc accounts cli parity");
        let config = database::scratch(&server, prefix).expect("a scratch database");
        Database::open_with(config.clone(), &fastrsc_backbone::migrations::all(), &mut |_| {})
            .expect("the schema")
            .close();
        config
    };
    let (java_db, rust_db) = (scratch("jcli"), scratch("rcli"));
    let root = std::env::temp_dir().join(format!("fastrsc-accounts-cli-parity-{}", std::process::id()));
    let java_dir = side(&root, "j", &pg, &java_db.database);
    let rust_dir = side(&root, "r", &pg, &rust_db.database);
    let mut differences = Vec::new();
    let mut javas = Vec::new();
    for line in SCRIPT {
        let j = shown(&java(&jar, "fastrsc.backbone.admin.AccountsCli", &java_dir, line), &java_dir);
        let r = shown(&rust(accounts_cli::run, &rust_dir, line), &rust_dir);
        if j != r {
            differences.push(format!("{line:?}:\njava:\n{j}rust:\n{r}"));
        }
        javas.push(j);
    }
    // The script reaches each answer: a command done, a refusal, a usage error and a throwable.
    assert!(javas[2].starts_with("exit 0\n-- out\nmade Bob (identity 1, user #1)"), "{}", javas[2]);
    for code in ["exit 0\n", "exit 1\n", "exit 2\n"] {
        assert!(javas.iter().any(|j| j.starts_with(code)), "no {code}");
    }
    assert!(javas.iter().any(|j| j.contains("refused: ")), "no refusal");
    assert!(javas.iter().any(|j| j.contains("Exception in thread \"main\"")), "no throwable");
    // Each side's users' handles, in the order they were first seen, read after each command: a user a command
    // deletes is named by the commands before.
    let handles = |config: &Config, seen: &mut Vec<String>| {
        let db = Database::reader(config.clone());
        let now = db
            .tx(|c| {
                let mut out = Vec::new();
                for r in c.query("SELECT handle FROM users ORDER BY id", &[])? {
                    out.push(fastrsc_backbone::sql::get::string(&r, 1)?);
                }
                Ok(out)
            })
            .expect("the handles");
        db.close();
        for h in now {
            if !seen.contains(&h) {
                seen.push(h);
            }
        }
    };
    let (mut java_users, mut rust_users) = (Vec::new(), Vec::new());
    let (mut java_handles, mut rust_handles) = (Vec::new(), Vec::new());
    handles(&java_db, &mut java_handles);
    handles(&rust_db, &mut rust_handles);
    for line in USERS {
        java_users.push(shown(&java(&jar, "fastrsc.backbone.admin.UsersCli", &java_dir, line), &java_dir));
        rust_users.push(shown(&rust(users_cli::run, &rust_dir, line), &rust_dir));
        handles(&java_db, &mut java_handles);
        handles(&rust_db, &mut rust_handles);
    }
    let java_masks = parity_kit::Masks::of(&java_users, &java_handles);
    let rust_masks = parity_kit::Masks::of(&rust_users, &rust_handles);
    for (line, (j, r)) in
        USERS.iter().zip(java_masks.lines(&java_users, false).iter().zip(rust_masks.lines(&rust_users, false)))
    {
        if *j != r {
            differences.push(format!("users {line:?}:\njava:\n{j}rust:\n{r}"));
        }
    }
    assert!(java_users.iter().any(|j| j.starts_with("exit 0\n")), "no user command done");
    let read = |dir: &Path| {
        let text = std::fs::read_to_string(dir.join("tokens.tsv")).expect("the tokens");
        text.lines().map(|l| l.split('\t').next().expect("a name").to_string()).collect::<Vec<_>>()
    };
    assert_eq!(read(&java_dir), read(&rust_dir), "the tokens file's names");
    let mode = |dir: &Path| {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(dir.join("tokens.tsv")).expect("the file").permissions().mode() & 0o777
    };
    assert_eq!(mode(&java_dir), mode(&rust_dir), "the tokens file's mode");
    println!("{} command lines, {} differences", SCRIPT.len() + USERS.len(), differences.len());
    let _ = std::fs::remove_dir_all(&root);
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
