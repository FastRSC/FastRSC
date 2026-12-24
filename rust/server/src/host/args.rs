//! A live world's arguments.

use fastrsc_world::config::ConfSettings;
use std::collections::BTreeMap;
use std::path::Path;

pub const USAGE: &str = "usage: fastrsc-server <dataRoot> <conf> [--overrides <file>]... [key=value]...";

/// Why the arguments name no overrides.
#[derive(Debug, PartialEq, Eq)]
pub enum BadArguments {
    /// What the usage follows on standard error.
    Refused(String),
    /// An overrides file that cannot be read.
    Io(String),
}

/// The overrides the arguments after the data root and conf name, in order, the last one to name a key winning.
/// Overrides replace whatever the confs set: each `--overrides` file in order, then the `key=value` arguments in
/// order. An overrides file is a conf read on its own, its lines under the confs' rules (`YMLReader`: within the
/// file, the first line to set a key keeps it).
pub fn overrides(args: &[String]) -> Result<BTreeMap<String, String>, BadArguments> {
    let mut out = BTreeMap::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--overrides" {
            if i + 1 == args.len() {
                return Err(BadArguments::Refused("--overrides needs a file".to_string()));
            }
            i += 1;
            let read = ConfSettings::empty()
                .read(Path::new(&args[i]))
                .map_err(|e| BadArguments::Io(format!("{}: {e}", args[i])))?;
            out.extend(read.values().iter().map(|(k, v)| (k.clone(), v.clone())));
            i += 1;
            continue;
        }
        match a.find('=') {
            Some(eq) if eq > 0 => {
                out.insert(
                    fastrsc_java::string::trim(&a[..eq]).to_string(),
                    fastrsc_java::string::trim(&a[eq + 1..]).to_string(),
                );
            }
            _ => return Err(BadArguments::Refused(format!("not key=value: {a}"))),
        }
        i += 1;
    }
    Ok(out)
}
