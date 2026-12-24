//! `Dirs`: the directories outside the checkout a bench reads or writes: an option, else an environment variable.

use crate::error::{Res, fail};
use std::collections::HashMap;
use std::path::PathBuf;

/// `--option`'s path, else `variable`'s with `under` resolved in it; fails naming both when neither is set.
pub fn of(opts: &HashMap<String, String>, option: &str, variable: &str, under: &str) -> Res<PathBuf> {
    if let Some(o) = opts.get(option) {
        return Ok(PathBuf::from(o));
    }
    match std::env::var(variable) {
        Ok(v) if !v.is_empty() => Ok(PathBuf::from(v).join(under)),
        _ => fail(format!("give --{option}=<path>, or set {variable}")),
    }
}
