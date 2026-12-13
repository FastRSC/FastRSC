//! The bot language's compiler: a script's TypeScript source to the IR the runtimes run (lang/ir.ts, as
//! lang/export.ts's `irJson` writes it), or its errors, each at its code. tests/snapshot.json holds what it gives for a
//! curated set of sources.
//!
//! It is a crate of its own so that the runtime, which a server loads compiled scripts into, needs no parser. It
//! builds for wasm32 as it is, for the lab's pages (src/wasm.rs).

mod api;
mod compiler;
pub mod ir;
mod source;
mod syntax;
#[cfg(target_arch = "wasm32")]
mod wasm;

use std::collections::HashMap;

use oxc_allocator::Allocator;

use crate::compiler::Compiler;
use crate::ir::{Fn, Global, Json};
use crate::source::Positions;

/// An error at a span of the source, in UTF-16 code units.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompileError {
    pub at: u32,
    pub end: u32,
    pub message: String,
}

/// Why a source did not compile.
#[derive(Debug, PartialEq, Eq)]
pub enum Failure {
    /// It is not TypeScript: the parser's errors.
    Syntax(Vec<CompileError>),
    /// It is TypeScript outside the language's subset, or wrong in it: the compiler's errors, in order.
    Refused(Vec<CompileError>),
}

impl Failure {
    pub fn errors(&self) -> &[CompileError] {
        match self {
            Failure::Syntax(e) | Failure::Refused(e) => e,
        }
    }
}

/// A function of the library, as a script compiled against it sees it.
#[derive(Clone, Copy, Debug)]
pub struct LibraryFn {
    pub exported: bool,
    pub acts: bool,
}

/// The library a script may import functions from, compiled.
#[derive(Clone, Debug, Default)]
pub struct Library {
    fns: HashMap<String, LibraryFn>,
}

impl Library {
    /// The library from its IR (`irJson` of the lab's compiled library, or `Compiled::ir_json`).
    pub fn from_ir_json(json: &str) -> Result<Library, String> {
        let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let fns = v.get("fns").and_then(|f| f.as_object()).ok_or("no fns")?;
        let flag = |f: &serde_json::Value, k: &str| f.get(k).and_then(|b| b.as_bool()).ok_or(format!("no {k}"));
        let fns = fns
            .iter()
            .map(|(name, f)| Ok((name.clone(), LibraryFn { exported: flag(f, "exported")?, acts: flag(f, "acts")? })))
            .collect::<Result<_, String>>()?;
        Ok(Library { fns })
    }
}

/// A compiled script or library.
pub struct Compiled {
    globals: Vec<Global>,
    fns: Vec<Fn>,
    /// scriptConfig's value as JSON, where the script has one: settings its ticks never read.
    config: Option<String>,
}

impl Compiled {
    /// The IR as `irJson` writes it, byte for byte.
    pub fn ir_json(&self) -> String {
        let mut j = Json(String::new());
        j.0.push_str("{\"globals\":[");
        for (i, g) in self.globals.iter().enumerate() {
            if i > 0 {
                j.0.push(',');
            }
            j.global(g);
        }
        j.0.push_str("],\"fns\":{");
        for (i, f) in self.fns.iter().enumerate() {
            if i > 0 {
                j.0.push(',');
            }
            j.str(&f.name);
            j.0.push(':');
            j.fun(f);
        }
        j.0.push('}');
        if let Some(c) = &self.config {
            j.0.push_str(",\"config\":");
            j.str(c);
        }
        j.0.push('}');
        j.0
    }

    /// This, as the library of the scripts compiled against it.
    pub fn library(&self) -> Library {
        let fns = self.fns.iter().map(|f| (f.name.clone(), LibraryFn { exported: f.exported, acts: f.acts })).collect();
        Library { fns }
    }
}

/// Compiles a script; `library` is the functions every script may import (itself compiled with none). A script must
/// export `onTick`; the library has none and no top-level variables.
pub fn compile(source: &str, library: Option<&Library>) -> Result<Compiled, Failure> {
    let alloc = Allocator::default();
    let pos = Positions::new(source);
    let program = syntax::parse(&alloc, source, &pos).map_err(Failure::Syntax)?;
    let mut c = Compiler::new(source, &pos, library);
    c.run(&program, library.is_none());
    if !c.errors.is_empty() {
        return Err(Failure::Refused(c.errors));
    }
    Ok(Compiled { globals: c.globals, fns: c.fns, config: c.config })
}
