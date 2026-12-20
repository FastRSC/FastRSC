//! The fuzz target's body: a program's files nobody vouches for, as the lab's editor hands them to the compiler, compiled
//! as a script to run and as a file that is not run; a panic is a crash. `fuzz_targets/` runs it under cargo-fuzz, and
//! compile/tests/fuzz_seeds.rs over its seeds on the pinned Rust.
//!
//! The input is the files, each after a line `//@file <path>`, the entry first; without one, it is the entry alone,
//! `main.ts`.

use bot_lang::Program;
use bot_lang_compile::{CompileError, Files, compile, compile_module};

/// The line a file of the input starts after.
pub const FILE: &str = "//@file ";

/// The input's files, and the entry's path.
pub fn files_of(src: &str) -> (Files, String) {
    let mut files = Files::new();
    let mut entry = None;
    if !src.starts_with(FILE) {
        files.insert("main.ts".to_owned(), src.to_owned());
        return (files, "main.ts".to_owned());
    }
    for part in src.split(FILE).skip(1) {
        let (path, text) = part.split_once('\n').unwrap_or((part, ""));
        entry.get_or_insert_with(|| path.to_owned());
        files.entry(path.to_owned()).or_insert_with(|| text.to_owned());
    }
    (files, entry.unwrap_or_default())
}

/// Each error's span lies in its file, from and to a character's first UTF-16 unit, as the editor marks it.
fn spans_inside(files: &Files, errors: &[CompileError]) {
    for e in errors {
        let src = match files.get(&e.file) {
            Some(s) => s.as_str(),
            None if e.file == bot_lang_compile::LIBRARY => bot_lang_compile::LIBRARY_SOURCE,
            None => {
                assert!(e.at == 0 && e.end == 0, "the error {e:?} is in no file");
                continue;
            }
        };
        let mut starts = vec![false; src.encode_utf16().count() + 1];
        let mut at = 0;
        for c in src.chars() {
            starts[at] = true;
            at += c.len_utf16();
        }
        starts[at] = true;
        let ok = e.at <= e.end && starts.get(e.end as usize) == Some(&true) && starts[e.at as usize];
        assert!(ok, "the error {e:?} is not at characters of its file, {at} UTF-16 units long");
    }
}

pub fn bot_compile(data: &[u8]) {
    let Ok(src) = std::str::from_utf8(data) else { return };
    let (files, entry) = files_of(src);
    match compile_module(&files, &entry) {
        // Not run: no onTick to load it by.
        Ok(c) => drop(c.ir_json()),
        Err(es) => spans_inside(&files, &es),
    }
    match compile(&files, &entry) {
        // What it compiled to is loaded as the runtime loads it, which may refuse it but must not panic.
        Ok(c) => drop(Program::load(&c.ir_json())),
        Err(es) => spans_inside(&files, &es),
    }
}
