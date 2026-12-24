// Written by tools/content-tools (RustPort); not edited by hand.

//! Content plugins, one module per Java plugin file, written by `tools/content-tools` (RustPort) and not edited by
//! hand: a change is made in the translator, or in the Java until the Java is retired. `hand` is what
//! `rust/content/hand-ported.tsv` lists, written by hand.

// What a mechanical translation of Java leaves, and rustc and clippy would have a person tidy.
#![allow(
    unused_variables,
    unused_mut,
    unused_imports,
    unused_parens,
    unused_assignments,
    unused_labels,
    unreachable_code,
    unreachable_patterns,
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::all
)]

pub mod hand;
pub mod plugins;
