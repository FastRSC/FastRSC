//! The characters' files (docs/launcher-tunnel.md §3, the launcher's `Characters`): one a character of a realm,
//! `~/FastRSC/<Realm>/characters/<name>.properties`, holding `world=` its world's number or `default`.

use crate::jstr;
use std::io;
use std::path::{Path, PathBuf};

pub const DEFAULT: &str = "default";
pub const SUFFIX: &str = ".properties";
pub const FOLDER: &str = "characters";
const KEY: &str = "world";

#[derive(Clone)]
pub struct Characters {
    folders: PathBuf,
}

/// A character's name as a file's: `[A-Za-z0-9_-]([A-Za-z0-9 _-]{0,18}[A-Za-z0-9_-])?`.
pub fn nameable(name: &str) -> bool {
    let b = name.as_bytes();
    let edge = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'-';
    let inner = |c: u8| edge(c) || c == b' ';
    match b.len() {
        0 => false,
        1 => edge(b[0]),
        n if n <= 20 => edge(b[0]) && edge(b[n - 1]) && b[1..n - 1].iter().all(|c| inner(*c)),
        _ => false,
    }
}

/// `[0-9]{1,9}`.
pub fn number(v: &str) -> bool {
    !v.is_empty() && v.len() <= 9 && v.bytes().all(|b| b.is_ascii_digit())
}

fn msg(e: io::Error, p: &Path) -> String {
    crate::files::message(&e, p)
}

impl Characters {
    pub fn new(folders: &Path) -> Characters {
        Characters { folders: folders.to_path_buf() }
    }

    pub fn folders(&self) -> &Path {
        &self.folders
    }

    pub fn folder(&self, realm: &str) -> PathBuf {
        self.folders.join(crate::places::realm_folder(&jstr::lower_root(realm))).join(FOLDER)
    }

    /// The file of `name` in `realm`: the one there whatever its case, else one named as given.
    pub fn file(&self, name: &str, realm: &str) -> Result<PathBuf, String> {
        let folder = self.folder(realm);
        let exact = folder.join(format!("{}{}", name, SUFFIX));
        if exact.is_file() || !folder.is_dir() {
            return Ok(exact);
        }
        for p in glob(&folder, SUFFIX).map_err(|e| msg(e, &folder))? {
            let f = p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
            if jstr::eq_ignore_case(&f[..f.len() - SUFFIX.len()], name) {
                return Ok(p);
            }
        }
        Ok(exact)
    }

    /// The realms' folders that hold a folder of characters' files, by name, sorted.
    pub fn realms(&self) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        if !self.folders.is_dir() {
            return Ok(out);
        }
        for e in std::fs::read_dir(&self.folders).map_err(|e| msg(e, &self.folders))? {
            let e = e.map_err(|e| msg(e, &self.folders))?;
            if e.path().join(FOLDER).is_dir() {
                out.push(e.file_name().to_string_lossy().into_owned());
            }
        }
        out.sort_by(|a, b| jstr::compare_ignore_case(a, b));
        Ok(out)
    }

    /// The characters of `realm` that have a file, by its name, sorted.
    pub fn names(&self, realm: &str) -> Result<Vec<String>, String> {
        let folder = self.folder(realm);
        let mut out = Vec::new();
        if !folder.is_dir() {
            return Ok(out);
        }
        for p in glob(&folder, SUFFIX).map_err(|e| msg(e, &folder))? {
            let f = p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
            out.push(f[..f.len() - SUFFIX.len()].to_string());
        }
        out.sort_by(|a, b| jstr::compare_ignore_case(a, b));
        Ok(out)
    }

    /// A file saying `default` in `realm`'s folder, for each of `names` that has none.
    pub fn ensure(&self, realm: &str, names: &[String]) -> Result<(), String> {
        let folder = self.folder(realm);
        std::fs::create_dir_all(&folder).map_err(|e| msg(e, &folder))?;
        let content = format!("{}={}\n", KEY, DEFAULT);
        for name in names {
            if !nameable(name) || self.file(name, realm)?.exists() {
                continue;
            }
            let f = folder.join(format!("{}{}", name, SUFFIX));
            crate::files::replace(&f, content.as_bytes(), ".character", false).map_err(|e| msg(e, &f))?;
        }
        Ok(())
    }

    /// The `world=` line's value of `name`'s file in `realm`, as written; None for no file or line.
    pub fn read(&self, name: &str, realm: &str) -> Result<Option<String>, String> {
        let f = self.file(name, realm)?;
        if !f.is_file() {
            return Ok(None);
        }
        let mut out = None;
        for line in crate::files::read_lines(&f).map_err(|e| msg(e, &f))? {
            out = value(&line).or(out);
        }
        Ok(out)
    }

    /// `name`'s world in `realm`: a world's number, or `default` for a value missing or not a number.
    pub fn world(&self, name: &str, realm: &str) -> Result<String, String> {
        Ok(match self.read(name, realm)? {
            Some(v) if number(&v) => v,
            _ => DEFAULT.to_string(),
        })
    }

    /// `name`'s `world=` line in `realm` set to `world`, the file's other lines as they were. Err(Ok) for an argument
    /// refused, Err(Err) for a file that could not be written.
    pub fn write(&self, name: &str, realm: &str, world: &str) -> Result<(), WriteError> {
        if !nameable(name) {
            return Err(WriteError::Argument(format!("not a character's name: {}", name)));
        }
        if world != DEFAULT && !number(world) {
            return Err(WriteError::Argument(format!("a world is a number or default: {}", world)));
        }
        let folder = self.folder(realm);
        std::fs::create_dir_all(&folder).map_err(|e| WriteError::Io(msg(e, &folder)))?;
        let f = self.file(name, realm).map_err(WriteError::Io)?;
        let before = if f.is_file() {
            Some(crate::files::read_lines(&f).map_err(|e| WriteError::Io(msg(e, &f)))?)
        } else {
            None
        };
        let content = rewrite(before, world);
        crate::files::replace(&f, content.as_bytes(), ".character", false).map_err(|e| WriteError::Io(msg(e, &f)))
    }
}

/// Why a write failed: an argument refused (`IllegalArgumentException`), or the file (`IOException`).
#[derive(Debug)]
pub enum WriteError {
    Argument(String),
    Io(String),
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::Argument(m) | WriteError::Io(m) => f.write_str(m),
        }
    }
}

/// A line's `world=` value, as `read` takes it.
pub fn value(line: &str) -> Option<String> {
    let l = jstr::strip(line);
    let eq = l.find('=')?;
    if !l.starts_with('#') && jstr::eq_ignore_case(jstr::strip(&l[..eq]), KEY) {
        Some(jstr::strip(&l[eq + 1..]).to_string())
    } else {
        None
    }
}

/// A file's lines with its `world=` line set to `world`, as `write` writes them.
pub fn rewrite(lines: Option<Vec<String>>, world: &str) -> String {
    let mut lines = lines.unwrap_or_default();
    let mut set = false;
    for line in lines.iter_mut() {
        let l = jstr::strip(line);
        if let Some(eq) = l.find('=') {
            if !l.starts_with('#') && eq > 0 && jstr::eq_ignore_case(jstr::strip(&l[..eq]), KEY) {
                *line = format!("{}={}", KEY, world);
                set = true;
            }
        }
    }
    if !set {
        lines.push(format!("{}={}", KEY, world));
    }
    lines.join("\n") + "\n"
}

/// `Files.newDirectoryStream(dir, "*<suffix>")`.
pub fn glob(dir: &Path, suffix: &str) -> io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let name = e.file_name();
        if name.to_string_lossy().ends_with(suffix) {
            out.push(e.path());
        }
    }
    Ok(out)
}
