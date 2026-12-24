//! `fastrsc.server.DataRootTool`: assembles a data root into an empty directory and writes its manifest
//! ([`DataRootManifest`]), which a live boot checks it against (`live_check::data_root`):
//!
//! ```text
//! data-root-tool assemble <target> --reference <embedded jar> --rsa <dir>
//!     [--words <dir>] [--sleepwords <dir>] [--special-sleepwords <dir>]
//! ```
//!
//! - `--reference`: the embedded jar of the reference commit the corpora were recorded on, refused unless its SHA-256
//!   is [`manifest::JAR`]. Its `data/conf/server/`, `data/connections.conf`, `data/globalrules.txt` and
//!   `data/plugins.jar` are copied, and nothing else of it: its realm confs, database scripts and committed login pair
//!   are not the deployment's.
//! - `--rsa`: the directory holding the login pair, `client.pem` and `server.pem` (`rsa-key-tool generate`);
//!   `server.pem` is made readable by its owner only.
//! - `--words`: the directory holding the chat filter's word files (`badwords.txt`, `goodwords.txt`, `alertwords.txt`),
//!   those it holds copied. Staff's word commands rewrite them in place, so the manifest does not list them.
//! - `--sleepwords`, `--special-sleepwords`: directories of pictures, copied into `conf/server/data/sleepwords/` and
//!   `specialsleepwords/`.
//!
//! Every file is written new and the manifest last, so a run that fails leaves a data root without one, which a live
//! boot refuses. A refusal prints why and exits 1; a usage error exits 2.

use fastrsc_server::host::data_root_manifest::{self as manifest, DataRootManifest};
use fastrsc_server::host::sha256;
use fastrsc_world::io::zip::ZipFile;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The reference's files beside its `conf/server/`, in its jar's `data/`.
pub const REFERENCE_FILES: [&str; 3] = ["connections.conf", "globalrules.txt", "plugins.jar"];

pub const REFERENCE_DIR: &str = "conf/server/";

/// The chat filter's lists, read at boot and written by staff's word commands (MessageFilter.java:40-92, :404-426); a
/// deployment takes them into its store at a boot and writes none.
pub const WORD_FILES: [&str; 3] = ["badwords.txt", "goodwords.txt", "alertwords.txt"];

/// What a data root is assembled from; the optional ones none.
pub struct Sources {
    pub reference: PathBuf,
    pub rsa: PathBuf,
    pub words: Option<PathBuf>,
    pub sleepwords: Option<PathBuf>,
    pub special_sleepwords: Option<PathBuf>,
}

/// Why a data root is not assembled: a refusal's message, or the I/O error that stopped it.
#[derive(Debug)]
pub enum Refused {
    Refused(String),
    Io(io::Error),
}

impl From<io::Error> for Refused {
    fn from(e: io::Error) -> Refused {
        Refused::Io(e)
    }
}

/// The command's exit code: 0 assembled, 1 refused, 2 a usage error.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let usage = |err: &mut dyn Write| {
        let _ = writeln!(
            err,
            "usage: DataRootTool assemble <target> --reference <embedded jar> --rsa <dir> [--words <dir>] \
             [--sleepwords <dir>] [--special-sleepwords <dir>]"
        );
        2
    };
    if args.len() < 2 || args[0] != "assemble" || args[1].starts_with("--") {
        return usage(err);
    }
    let (mut reference, mut rsa, mut words, mut sleepwords, mut special) = (None, None, None, None, None);
    let mut i = 2;
    while i < args.len() {
        if i + 1 >= args.len() {
            return usage(err);
        }
        let value = Some(PathBuf::from(&args[i + 1]));
        match args[i].as_str() {
            "--reference" => reference = value,
            "--rsa" => rsa = value,
            "--words" => words = value,
            "--sleepwords" => sleepwords = value,
            "--special-sleepwords" => special = value,
            _ => return usage(err),
        }
        i += 2;
    }
    let (Some(reference), Some(rsa)) = (reference, rsa) else { return usage(err) };
    let target = Path::new(&args[1]);
    let had_words = words.is_some();
    let m = match assemble(target, &Sources { reference, rsa, words, sleepwords, special_sleepwords: special }) {
        Ok(m) => m,
        Err(Refused::Refused(e)) => {
            let _ = writeln!(err, "{e}");
            return 1;
        }
        Err(Refused::Io(e)) => {
            let _ = writeln!(err, "{e}");
            return 1;
        }
    };
    let pictures = m
        .files
        .keys()
        .filter(|p| {
            p.starts_with(&format!("{REFERENCE_DIR}data/sleepwords/"))
                || p.starts_with(&format!("{REFERENCE_DIR}data/specialsleepwords/"))
        })
        .count();
    let _ = writeln!(
        out,
        "assembled {} from the reference at {}: {} files listed in {} ({pictures} sleep words){}",
        target.display(),
        m.source,
        m.files.len(),
        manifest::FILE,
        if had_words { ", the word files beside them" } else { "" }
    );
    0
}

/// Assembles a data root into `target`, an empty directory or none, and returns the manifest written into it:
/// refused for a target that is not empty, a jar other than the corpora's, or a source that is missing or holds
/// something other than files.
pub fn assemble(target: &Path, from: &Sources) -> Result<DataRootManifest, Refused> {
    let refused = |m: String| Err(Refused::Refused(m));
    if let Ok(meta) = std::fs::symlink_metadata(target) {
        if !meta.is_dir() {
            return refused(format!("{} is not a directory", target.display()));
        }
        if std::fs::read_dir(target)?.next().is_some() {
            return refused(format!(
                "{} is not empty: a data root is assembled into an empty directory",
                target.display()
            ));
        }
    }
    if !from.reference.is_file() {
        return refused(format!("{} is not a file", from.reference.display()));
    }
    let bytes = std::fs::read(&from.reference)?;
    let jar = hex(&sha256::digest(&bytes));
    if jar != manifest::JAR {
        return refused(format!(
            "{} has SHA-256 {jar}, not {}, the embedded jar of {} the corpora were recorded with (fastrsc-corpus/jars, \
             docs/upstream-tracking.md §3.2)",
            from.reference.display(),
            manifest::JAR,
            manifest::SOURCE
        ));
    }
    let pair = files(&from.rsa, &["client.pem", "server.pem"], true)?;
    let words = match &from.words {
        None => Vec::new(),
        Some(dir) => {
            let found = files(dir, &WORD_FILES, false)?;
            if found.is_empty() {
                return refused(format!("{} holds none of {}", dir.display(), WORD_FILES.join(", ")));
            }
            found
        }
    };
    let sleepwords = pictures(from.sleepwords.as_deref())?;
    let special = pictures(from.special_sleepwords.as_deref())?;

    std::fs::create_dir_all(target)?;
    let mut listed = BTreeMap::new();
    let zip = ZipFile::open(bytes).map_err(|e| Refused::Io(io::Error::other(e.to_string())))?;
    let source = commit(&zip, &from.reference)?;
    if source != manifest::SOURCE {
        return refused(format!("{} names commit {source}, not {}", from.reference.display(), manifest::SOURCE));
    }
    for name in zip.names() {
        if name.ends_with('/') || !name.starts_with("data/") {
            continue;
        }
        let path = &name["data/".len()..];
        if path.starts_with(REFERENCE_DIR) || REFERENCE_FILES.contains(&path) {
            let data = zip
                .read(&name, usize::MAX)
                .map_err(|e| Refused::Io(io::Error::other(e.to_string())))?
                .expect("an entry the directory names");
            listed.insert(path.to_string(), write(&data, target, path, false)?);
        }
    }
    for f in REFERENCE_FILES {
        if !listed.contains_key(f) {
            return refused(format!("{} holds no data/{f}", from.reference.display()));
        }
    }
    for f in &pair {
        let path = name_of(f);
        listed.insert(path.clone(), copy(f, target, &path, path == "server.pem")?);
    }
    for f in &sleepwords {
        let path = format!("{REFERENCE_DIR}data/sleepwords/{}", name_of(f));
        listed.insert(path.clone(), copy(f, target, &path, false)?);
    }
    for f in &special {
        let path = format!("{REFERENCE_DIR}data/specialsleepwords/{}", name_of(f));
        listed.insert(path.clone(), copy(f, target, &path, false)?);
    }
    for f in &words {
        copy(f, target, &name_of(f), false)?;
    }
    let m = DataRootManifest::new(&source, &jar, listed).map_err(Refused::Refused)?;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target.join(manifest::FILE))?
        .write_all(m.text().as_bytes())?;
    Ok(m)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn name_of(f: &Path) -> String {
    f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The named files of `dir` that are there, each a regular file; with `all`, every one of them.
fn files(dir: &Path, names: &[&str], all: bool) -> Result<Vec<PathBuf>, Refused> {
    let mut found = Vec::new();
    for n in names {
        let f = dir.join(n);
        match std::fs::symlink_metadata(&f) {
            Ok(m) if m.is_file() => found.push(f),
            Ok(_) => return Err(Refused::Refused(format!("{} is not a file", f.display()))),
            Err(_) if all => return Err(Refused::Refused(format!("{} is not a file", f.display()))),
            Err(_) => {}
        }
    }
    Ok(found)
}

/// The pictures of a sleep word directory, in name order: regular files only, at least one.
fn pictures(dir: Option<&Path>) -> Result<Vec<PathBuf>, Refused> {
    let Some(dir) = dir else { return Ok(Vec::new()) };
    if !std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
        return Err(Refused::Refused(format!("{} is not a directory", dir.display())));
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?.map(|e| e.map(|e| e.path())).collect::<io::Result<_>>()?;
    files.sort();
    for f in &files {
        if !std::fs::symlink_metadata(f).is_ok_and(|m| m.is_file()) {
            return Err(Refused::Refused(format!(
                "{} is not a file: a sleep word directory holds pictures only",
                f.display()
            )));
        }
    }
    if files.is_empty() {
        return Err(Refused::Refused(format!("{} holds no pictures", dir.display())));
    }
    Ok(files)
}

fn copy(f: &Path, target: &Path, path: &str, owner_only: bool) -> Result<String, Refused> {
    write(&std::fs::read(f)?, target, path, owner_only)
}

/// Writes `data` to the new file `path` under `target` and returns its SHA-256.
fn write(data: &[u8], target: &Path, path: &str, owner_only: bool) -> Result<String, Refused> {
    manifest::check_path(path).map_err(Refused::Refused)?;
    let out = target.join(path);
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    if owner_only {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(&out)?.write_all(data)?;
    Ok(hex(&sha256::digest(data)))
}

/// The commit the embedded jar was built from, its `openrsc-reference.properties` `git`.
fn commit(zip: &ZipFile, jar: &Path) -> Result<String, Refused> {
    let Some(bytes) = zip
        .read("openrsc-reference.properties", usize::MAX)
        .map_err(|e| Refused::Io(io::Error::other(e.to_string())))?
    else {
        return Err(Refused::Refused(format!("{} holds no openrsc-reference.properties", jar.display())));
    };
    let p = fastrsc_java::properties::Properties::load(&String::from_utf8_lossy(&bytes)).map_err(Refused::Refused)?;
    Ok(p.get_or("git", "").to_string())
}
