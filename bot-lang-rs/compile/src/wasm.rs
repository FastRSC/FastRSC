//! The compiler's exports to JavaScript (web/frontend/src/lab/bots/lang/compiler.ts), plain functions over one shared
//! buffer: the caller writes UTF-8 at `input(len)`, calls `library` or `compile`, and reads what they wrote at
//! `output()`, `output_len()` bytes of it.
//!
//! `library` takes a compiled library's IR JSON and returns its handle, or -1 with the reason as the output. `compile`
//! takes a script and a library's handle (-1 for none) and writes `i` and the IR JSON, `e` and its errors as JSON
//! `[[at, end, message], ...]`, or `s` and its syntax errors so.

use std::cell::RefCell;

use crate::{Failure, Library, compile as compile_source};

#[derive(Default)]
struct State {
    input: Vec<u8>,
    output: Vec<u8>,
    libraries: Vec<Library>,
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

#[unsafe(no_mangle)]
pub extern "C" fn library() -> i32 {
    STATE.with_borrow_mut(|s| {
        let read = std::str::from_utf8(&s.input).map_err(|e| e.to_string()).and_then(Library::from_ir_json);
        match read {
            Ok(library) => {
                s.libraries.push(library);
                s.output.clear();
                (s.libraries.len() - 1) as i32
            }
            Err(why) => {
                s.output = why.into_bytes();
                -1
            }
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn compile(library: i32) -> usize {
    STATE.with_borrow_mut(|s| {
        let source = std::str::from_utf8(&s.input).expect("the source, as UTF-8");
        let library = usize::try_from(library).ok().map(|i| &s.libraries[i]);
        let out = match compile_source(source, library) {
            Ok(compiled) => format!("i{}", compiled.ir_json()),
            Err(failure) => {
                let mut out = String::from(if matches!(failure, Failure::Syntax(_)) { "s[" } else { "e[" });
                for (i, e) in failure.errors().iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    let message = serde_json::to_string(&e.message).expect("a string");
                    out.push_str(&format!("[{},{},{message}]", e.at, e.end));
                }
                out.push(']');
                out
            }
        };
        s.output = out.into_bytes();
        s.output.len()
    })
}
