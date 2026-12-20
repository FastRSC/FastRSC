//! The compiler's exports to JavaScript (web/frontend/src/lab/bots/lang/compiler.ts), plain functions over one shared
//! buffer: the caller writes UTF-8 at `input(len)`, calls one, and reads what it wrote at `output()`, `output_len()`
//! bytes of it.
//!
//! - `compile` takes `{"files": {path: text}, "entry": path, "run": bool}` and writes `i` and the program's IR JSON, or
//!   `e` and its errors as JSON `[[file, at, end, message], ...]`: `compile`'s, or with `run` false `compile_module`'s.
//! - `is_runnable` takes a file's text and returns 1 when it is a script, else 0.
//! - `library_source` writes the built-in library's source.
//! - `costs` writes the runtime's cost table (`bot_lang::api::costs_json`).
//! - `migrations` writes the migrations (migrate.rs) as JSON `[{"note": text, "covers": [name, ...]}, ...]`.
//! - `migrate` takes `{"text": text, "from": version}` and writes `{"text": text, "changes": [[migration, places],
//!   ...]}`, or `{"stuck": [version, at, end, message]}`.

use std::cell::RefCell;

use crate::{CompileError, Files, LIBRARY_SOURCE};

#[derive(Default)]
struct State {
    input: Vec<u8>,
    output: Vec<u8>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

#[unsafe(no_mangle)]
pub extern "C" fn input(len: usize) -> *mut u8 {
    STATE.with_borrow_mut(|s| {
        s.input.clear();
        s.input.resize(len, 0);
        s.input.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn output() -> *const u8 {
    STATE.with_borrow(|s| s.output.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn output_len() -> usize {
    STATE.with_borrow(|s| s.output.len())
}

/// The input as `{"files": {...}, "entry": path, "run": bool}`.
fn request(input: &[u8]) -> (Files, String, bool) {
    let v: serde_json::Value = serde_json::from_slice(input).expect("a request, as JSON");
    let files = v["files"]
        .as_object()
        .expect("files")
        .iter()
        .map(|(k, t)| (k.clone(), t.as_str().expect("a file's text").to_owned()))
        .collect();
    (files, v["entry"].as_str().expect("a path").to_owned(), v["run"].as_bool().expect("run"))
}

fn errors(es: &[CompileError]) -> String {
    let mut out = String::from("e[");
    for (i, e) in es.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let file = serde_json::to_string(&e.file).expect("a string");
        let message = serde_json::to_string(&e.message).expect("a string");
        out.push_str(&format!("[{file},{},{},{message}]", e.at, e.end));
    }
    out.push(']');
    out
}

#[unsafe(no_mangle)]
pub extern "C" fn compile() -> usize {
    STATE.with_borrow_mut(|s| {
        let (files, entry, run) = request(&s.input);
        let compiled = if run { crate::compile(&files, &entry) } else { crate::compile_module(&files, &entry) };
        let out = match compiled {
            Ok(compiled) => format!("i{}", compiled.ir_json()),
            Err(es) => errors(&es),
        };
        s.output = out.into_bytes();
        s.output.len()
    })
}

/// The errors an editor marks in the file `entry` names (lib.rs's `check`); the request's `run` is not read.
#[unsafe(no_mangle)]
pub extern "C" fn check() -> usize {
    STATE.with_borrow_mut(|s| {
        let (files, entry, _) = request(&s.input);
        s.output = errors(&crate::check(&files, &entry)).into_bytes();
        s.output.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn is_runnable() -> i32 {
    STATE.with_borrow(|s| i32::from(crate::is_runnable(std::str::from_utf8(&s.input).expect("a file, as UTF-8"))))
}

#[unsafe(no_mangle)]
pub extern "C" fn library_source() -> usize {
    STATE.with_borrow_mut(|s| {
        s.output = LIBRARY_SOURCE.as_bytes().to_vec();
        s.output.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn costs() -> usize {
    STATE.with_borrow_mut(|s| {
        s.output = bot_lang::api::costs_json().into_bytes();
        s.output.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn migrations() -> usize {
    STATE.with_borrow_mut(|s| {
        let list: Vec<serde_json::Value> = crate::migrate::MIGRATIONS
            .iter()
            .map(|m| serde_json::json!({"note": m.note, "covers": m.covers}))
            .collect();
        s.output = serde_json::Value::Array(list).to_string().into_bytes();
        s.output.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn migrate() -> usize {
    STATE.with_borrow_mut(|s| {
        let v: serde_json::Value = serde_json::from_slice(&s.input).expect("a request, as JSON");
        let text = v["text"].as_str().expect("a file's text");
        let from = u32::try_from(v["from"].as_u64().expect("a version")).expect("a version");
        let out = match crate::migrate::migrate(text, from) {
            Ok(m) => serde_json::json!({"text": m.text, "changes": m.changes}),
            Err(e) => serde_json::json!({"stuck": [e.version, e.at, e.end, e.message]}),
        };
        s.output = out.to_string().into_bytes();
        s.output.len()
    })
}
