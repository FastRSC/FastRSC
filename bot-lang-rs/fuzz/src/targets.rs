//! The fuzz target's body: a script's source nobody vouches for, as the lab's editor hands it to the compiler, compiled
//! as the library and as a script against it; a panic is a crash. `fuzz_targets/` runs it under cargo-fuzz, and
//! compile/tests/fuzz_seeds.rs over its seeds on the pinned Rust.

use std::sync::OnceLock;

use bot_lang::Program;
use bot_lang_compile::{CompileError, Library, compile};

const LIBRARY: &str = include_str!("../../../web/frontend/src/lab/bots/scripts/library.ts");

/// The lab's library, compiled: what a script is compiled against, and its IR, which a script's is loaded with.
fn library() -> &'static (Library, String) {
    static LIB: OnceLock<(Library, String)> = OnceLock::new();
    LIB.get_or_init(|| {
        let c = compile(LIBRARY, None).unwrap_or_else(|e| panic!("the library does not compile: {e:?}"));
        (c.library(), c.ir_json())
    })
}

/// Each error's span lies in the source, from and to a character's first UTF-16 unit, as the editor marks it.
fn spans_inside(src: &str, errors: &[CompileError]) {
    let mut starts = vec![false; src.encode_utf16().count() + 1];
    let mut at = 0;
    for c in src.chars() {
        starts[at] = true;
        at += c.len_utf16();
    }
    starts[at] = true;
    for e in errors {
        let ok = e.at <= e.end && starts.get(e.end as usize) == Some(&true) && starts[e.at as usize];
        assert!(ok, "the error {e:?} is not at characters of the source, {at} UTF-16 units long");
    }
}

pub fn bot_compile(data: &[u8]) {
    let Ok(src) = std::str::from_utf8(data) else { return };
    let (library, library_ir) = library();
    if let Err(f) = compile(src, None) {
        spans_inside(src, f.errors());
    }
    match compile(src, Some(library)) {
        // What it compiled to is loaded as the runtime loads it, which may refuse it but must not panic.
        Ok(c) => drop(Program::load(&c.ir_json(), library_ir)),
        Err(f) => spans_inside(src, f.errors()),
    }
}
