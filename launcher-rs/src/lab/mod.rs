//! The scripts folder (docs/self-hosted-bots.md §6.1): `~/FastRSC/lab`, an npm project of bot scripts, as the launcher
//! makes it and the bot engine keeps it. The one writer of its layout, which the launcher and the engine both call.
//!
//! - The user's files (`package.json`, `tsconfig.json`, `.gitignore`, `README.md`) are written only where none is, and
//!   never again; the starters (`woodcutter.ts`, `miner.ts`) only when the folder is made.
//! - `.fastrsc/types/` is the engine's: the bot API's declarations, the defs and the library, written again wherever
//!   they differ from this build's, so `tsconfig.json`'s paths resolve with no `node_modules`.
//! - The examples are this build's, read-only, named `examples/<name>.ts`; one is copied into the folder on asking.
//! - `.fastrsc/api.json` holds the bot API version each script is written for (docs/self-hosted-bots.md §6.3): a file
//!   with none is taken as of the API it is first seen under, and a synced one as the account says.

pub mod sync;

#[cfg(test)]
mod tests;

use crate::json::{self, Map, Value};
use crate::places::Places;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The scripts folder in `~/FastRSC`.
pub const FOLDER: &str = "lab";
/// The engine's folder in a scripts folder.
pub const ENGINE_DIR: &str = ".fastrsc";
/// The API's types, in the engine's folder.
pub const TYPES: &str = "types";
/// An example's path's folder: the examples are this build's, and never a file of the folder.
pub const EXAMPLES: &str = "examples/";
/// The bot API version of each script, in the engine's folder.
pub const API_FILE: &str = "api.json";

macro_rules! scripts {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../../../web/frontend/src/lab/bots/scripts/", $name)))),*]
    };
}

/// The scripts a folder is made with.
pub const STARTERS: &[(&str, &str)] = scripts!("woodcutter.ts", "miner.ts");

/// The lab's examples, as the website ships them (its `fastrsc/web/examples/`): the lab's scripts but the library and
/// the declarations.
pub const EXAMPLE_SCRIPTS: &[(&str, &str)] = scripts!(
    "fighter.ts",
    "fishcook.ts",
    "fisher.ts",
    "harvest.ts",
    "lootrun.ts",
    "miner.ts",
    "oreminer.ts",
    "powerchopper.ts",
    "processor.ts",
    "shopper.ts",
    "stallthief.ts",
    "woodcutter.ts",
);

/// `.fastrsc/types/`: the bot API's declarations as the lab's scripts are checked against them, and the library.
pub const TYPE_FILES: &[(&str, &str)] = scripts!(
    "bot.d.ts",
    "language.d.ts",
    "config.d.ts",
    "kimchi.d.ts",
    "library.ts",
    "defs/items.d.ts",
    "defs/npcs.d.ts",
    "defs/prayers.d.ts",
    "defs/quests.d.ts",
    "defs/scenery.d.ts",
    "defs/spells.d.ts",
    "defs/walls.d.ts",
    "defs/kimchi/items.d.ts",
    "defs/kimchi/npcs.d.ts",
    "defs/kimchi/quests.d.ts",
    "defs/kimchi/scenery.d.ts",
);

const TSCONFIG: &str = include_str!("../../resources/lab/tsconfig.json");
const GITIGNORE: &str = include_str!("../../resources/lab/gitignore");
const README: &str = include_str!("../../resources/lab/README.md");

/// The scripts folder: `~/FastRSC/lab`.
pub fn folder(places: &Places) -> PathBuf {
    places.folders.join(FOLDER)
}

/// The user's files of the layout, by their paths: written where none is, never again.
fn user_files(folder: &Path) -> Vec<(&'static str, String)> {
    vec![
        ("package.json", package_json(folder)),
        ("tsconfig.json", TSCONFIG.to_string()),
        (".gitignore", GITIGNORE.to_string()),
        ("README.md", README.to_string()),
    ]
}

/// `package.json` as `npm create @fastrsc/bot` writes one, named after the folder.
fn package_json(folder: &Path) -> String {
    let base = folder.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let mut name = String::new();
    for c in base.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-') {
            name.push(c);
        } else if !name.ends_with('-') {
            name.push('-');
        }
    }
    if name.is_empty() {
        name.push_str("bots");
    }
    let name = json::write(&Value::Str(name));
    format!(
        "{{\n  \"name\": {name},\n  \"private\": true,\n  \"type\": \"module\",\n  \
         \"scripts\": {{\n    \"start\": \"fastrsc run\"\n  }},\n  \
         \"devDependencies\": {{\n    \"@fastrsc/bot\": \"latest\",\n    \"@fastrsc/library\": \"latest\"\n  }}\n}}\n"
    )
}

/// `folder` made with the whole layout, the starters among it, where it does not exist: whether it was made.
pub fn make(folder: &Path) -> Result<bool, String> {
    if folder.exists() {
        return Ok(false);
    }
    std::fs::create_dir_all(folder).map_err(|e| crate::files::message(&e, folder))?;
    for (name, text) in STARTERS {
        write_new(&folder.join(name), text.as_bytes())?;
    }
    ensure(folder)?;
    Ok(true)
}

/// `folder`'s layout kept: each of the user's files written where none is, and `.fastrsc/types/` written as this
/// build has it, its files that differ written again and any other file there removed.
pub fn ensure(folder: &Path) -> Result<(), String> {
    for (name, text) in user_files(folder) {
        write_new(&folder.join(name), text.as_bytes())?;
    }
    let types = folder.join(ENGINE_DIR).join(TYPES);
    for (name, text) in TYPE_FILES {
        let f = types.join(name);
        if std::fs::read(&f).ok().as_deref() != Some(text.as_bytes()) {
            write_atomic(&f, text.as_bytes())?;
        }
    }
    let mut todo = vec![(types.clone(), String::new())];
    while let Some((dir, prefix)) = todo.pop() {
        let Ok(read) = std::fs::read_dir(&dir) else { continue };
        for e in read.flatten() {
            let path = format!("{prefix}{}", e.file_name().to_string_lossy());
            match e.file_type() {
                Ok(t) if t.is_dir() => todo.push((e.path(), format!("{path}/"))),
                Ok(_) if !TYPE_FILES.iter().any(|(n, _)| *n == path) => {
                    let p = e.path();
                    std::fs::remove_file(&p).map_err(|err| crate::files::message(&err, &p))?;
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// `bytes` written at `path` where no file is; one there is left as it is.
fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| crate::files::message(&e, dir))?;
    }
    match std::fs::OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(mut f) => f.write_all(bytes).map_err(|e| crate::files::message(&e, path)),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(crate::files::message(&e, path)),
    }
}

/// `bytes` over `path`, by a file beside it moved over it, so a reader never sees half of them; its folders made first.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).map_err(|e| crate::files::message(&e, dir))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
    let tmp = dir.join(format!(".{name}.{}-{nanos}.tmp", std::process::id()));
    let r = (|| {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(bytes)?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r.map_err(|e| crate::files::message(&e, path))
}

/// The examples' entries, `examples/<name>.ts`, by name.
pub fn examples() -> Vec<String> {
    EXAMPLE_SCRIPTS.iter().map(|(n, _)| format!("{EXAMPLES}{n}")).collect()
}

/// The text of example `entry` (`examples/<name>.ts`); none for none.
pub fn example(entry: &str) -> Option<&'static str> {
    let name = entry.strip_prefix(EXAMPLES)?;
    EXAMPLE_SCRIPTS.iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
}

/// Example `entry` copied into `folder` as `<name>.ts`, where no file of that name is: the copy's path there.
pub fn copy_example(folder: &Path, entry: &str) -> Result<String, String> {
    let text = example(entry).ok_or_else(|| format!("No example {entry}."))?;
    let name = entry.strip_prefix(EXAMPLES).unwrap_or(entry);
    let to = folder.join(name);
    if to.exists() {
        return Err(format!("{name} is already in your scripts."));
    }
    write_new(&to, text.as_bytes())?;
    Ok(name.to_string())
}

/// A folder's [`Apis`] as its sync and the engine's page share them: whoever changes a script and its version holds
/// the lock across both, so neither is seen without the other.
pub type SharedApis = std::sync::Arc<std::sync::Mutex<Apis>>;

/// The bot API version each script of a folder is written for, by its path there (`.fastrsc/api.json`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Apis {
    pub of: BTreeMap<String, u32>,
}

impl Apis {
    fn file(folder: &Path) -> PathBuf {
        folder.join(ENGINE_DIR).join(API_FILE)
    }

    /// `folder`'s; none where it has none, or its file does not read.
    pub fn load(folder: &Path) -> Apis {
        let mut of = BTreeMap::new();
        if let Ok(m) =
            std::fs::read_to_string(Apis::file(folder)).map_err(|e| e.to_string()).and_then(|t| json::object(&t))
        {
            for (path, v) in m.0 {
                if let Value::Long(n) = v
                    && let Ok(n) = u32::try_from(n)
                {
                    of.insert(path, n);
                }
            }
        }
        Apis { of }
    }

    pub fn save(&self, folder: &Path) -> Result<(), String> {
        let mut m = Map::new();
        for (path, n) in &self.of {
            m.put(path, Value::Long(i64::from(*n)));
        }
        write_atomic(&Apis::file(folder), format!("{}\n", json::pretty(&Value::Map(m))).as_bytes())
    }

    /// Each of `paths` with no version given `api`, and each version of a path not among them dropped: whether any
    /// changed.
    pub fn note<'a>(&mut self, paths: impl IntoIterator<Item = &'a String>, api: u32) -> bool {
        let paths: std::collections::BTreeSet<&String> = paths.into_iter().collect();
        let before = self.of.len();
        self.of.retain(|p, _| paths.contains(p));
        let mut changed = self.of.len() != before;
        for p in paths {
            if !self.of.contains_key(p) {
                self.of.insert(p.clone(), api);
                changed = true;
            }
        }
        changed
    }
}
