//! The manifest of an assembled data root.

use super::sha256;
use fastrsc_java::string;
use std::collections::BTreeMap;
use std::io;
use std::path::Path;

pub const FILE: &str = "fastrsc-data-root.manifest";
/// The reference commit the corpora were recorded on (docs/upstream-tracking.md §3.2).
pub const SOURCE: &str = "b62470c935c6b81cbc29c6248a42463ac88f528a";
/// The SHA-256 of that commit's embedded jar, as a recording's META names it.
pub const JAR: &str = "893dc55e5383f21b46abb885824ab965ea61f514b9a82b45590502cf86fbe5d4";
/// The directory every file of which the manifest lists: the world lists directories under it and reads what it
/// finds (the sleep words, CaptchaGenerator.java:95-96, :148). Elsewhere the world reads files by name.
pub const LISTED: &str = "conf/";

/// The manifest the data root's assembly writes into it, [`FILE`]: the reference commit and embedded jar the
/// reference's files came from, and each file's path and SHA-256. A live boot checks the data root against it.
///
/// Its lines are tab-separated: `source <commit>`, `jar <sha256>`, then `file <sha256> <path>` for each file in path
/// order, the path relative to the data root with `/` between names. A line starting `#` is a comment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataRootManifest {
    pub source: String,
    pub jar: String,
    /// Each file's SHA-256 by its path.
    pub files: BTreeMap<String, String>,
}

/// Why a manifest does not read.
#[derive(Debug)]
pub enum Unreadable {
    Io(io::Error),
    /// `IllegalArgumentException`'s message.
    Malformed(String),
}

fn sha(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A path relative to the data root, names joined by `/`, none of them empty, `.` or `..`.
pub fn check_path(path: &str) -> Result<&str, String> {
    let bad = || format!("not a data root path: {path}");
    if path.is_empty() || path.contains(['\\', '\t', '\n', '\r']) {
        return Err(bad());
    }
    if path.split('/').any(|name| name.is_empty() || name == "." || name == "..") {
        return Err(bad());
    }
    Ok(path)
}

fn field<'a>(f: &[&'a str], count: usize, index: usize) -> Result<&'a str, String> {
    if f.len() != count || f[index].is_empty() {
        return Err(format!("expected {count} fields"));
    }
    Ok(f[index])
}

impl DataRootManifest {
    pub fn new(source: &str, jar: &str, files: BTreeMap<String, String>) -> Result<DataRootManifest, String> {
        for path in files.keys() {
            check_path(path)?;
        }
        Ok(DataRootManifest { source: source.to_string(), jar: jar.to_string(), files })
    }

    /// The manifest `text` is.
    pub fn parse(text: &str) -> Result<DataRootManifest, String> {
        let mut source = None;
        let mut jar = None;
        let mut files = BTreeMap::new();
        for (i, line) in string::lines(text).into_iter().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let f: Vec<&str> = line.split('\t').collect();
            let read = (|| -> Result<(), String> {
                match f[0] {
                    "source" => source = Some(field(&f, 2, 1)?.to_string()),
                    "jar" => jar = Some(field(&f, 2, 1)?.to_string()),
                    "file" => {
                        let digest = field(&f, 3, 1)?;
                        if !sha(digest) {
                            return Err(format!("not a SHA-256: {digest}"));
                        }
                        let path = check_path(field(&f, 3, 2)?)?;
                        if files.insert(path.to_string(), digest.to_string()).is_some() {
                            return Err(format!("listed twice: {path}"));
                        }
                    }
                    _ => return Err("unknown line".to_string()),
                }
                Ok(())
            })();
            read.map_err(|e| format!("line {}: {e}", i + 1))?;
        }
        match (source, jar) {
            (Some(source), Some(jar)) => DataRootManifest::new(&source, &jar, files),
            (None, _) => Err("names no source".to_string()),
            (_, None) => Err("names no jar".to_string()),
        }
    }

    /// The data root's manifest; none when it has none.
    pub fn read(root: &Path) -> Result<Option<DataRootManifest>, Unreadable> {
        let file = root.join(FILE);
        if !file.exists() {
            return Ok(None);
        }
        let text = std::fs::read_to_string(file).map_err(Unreadable::Io)?;
        DataRootManifest::parse(&text).map(Some).map_err(Unreadable::Malformed)
    }

    /// The manifest's file, as it is written.
    pub fn text(&self) -> String {
        let mut s = String::new();
        s.push_str(
            "# The data root fastrsc.server.DataRootTool assembled. A live boot refuses it when a file listed here is \
             missing or changed,\n",
        );
        s.push_str(&format!("# or a file under {LISTED} is not listed (docs/deploy.md, The data root).\n"));
        s.push_str(&format!("source\t{}\njar\t{}\n", self.source, self.jar));
        for (path, digest) in &self.files {
            s.push_str(&format!("file\t{digest}\t{path}\n"));
        }
        s
    }

    /// What differs between the data root and this manifest, in path order: `missing <path>` and `changed <path>`
    /// for a file listed, `not listed <path>` for a file under [`LISTED`] it does not list. Links are followed, as
    /// the world follows them.
    pub fn differences(&self, root: &Path) -> io::Result<Vec<String>> {
        let mut found = BTreeMap::new();
        for (path, digest) in &self.files {
            let f = root.join(path);
            if !f.is_file() {
                found.insert(path.clone(), format!("missing {path}"));
            } else if sha256_of(&f)? != *digest {
                found.insert(path.clone(), format!("changed {path}"));
            }
        }
        let listed = root.join(LISTED);
        if listed.is_dir() {
            let mut walk = vec![(listed, LISTED.trim_end_matches('/').to_string())];
            while let Some((dir, name)) = walk.pop() {
                for entry in std::fs::read_dir(&dir)? {
                    let entry = entry?;
                    let path = format!("{name}/{}", entry.file_name().to_string_lossy());
                    let at = entry.path();
                    if at.is_dir() {
                        walk.push((at, path));
                    } else if at.is_file() && !self.files.contains_key(&path) {
                        found.insert(path.clone(), format!("not listed {path}"));
                    }
                }
            }
        }
        Ok(found.into_values().collect())
    }
}

/// A file's SHA-256, in hex.
pub fn sha256_of(file: &Path) -> io::Result<String> {
    Ok(sha256::digest_reader(std::fs::File::open(file)?)?.iter().map(|b| format!("{b:02x}")).collect())
}
