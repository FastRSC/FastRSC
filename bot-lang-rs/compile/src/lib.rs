//! The bot language's compiler: a script's TypeScript, with the files it imports, to the IR the runtimes run (lang/ir.ts,
//! as lang/export.ts's `irJson` writes it), or its errors, each at its code in its file. src/modules.rs says how files
//! import each other. tests/snapshot.json holds what it gives for a curated set of programs.
//!
//! It is a crate of its own so that the runtime, which a server loads compiled scripts into, needs no parser. It
//! builds for wasm32 as it is, for the lab's pages (src/wasm.rs).

mod api;
mod compiler;
pub mod ir;
pub mod migrate;
mod modules;
mod notes;
mod realms;
pub mod script;
mod shapes;
mod source;
mod syntax;
mod types;
#[cfg(target_arch = "wasm32")]
mod wasm;

use crate::ir::{Fn, Global, Json};
pub use crate::modules::{Files, LIBRARY, LIBRARY_SOURCE, is_runnable};

/// An error at a span of a file, in UTF-16 code units.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompileError {
    /// The file's path.
    pub file: String,
    pub at: u32,
    pub end: u32,
    pub message: String,
}

/// A program, compiled: the entry, a script, and the files it imports, linked.
pub struct Compiled {
    /// Each file's path, the entry's first: the files the program's code is in.
    files: Vec<String>,
    /// Every file's top-level variables, in the order they start.
    globals: Vec<Global>,
    fns: Vec<Fn>,
    /// The entry's onTick, by its index in `fns`; none when the entry is not run.
    main: Option<u32>,
    /// The entry's scriptConfig's value as JSON, where it has one: settings its ticks never read.
    config: Option<String>,
    /// The templates its notes keep (src/notes.rs), by index: each one's fixed parts, around its values.
    templates: Vec<Vec<ir::Text>>,
}

impl Compiled {
    /// The IR, as lang/ir.ts has a program.
    pub fn ir_json(&self) -> String {
        let mut j = Json(String::new());
        j.0.push_str("{\"files\":[");
        for (i, f) in self.files.iter().enumerate() {
            if i > 0 {
                j.0.push(',');
            }
            j.str(f);
        }
        j.0.push_str("],\"globals\":[");
        for (i, g) in self.globals.iter().enumerate() {
            if i > 0 {
                j.0.push(',');
            }
            j.global(g);
        }
        j.0.push_str("],\"fns\":[");
        for (i, f) in self.fns.iter().enumerate() {
            if i > 0 {
                j.0.push(',');
            }
            j.fun(f);
        }
        j.0.push_str(&format!("],\"main\":{}", self.main.map_or(-1, i64::from)));
        if !self.templates.is_empty() {
            j.0.push_str(",\"templates\":[");
            for (i, t) in self.templates.iter().enumerate() {
                if i > 0 {
                    j.0.push(',');
                }
                j.list(t, |j, s| j.text(s));
            }
            j.0.push(']');
        }
        if let Some(c) = &self.config {
            j.0.push_str(",\"config\":");
            j.str(c);
        }
        j.0.push('}');
        j.0
    }
}

/// Compiles `entry`, a script, and the files it imports, from `files` and the built-in library: the program, or every
/// error in them. The entry must export onTick.
pub fn compile(files: &Files, entry: &str) -> Result<Compiled, Vec<CompileError>> {
    modules::build(files, entry, true)
}

/// Compiles the file at `path` and the files it imports, as `compile` does, but not to be run: it needs no onTick, and
/// the program has no `main`.
pub fn compile_module(files: &Files, path: &str) -> Result<Compiled, Vec<CompileError>> {
    modules::build(files, path, false)
}

/// The errors of the file at `path` and of the files it imports, as the editor marks them: `compile_module`'s.
/// The errors of the file at `path` and the files it imports, as an editor marks them. A file that is not a script
/// runs on the realms of the scripts that import it: its realm errors are theirs, each script's program's in it.
pub fn check(files: &Files, path: &str) -> Vec<CompileError> {
    let mut errors = compile_module(files, path).err().unwrap_or_default();
    if modules::source(files, path).is_some_and(|s| !is_runnable(s)) {
        for (script, text) in files {
            if script != path && is_runnable(text) {
                errors.extend(modules::realm_errors(files, script).into_iter().filter(|e| e.file == path));
            }
        }
    }
    errors
}
