//! The compiler against its snapshot, tests/snapshot.json: for each of a curated set of sources (the library, the lab's
//! scripts, the runtime corpus's, the lab's tests', and a catalogue of what the compiler refuses), the IR it gave, byte
//! for byte once the layout's white space is gone, or its errors in order. A change to what the compiler gives is meant
//! or not: when it is, write the snapshot again and read its diff.
//!
//! ```sh
//! cd web/frontend && node ../../bot-lang-rs/harness/compile-snapshot.ts
//! ```
//!
//! after building the compiler for WebAssembly (`:web:frontend:compilerWasm`), which that compiles with. It writes the
//! fuzz target's seeds too (fuzz/seeds/bot_compile).

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use bot_lang_compile::compile;
use serde_json::Value;
use serde_json::value::RawValue;

/// An entry's fields, each as its text: `name`, `lib`, `src` (its lines), and `ir` or `errors` (`[at, end, message]`).
type Entry = HashMap<String, Box<RawValue>>;

fn field(e: &Entry, k: &str) -> Value {
    let raw = e.get(k).unwrap_or_else(|| panic!("an entry without `{k}`"));
    serde_json::from_str(raw.get()).unwrap_or_else(|err| panic!("`{k}`: {err}"))
}

fn name(e: &Entry) -> String {
    field(e, "name").as_str().expect("a name").to_owned()
}

fn source(e: &Entry) -> String {
    let lines = field(e, "src");
    let lines = lines.as_array().expect("src: lines").iter().map(|l| l.as_str().expect("a line"));
    lines.collect::<Vec<_>>().join("\n")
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
fn every_source_compiles_as_the_snapshot_has_it() {
    let entries = entries();
    assert_eq!(name(&entries[0]), "library.ts", "the library first");
    let library = compile(&source(&entries[0]), None).unwrap_or_else(|e| panic!("the library: {e:?}")).library();
    let mut wrong = Vec::new();
    for e in &entries {
        let src = source(e);
        let lib = field(e, "lib").as_bool().expect("lib");
        let got =
            match compile(&src, if lib { Some(&library) } else { None }) {
                Ok(c) => c.ir_json(),
                Err(f) => Value::from_iter(f.errors().iter().map(|e| {
                    Value::from(vec![Value::from(e.at), Value::from(e.end), Value::from(e.message.as_str())])
                }))
                .to_string(),
            };
        let want = match e.get("ir") {
            Some(ir) => tight(ir.get()),
            None => field(e, "errors").to_string(),
        };
        if got != want {
            wrong.push(format!("--- {}:\n{src}\n--- the snapshot:\n{want}\n--- now:\n{got}\n", name(e)));
        }
    }
    let shown: String = wrong.iter().take(8).cloned().collect();
    assert!(
        wrong.is_empty(),
        "{} of {} sources compile otherwise than the snapshot has them; if that is meant, write it again (this file's \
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
    let snapshot: HashMap<String, String> = entries().iter().map(|e| (name(e), source(e))).collect();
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
