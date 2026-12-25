//! ScriptFiles against Java's own, from the vectors Java wrote (tests/vectors/ScriptFilesVectors.java): each path's
//! `valid`, and the refusals `write` and `rename` make before their transaction. A case Java's checks pass reaches the
//! transaction, which here takes the user's row: for no such user, refused as not found.

#[path = "../../backbone/tests/common/mod.rs"]
mod common;

use std::sync::Arc;
use std::time::Duration;

use common::Postgres;
use fastrsc_admin::accounts::{self, Accounts, Error, RealmRules};
use fastrsc_admin::hosted_refused::HostedRefused;
use fastrsc_admin::json::Value;
use fastrsc_admin::script_files::{self, ScriptFiles};
use fastrsc_backbone::bus::Mode;
use fastrsc_backbone::bus::pg_bus::PgBus;
use fastrsc_backbone::database::{self, Config, Database};
use fastrsc_backbone::deployment::Deployment;
use fastrsc_server::fault::Fault;

const PAIRS: &str = include_str!("vectors/script_files.pairs");

/// A vectors line's text: `\\`, `\r`, `\n` and `\xHH` (a character) unescaped.
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next().expect("an escape") {
            '\\' => out.push('\\'),
            'r' => out.push('\r'),
            'n' => out.push('\n'),
            'x' => {
                let hex: String = chars.by_ref().take(2).collect();
                out.push(char::from_u32(u32::from_str_radix(&hex, 16).expect("hex")).expect("a character"));
            }
            e => panic!("escape \\{e}"),
        }
    }
    out
}

/// `s` on one line, as the vectors write it.
fn escape(s: &str) -> String {
    let mut b = String::new();
    for c in s.chars() {
        match c {
            '\\' => b.push_str("\\\\"),
            '\r' => b.push_str("\\r"),
            '\n' => b.push_str("\\n"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => b.push_str(&format!("\\x{:02x}", c as u32)),
            c => b.push(c),
        }
    }
    b
}

/// The write cases of ScriptFilesVectors.java: path, text, base, api.
fn write_case(name: &str) -> (Option<String>, Option<String>, i64, i32) {
    let s = |v: &str| Some(v.to_string());
    match name {
        "bad_path" => (s("a//b"), s("x"), 0, 9),
        "null_path" => (None, s("x"), 0, 9),
        "null_text" => (s("a"), None, 0, 9),
        "nul_text" => (s("a"), s("x\0y"), 0, 9),
        "api_negative" => (s("a"), s("x"), 0, -1),
        "api_zero" => (s("a"), s("x"), 0, 0),
        "api_now" => (s("a"), s("x"), 0, fastrsc_admin::hosted_bots::API),
        "api_next" => (s("a"), s("x"), 0, fastrsc_admin::hosted_bots::API + 1),
        "most_bytes" => (s("a"), Some("x".repeat(128 * 1024)), 0, 9),
        "past_most_bytes" => (s("a"), Some("x".repeat(128 * 1024 + 1)), 0, 9),
        "past_most_multibyte" => (s("a"), Some("é".repeat(64 * 1024 + 1)), 0, 9),
        "most_multibyte" => (s("a"), Some("é".repeat(64 * 1024)), 0, 9),
        "bad_path_and_text" => (s(""), None, 0, -1),
        "empty_text" => (s("a"), s(""), 0, 9),
        other => panic!("no write case {other}"),
    }
}

/// The rename cases of ScriptFilesVectors.java: from, to.
fn rename_case(name: &str) -> (Option<&'static str>, Option<&'static str>) {
    match name {
        "same" => (Some("a/b"), Some("a/b")),
        "bad_from" => (Some(".a"), Some("b")),
        "bad_to" => (Some("a"), Some("b/")),
        "null_to" => (Some("a"), None),
        "other" => (Some("a"), Some("b")),
        "case" => (Some("a"), Some("A")),
        other => panic!("no rename case {other}"),
    }
}

/// `TreeMap.toString` of the details.
fn details(h: &HostedRefused) -> String {
    let mut d: Vec<(String, String)> = h
        .details()
        .iter()
        .map(|(k, v)| {
            let v = match v {
                Value::Long(n) => n.to_string(),
                Value::Str(s) => s.clone(),
                other => panic!("a detail {other:?}"),
            };
            (k.clone(), v)
        })
        .collect();
    d.sort();
    format!("{{{}}}", d.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(", "))
}

/// The answer as the vectors write it: a refusal before the transaction, or `passed` where the transaction refused
/// the user it takes.
fn shown<T: std::fmt::Debug>(r: Result<T, Error>) -> String {
    match r {
        Err(Error::Hosted(h)) if h.status() == 404 && h.message() == "no such user" => "= passed".to_string(),
        Err(Error::Hosted(h)) => format!("! {} {} {} {}", h.status(), h.error(), escape(h.message()), details(&h)),
        other => panic!("a refusal expected: {other:?}"),
    }
}

#[test]
fn script_files_check_as_javas() {
    let mut lines = PAIRS.lines();
    let mut calls: Vec<(String, String)> = Vec::new();
    while let Some(asked) = lines.next() {
        let answer = lines.next().expect("an answer");
        if let Some(path) = asked.strip_prefix("valid ? ") {
            let p = if path == "null" { None } else { Some(unescape(path)) };
            assert_eq!(answer, format!("= {}", script_files::valid(p.as_deref())), "{asked}");
        } else {
            calls.push((asked.to_string(), answer.to_string()));
        }
    }
    assert!(!calls.is_empty(), "the write and rename vectors");
    let Some(bin) = common::pg_bin() else { return };
    let pg = Postgres::start(&bin);
    let server = Config::of(&pg.host(), "postgres", "postgres", None, "script files vectors");
    let config = database::scratch(&server, "rscripts").expect("a scratch database");
    let db =
        Database::open_with(config, &fastrsc_backbone::migrations::all(), &mut |_| {}).expect("the database opens");
    let bus = Arc::new(PgBus::new(db.clone(), Mode::Stepped, Duration::from_millis(200)));
    let deployment = Deployment::new(db, bus, Duration::from_secs(30), Duration::from_secs(600));
    let scratch = std::env::temp_dir().join(format!("script-files-vectors-{}", std::process::id()));
    let accounts = Accounts::new(
        deployment.clone(),
        vec![("radium".to_string(), RealmRules::DEFAULT)],
        Box::new(|_| Err(accounts::Error::Thrown(Fault::illegal_state("no importer in this test")))),
        Arc::new(|_| None),
        scratch,
        Arc::new(|| 0),
    );
    let files: &ScriptFiles = accounts.scripts();
    for (asked, answer) in calls {
        let got = if let Some(name) = asked.strip_prefix("write ") {
            let (path, text, base, api) = write_case(name);
            shown(files.write(1, path.as_deref(), text.as_deref(), base, api))
        } else if let Some(name) = asked.strip_prefix("rename ") {
            let (from, to) = rename_case(name);
            shown(files.rename(1, from, to, 0))
        } else {
            panic!("not a vectors line: {asked}");
        };
        assert_eq!(answer, got, "{asked}");
    }
    deployment.close();
}
