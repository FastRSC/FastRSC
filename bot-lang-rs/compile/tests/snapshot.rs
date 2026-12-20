//! The compiler against its snapshot, tests/snapshot.json: for each of a curated set of programs (the lab's scripts, the
//! runtime corpus's, the lab's tests', programs of several files, and a catalogue of what the compiler refuses), the IR
//! it gave, byte for byte once the layout's white space is gone, or its errors in order. A change to what the compiler
//! gives is meant or not: when it is, write the snapshot again and read its diff.
//!
//! ```sh
//! cd web/frontend && node ../../bot-lang-rs/harness/compile-snapshot.ts
//! ```
//!
//! after building the compiler for WebAssembly (`:web:frontend:compilerWasm`), which that compiles with. It writes the
//! fuzz target's seeds too (fuzz/seeds/bot_compile).

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use bot_lang_compile::{Files, compile, compile_module};
use serde_json::Value;
use serde_json::value::RawValue;

/// An entry's fields, each as its text: `name`, `files` (each path's lines), `entry`, `run` (whether it is compiled to
/// run, with onTick), and `ir` or `errors` (`[file, at, end, message]`).
type Entry = HashMap<String, Box<RawValue>>;

fn field(e: &Entry, k: &str) -> Value {
    let raw = e.get(k).unwrap_or_else(|| panic!("an entry without `{k}`"));
    serde_json::from_str(raw.get()).unwrap_or_else(|err| panic!("`{k}`: {err}"))
}

fn name(e: &Entry) -> String {
    field(e, "name").as_str().expect("a name").to_owned()
}

fn files(e: &Entry) -> Files {
    let files = field(e, "files");
    let files = files.as_object().expect("files: by path");
    let text = |lines: &Value| {
        let lines = lines.as_array().expect("a file: lines").iter().map(|l| l.as_str().expect("a line"));
        lines.collect::<Vec<_>>().join("\n")
    };
    files.iter().map(|(path, lines)| (path.clone(), text(lines))).collect()
}

fn entry(e: &Entry) -> String {
    field(e, "entry").as_str().expect("an entry").to_owned()
}

/// JSON without the white space between its tokens.
fn tight(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    let (mut quoted, mut escaped) = (false, false);
    for c in json.chars() {
        if quoted {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                quoted = false;
            }
        } else if !c.is_ascii_whitespace() {
            quoted = c == '"';
            out.push(c);
        }
    }
    out
}

fn entries() -> Vec<Entry> {
    serde_json::from_str(include_str!("snapshot.json")).expect("snapshot.json")
}

#[test]
fn every_program_compiles_as_the_snapshot_has_it() {
    let entries = entries();
    let mut wrong = Vec::new();
    for e in &entries {
        let (files, entry) = (files(e), entry(e));
        let run = field(e, "run").as_bool().expect("run");
        let compiled = if run { compile(&files, &entry) } else { compile_module(&files, &entry) };
        let got = match compiled {
            Ok(c) => c.ir_json(),
            Err(es) => Value::from_iter(es.iter().map(|e| {
                Value::from(vec![
                    Value::from(e.file.as_str()),
                    Value::from(e.at),
                    Value::from(e.end),
                    Value::from(e.message.as_str()),
                ])
            }))
            .to_string(),
        };
        let want = match e.get("ir") {
            Some(ir) => tight(ir.get()),
            None => field(e, "errors").to_string(),
        };
        if got != want {
            let text: String = files.iter().map(|(p, t)| format!("//@file {p}\n{t}\n")).collect();
            wrong.push(format!("--- {}:\n{text}\n--- the snapshot:\n{want}\n--- now:\n{got}\n", name(e)));
        }
    }
    let shown: String = wrong.iter().take(8).cloned().collect();
    assert!(
        wrong.is_empty(),
        "{} of {} programs compile otherwise than the snapshot has them; if that is meant, write it again (this file's \
         doc):\n{shown}",
        wrong.len(),
        entries.len()
    );
}

/// The snapshot holds the library and each of the lab's scripts and the corpus's as they are now.
#[test]
fn the_snapshot_has_every_script_as_it_is() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dirs = [
        ("", root.join("web/frontend/src/lab/bots/scripts")),
        ("corpus: scripts/", root.join("bot-lang-rs/harness/scripts")),
    ];
    let snapshot: HashMap<String, String> =
        entries().iter().map(|e| (name(e), files(e).remove(&entry(e)).unwrap_or_default())).collect();
    let mut stale = BTreeSet::new();
    for (prefix, dir) in dirs {
        for f in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
            let path = f.expect("a file").path();
            let file = path.file_name().and_then(|n| n.to_str()).expect("a name").to_owned();
            if !file.ends_with(".ts") || file.ends_with(".d.ts") {
                continue;
            }
            let src = std::fs::read_to_string(&path).expect("a script");
            let name = format!("{prefix}{file}");
            if snapshot.get(&name) != Some(&src) {
                stale.insert(name);
            }
        }
    }
    assert!(stale.is_empty(), "the snapshot has other text for {stale:?}: write it again (snapshot.rs's doc)");
}
