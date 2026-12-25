//! `Rebake`: files put into a bake that exists, as a new folder of the bake's, its hash the new files'.

use std::io;
use std::path::{Component, Path, PathBuf};

use fastrsc_map_bake::baked_tree::{self, Info};
use fastrsc_map_bake::{files, world_bake};

/// The smallest JSON file given a gzipped copy, as map-bake gives its own (`WorldBake.GZIP_MIN`).
const GZIP_MIN: u64 = 1024;

/// The files given a gzipped copy at that size or more: JSON, the walker's files (a realm's is 28 MB, 0.9 MB gzipped,
/// sent as `application/octet-stream`, which Cloudflare does not compress; the hosted planner's labels 11 MB, 1.9 MB
/// gzipped, and its cut 3.8 MB, 9 KB gzipped), and the lab's (its world's bundle, module and runtime).
const GZIPPED: [&str; 8] = [".json", ".walk", ".lbl", ".cut", ".edges", ".paid", ".sites", ".sitelist"];
const LAB: &str = "api/lab/";

/// Puts each of `files`, by its path under the bake's files (`api/…`), into the bake `bake_dir`'s `bake.json` names,
/// in place of any file there at that path, a JSON or walker file or one of the lab's with a gzipped copy beside it.
/// The folder the bake had is deleted unless it is `keep`, a bake a host may still be serving. What `bake.json` says
/// now: its info as it was, but for the hash.
pub fn add(
    bake_dir: &Path,
    files: &[(String, PathBuf)],
    keep: Option<&str>,
    log: &mut dyn FnMut(&str),
) -> io::Result<Info> {
    let Some(info) = baked_tree::info(bake_dir) else {
        return Err(io::Error::other(format!("{} holds no bake", bake_dir.display())));
    };
    let from = bake_dir.join(&info.hash);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let staging = bake_dir.join(format!(".baking-{}-{nanos}", std::process::id()));
    let result = add_staged(bake_dir, files, keep, log, &info, &from, &staging);
    if staging.exists() {
        files::delete_tree(&staging)?;
    }
    result
}

fn add_staged(
    bake_dir: &Path,
    files: &[(String, PathBuf)],
    keep: Option<&str>,
    log: &mut dyn FnMut(&str),
    info: &Info,
    from: &Path,
    staging: &Path,
) -> io::Result<Info> {
    link_tree(from, staging)?;
    for (key, file) in files {
        let to = normalize(&staging.join(key));
        if !to.starts_with(staging) || !key.starts_with("api/") {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("not a path of a bake's files: {key}")));
        }
        std::fs::create_dir_all(to.parent().expect("a file's folder"))?;
        delete_if_exists(&to)?;
        let mut gz_name = to.file_name().expect("a file name").to_os_string();
        gz_name.push(".gz");
        let gz = to.with_file_name(gz_name);
        delete_if_exists(&gz)?;
        std::fs::copy(file, &to)?;
        if (GZIPPED.iter().any(|s| key.ends_with(s)) || key.starts_with(LAB))
            && std::fs::metadata(&to)?.len() >= GZIP_MIN
        {
            std::fs::write(&gz, world_bake::gzip(&std::fs::read(&to)?))?;
        }
    }
    let hash = baked_tree::hash(staging)?;
    if hash == info.hash {
        log(&format!("{}/{hash} holds these files already", bake_dir.display()));
        return Ok(info.clone());
    }
    let into = bake_dir.join(&hash);
    if !into.is_dir() {
        std::fs::rename(staging, &into)?;
    }
    let next = Info { hash: hash.clone(), ..info.clone() };
    let tmp = bake_dir.join(format!(".bake.json-{}", std::process::id()));
    std::fs::write(&tmp, next.to_pretty_json())?;
    std::fs::rename(&tmp, bake_dir.join(baked_tree::INFO))?;
    if keep != Some(info.hash.as_str()) {
        files::delete_tree(from)?;
    }
    let names: Vec<&str> = files.iter().map(|(k, _)| k.as_str()).collect();
    log(&format!("added {}: {}/{hash}", names.join(", "), bake_dir.display()));
    Ok(next)
}

/// `from`'s files under `to`, each a hard link to its own where the file system makes one.
fn link_tree(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let p = entry?.path();
        let q = to.join(p.file_name().expect("a name"));
        if p.is_dir() {
            link_tree(&p, &q)?;
        } else if std::fs::hard_link(&p, &q).is_err() {
            std::fs::copy(&p, &q)?;
        }
    }
    Ok(())
}

fn delete_if_exists(p: &Path) -> io::Result<()> {
    match std::fs::remove_file(p) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}

/// `Path.normalize`: `.` dropped, a name before `..` dropped with it.
fn normalize(p: &Path) -> PathBuf {
    let mut out: Vec<Component<'_>> = Vec::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if matches!(out.last(), Some(Component::Normal(_))) => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out.iter().collect()
}
