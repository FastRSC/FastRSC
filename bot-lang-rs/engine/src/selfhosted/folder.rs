//! The scripts folder as the lab's page edits it (docs/self-hosted-bots.md §5.1, web/frontend's folder.ts `httpFolder`):
//! under `/api/folder/`, the listing at `files`, each file's text at `files/<path>` with its revision in the ETag, written
//! with PUT (`If-Match` its base revision, or `If-None-Match: *` for a new file: 412 with the file as it is, or 404 where
//! it is gone), deleted with DELETE; folders made at `dirs/<path>`; moves at `rename` (`{from, to}`); and its changes at
//! `events`, as server-sent events named `changed`. A file's revision is the first 20 hex digits of its SHA-256. The
//! folder's own files (`.fastrsc/`), every hidden one and `node_modules` are none of the page's.
//!
//! Its scripts' bot API versions (`fastrsc_cli::lab::Apis`, shared with the folder's sync) at `apis`: `{"api",
//! "earlier": {path: version}}`, this engine's version and each file of an earlier one; and Update file at `update`
//! (`{path}`, docs/self-hosted-bots.md §6.3): the file as it was kept at `.fastrsc/originals/<path>`, then rewritten by
//! the migrations from its version to this engine's and recorded at it, all under the versions' lock; 422 with why
//! where a migration cannot rewrite it.

use bot_lang_compile::migrate::{API_VERSION, migrate};
use fastrsc_cli::lab::SharedApis;
use sha2::Digest;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::watch;

/// The most a file the page writes may hold.
pub const MAX_BYTES: usize = 2 << 20;
/// How often the folder is looked at for a change.
pub const LOOK_EVERY: Duration = Duration::from_millis(500);

/// A path within the folder: segments of letters, digits, `.`, `_`, `-`, brackets and spaces, none hidden, no `..`, no
/// `node_modules` (folder.ts `isPath`).
pub fn is_path(path: &str) -> bool {
    !path.is_empty()
        && path.chars().count() <= 512
        && path.split('/').all(|s| {
            !s.is_empty()
                && s.chars().all(|c| c.is_alphanumeric() || c == '_' || "- .()".contains(c))
                && !s.starts_with('.')
                && !s.ends_with(' ')
                && s != "node_modules"
        })
}

/// A file the lab keeps: TypeScript, declarations aside (folder.ts `isFile`).
pub fn is_file(path: &str) -> bool {
    is_path(path) && path.ends_with(".ts") && !path.ends_with(".d.ts")
}

/// A file's revision: its content's hash.
pub fn rev_of(bytes: &[u8]) -> String {
    sha2::Sha256::digest(bytes).iter().take(10).map(|b| format!("{b:02x}")).collect()
}

/// A file of the listing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub path: String,
    pub rev: String,
    pub bytes: u64,
    pub modified_ms: u64,
}

/// An answer: its status, its headers beyond the length, and its body.
#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

fn text(status: u16, message: &str) -> Answer {
    Answer {
        status,
        headers: vec![("content-type".into(), "text/plain; charset=utf-8".into())],
        body: message.as_bytes().to_vec(),
    }
}

fn empty(status: u16) -> Answer {
    Answer { status, headers: Vec::new(), body: Vec::new() }
}

pub struct ScriptsFolder {
    dir: PathBuf,
    /// One change at a time: a write reads the revision it is checked against, and nothing comes between.
    changes: Mutex<()>,
    /// Bumped at each change seen in the folder.
    changed: watch::Sender<u64>,
    /// Its scripts' bot API versions, where something keeps them.
    apis: Option<SharedApis>,
}

impl ScriptsFolder {
    pub fn new(dir: &Path) -> ScriptsFolder {
        ScriptsFolder { dir: dir.to_path_buf(), changes: Mutex::new(()), changed: watch::channel(0).0, apis: None }
    }

    /// With its scripts' bot API versions kept in `apis`.
    pub fn with_apis(mut self, apis: SharedApis) -> ScriptsFolder {
        self.apis = Some(apis);
        self
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn at(&self, path: &str) -> PathBuf {
        path.split('/').fold(self.dir.clone(), |p, s| p.join(s))
    }

    /// The text of its file at `path`; None for none, or one not of the page's.
    pub fn read(&self, path: &str) -> Option<String> {
        if !is_file(path) {
            return None;
        }
        std::fs::read_to_string(self.at(path)).ok()
    }

    /// Its files and folders, sorted.
    pub fn listing(&self) -> (Vec<Listed>, Vec<String>) {
        let (mut files, mut dirs) = (Vec::new(), Vec::new());
        let mut todo = vec![String::new()];
        while let Some(at) = todo.pop() {
            let Ok(read) = std::fs::read_dir(if at.is_empty() { self.dir.clone() } else { self.at(&at) }) else {
                continue;
            };
            for e in read.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let path = if at.is_empty() { name } else { format!("{at}/{name}") };
                let Ok(kind) = e.file_type() else { continue };
                if kind.is_dir() && is_path(&path) {
                    dirs.push(path.clone());
                    todo.push(path);
                } else if kind.is_file() && is_file(&path) {
                    let Ok(bytes) = std::fs::read(e.path()) else { continue };
                    let modified_ms = e
                        .metadata()
                        .ok()
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map_or(0, |d| d.as_millis() as u64);
                    files.push(Listed { path, rev: rev_of(&bytes), bytes: bytes.len() as u64, modified_ms });
                }
            }
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        dirs.sort();
        (files, dirs)
    }

    /// What the folder holds now, as a stamp that changes when a file or folder of the page's does.
    fn stamp(&self) -> Vec<(String, u64, SystemTime)> {
        let mut out = Vec::new();
        let mut todo = vec![self.dir.clone()];
        while let Some(d) = todo.pop() {
            let Ok(read) = std::fs::read_dir(&d) else { continue };
            for e in read.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') || name == "node_modules" {
                    continue;
                }
                let Ok(m) = e.metadata() else { continue };
                if m.is_dir() {
                    todo.push(e.path());
                }
                out.push((e.path().to_string_lossy().into_owned(), m.len(), m.modified().unwrap_or(UNIX_EPOCH)));
            }
        }
        out.sort();
        out
    }

    /// Looks at the folder every `LOOK_EVERY` for good, telling `changes` of each change.
    pub async fn follow(&self) {
        let mut was = self.stamp();
        loop {
            tokio::time::sleep(LOOK_EVERY).await;
            let now = self.stamp();
            if now != was {
                was = now;
                self.changed.send_modify(|n| *n += 1);
            }
        }
    }

    /// Told of each change the folder's follow sees.
    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changed.subscribe()
    }

    /// The answer to a call of `method` on `route`, the path under `/api/folder/` decoded, with `headers` (their names
    /// in lower case) and `body`; None for `events`, which the server streams.
    pub fn answer(&self, method: &str, route: &str, headers: &[(String, String)], body: &[u8]) -> Option<Answer> {
        let header = |n: &str| headers.iter().find(|h| h.0 == n).map(|h| h.1.as_str());
        Some(match route {
            "files" if method == "GET" => {
                let (files, dirs) = self.listing();
                let files: Vec<_> = files.iter().map(|f| serde_json::json!({"path": f.path, "rev": f.rev})).collect();
                let json = serde_json::json!({"files": files, "dirs": dirs, "open": null}).to_string();
                Answer {
                    status: 200,
                    headers: vec![
                        ("content-type".into(), "application/json".into()),
                        ("cache-control".into(), "no-store".into()),
                    ],
                    body: json.into_bytes(),
                }
            }
            "files" => text(405, "GET."),
            "events" if method == "GET" => return None,
            "events" => text(405, "GET."),
            "rename" if method == "POST" => self.rename(body),
            "rename" => text(405, "POST."),
            "apis" if method == "GET" => self.apis(),
            "apis" => text(405, "GET."),
            "update" if method == "POST" => self.update(body),
            "update" => text(405, "POST."),
            _ => {
                if let Some(path) = route.strip_prefix("files/") {
                    self.file(method, path, header("if-match"), header("if-none-match"), body)
                } else if let Some(dir) = route.strip_prefix("dirs/") {
                    if method != "PUT" {
                        text(405, "PUT.")
                    } else if !is_path(dir) {
                        text(400, &format!("Not a path: {dir}."))
                    } else {
                        let _one = self.changes.lock().unwrap_or_else(|e| e.into_inner());
                        match std::fs::create_dir_all(self.at(dir)) {
                            Ok(()) => empty(204),
                            Err(e) => text(500, &e.to_string()),
                        }
                    }
                } else {
                    text(404, &format!("No {route}."))
                }
            }
        })
    }

    fn file(&self, method: &str, path: &str, if_match: Option<&str>, if_none: Option<&str>, body: &[u8]) -> Answer {
        match method {
            "GET" => {
                if !is_file(path) {
                    return text(404, &format!("No file {path}."));
                }
                match std::fs::read(self.at(path)) {
                    Ok(bytes) => Answer {
                        status: 200,
                        headers: vec![
                            ("content-type".into(), "text/plain; charset=utf-8".into()),
                            ("etag".into(), format!("\"{}\"", rev_of(&bytes))),
                            ("cache-control".into(), "no-store".into()),
                        ],
                        body: bytes,
                    },
                    Err(_) => text(404, &format!("No file {path}.")),
                }
            }
            "PUT" => {
                if !is_file(path) {
                    return text(400, &format!("Not a script or library file: {path}."));
                }
                if body.len() > MAX_BYTES {
                    return text(413, "Too big.");
                }
                let base = if_match.and_then(|m| m.strip_prefix('"')?.strip_suffix('"'));
                let create = if_none == Some("*");
                if base.is_none() && !create {
                    return text(428, "A write names the revision it was made from.");
                }
                let at = self.at(path);
                let _one = self.changes.lock().unwrap_or_else(|e| e.into_inner());
                let now = std::fs::read(&at).ok();
                if now.is_none() && at.exists() {
                    return text(409, &format!("{path} is a folder."));
                }
                if now.is_none() && !create {
                    return text(404, &format!("No file {path}."));
                }
                if let Some(now) = now.as_ref()
                    && (create || Some(rev_of(now).as_str()) != base)
                {
                    return Answer {
                        status: 412,
                        headers: vec![
                            ("content-type".into(), "text/plain; charset=utf-8".into()),
                            ("etag".into(), format!("\"{}\"", rev_of(now))),
                        ],
                        body: now.clone(),
                    };
                }
                let written = fastrsc_cli::files::replace(&at, body, ".fastrsc-", false);
                match written {
                    Ok(()) => Answer {
                        status: if now.is_none() { 201 } else { 200 },
                        headers: vec![("etag".into(), format!("\"{}\"", rev_of(body)))],
                        body: Vec::new(),
                    },
                    Err(e) => text(500, &e.to_string()),
                }
            }
            "DELETE" => {
                if !is_path(path) {
                    return text(400, &format!("Not a path: {path}."));
                }
                let at = self.at(path);
                let _one = self.changes.lock().unwrap_or_else(|e| e.into_inner());
                let removed = match std::fs::symlink_metadata(&at) {
                    Err(_) => return text(404, &format!("No {path}.")),
                    Ok(m) if m.is_dir() => std::fs::remove_dir_all(&at),
                    Ok(_) => std::fs::remove_file(&at),
                };
                match removed {
                    Ok(()) => empty(204),
                    Err(e) => text(500, &e.to_string()),
                }
            }
            _ => text(405, "GET, PUT or DELETE."),
        }
    }

    fn apis(&self) -> Answer {
        let earlier: serde_json::Map<String, serde_json::Value> = match &self.apis {
            Some(a) => a
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .of
                .iter()
                .filter(|(p, v)| **v < API_VERSION && is_file(p))
                .map(|(p, v)| (p.clone(), (*v).into()))
                .collect(),
            None => serde_json::Map::new(),
        };
        let json = serde_json::json!({"api": API_VERSION, "earlier": earlier}).to_string();
        Answer {
            status: 200,
            headers: vec![
                ("content-type".into(), "application/json".into()),
                ("cache-control".into(), "no-store".into()),
            ],
            body: json.into_bytes(),
        }
    }

    fn update(&self, body: &[u8]) -> Answer {
        let v: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
        let Some(path) = v["path"].as_str().filter(|p| is_file(p)) else {
            return text(400, "A file's path.");
        };
        let Some(apis) = &self.apis else { return text(503, "No versions kept.") };
        let mut apis = apis.lock().unwrap_or_else(|e| e.into_inner());
        let _one = self.changes.lock().unwrap_or_else(|e| e.into_inner());
        let from = apis.of.get(path).copied().unwrap_or(API_VERSION);
        if from >= API_VERSION {
            return text(409, &format!("{path} is of this bot API."));
        }
        let at = self.at(path);
        let Ok(was) = std::fs::read_to_string(&at) else { return text(404, &format!("No file {path}.")) };
        let m = match migrate(&was, from) {
            Ok(m) => m,
            Err(stuck) => return text(422, &stuck.message),
        };
        let kept =
            path.split('/').fold(self.dir.join(fastrsc_cli::lab::ENGINE_DIR).join("originals"), |p, s| p.join(s));
        let keep = kept.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(|e| e.to_string());
        if let Err(e) = keep.and_then(|()| fastrsc_cli::lab::write_atomic(&kept, was.as_bytes())) {
            return text(500, &e);
        }
        if let Err(e) = fastrsc_cli::files::replace(&at, m.text.as_bytes(), ".fastrsc-", false) {
            return text(500, &e.to_string());
        }
        apis.of.insert(path.to_string(), API_VERSION);
        if let Err(e) = apis.save(&self.dir) {
            return text(500, &e);
        }
        Answer {
            status: 200,
            headers: vec![("etag".into(), format!("\"{}\"", rev_of(m.text.as_bytes())))],
            body: Vec::new(),
        }
    }

    fn rename(&self, body: &[u8]) -> Answer {
        let v: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
        let (Some(from), Some(to)) = (v["from"].as_str(), v["to"].as_str()) else {
            return text(400, "A move from a path to a path.");
        };
        if !is_path(from) || !is_path(to) {
            return text(400, "A move from a path to a path.");
        }
        let (a, b) = (self.at(from), self.at(to));
        let _one = self.changes.lock().unwrap_or_else(|e| e.into_inner());
        let Ok(m) = std::fs::metadata(&a) else { return text(404, &format!("No {from}.")) };
        if m.is_file() && !is_file(to) {
            return text(400, &format!("Not a script or library file: {to}."));
        }
        if b.exists() {
            return text(409, &format!("{to} is there already."));
        }
        if to.starts_with(&format!("{from}/")) {
            return text(400, &format!("{from} cannot go into itself."));
        }
        match b.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::rename(&a, &b)) {
            Ok(()) => empty(204),
            Err(e) => text(500, &e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> (ScriptsFolder, PathBuf) {
        let dir = std::env::temp_dir().join(format!("fastrsc-folder-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        std::fs::create_dir_all(dir.join(".fastrsc")).unwrap();
        std::fs::create_dir_all(dir.join("node_modules/x")).unwrap();
        std::fs::write(dir.join("woodcutter.ts"), "// chops\n").unwrap();
        std::fs::write(dir.join("lib/miner.ts"), "// mines\n").unwrap();
        std::fs::write(dir.join("bot.d.ts"), "").unwrap();
        std::fs::write(dir.join(".fastrsc/bots.json"), "{}").unwrap();
        std::fs::write(dir.join("node_modules/x/a.ts"), "").unwrap();
        (ScriptsFolder::new(&dir), dir)
    }

    fn h(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect()
    }

    fn etag(a: &Answer) -> String {
        a.headers.iter().find(|h| h.0 == "etag").map(|h| h.1.trim_matches('"').to_owned()).unwrap_or_default()
    }

    #[test]
    fn the_listing_holds_the_scripts_and_folders_and_none_of_the_engines_or_npms() {
        let (f, dir) = folder("listing");
        let a = f.answer("GET", "files", &[], b"").unwrap();
        let v: serde_json::Value = serde_json::from_slice(&a.body).unwrap();
        assert_eq!(
            v,
            serde_json::json!({"files": [{"path": "lib/miner.ts", "rev": rev_of(b"// mines\n")},
                {"path": "woodcutter.ts", "rev": rev_of(b"// chops\n")}], "dirs": ["lib"], "open": null})
        );
        assert_eq!(f.answer("GET", "files/.fastrsc/bots.json", &[], b"").unwrap().status, 404);
        assert_eq!(f.answer("GET", "files/../secret.ts", &[], b"").unwrap().status, 404);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn update_file_rewrites_a_script_of_an_earlier_bot_api_and_records_it_at_this_engines() {
        let (f, dir) = folder("update");
        let old = "export function onTick(): Action {\n    const w = bot.wallAt(1, 2);\n    return idle();\n}\n";
        let stuck = "const f = bot.wallAt;\n";
        std::fs::write(dir.join("old.ts"), old).unwrap();
        std::fs::write(dir.join("stuck.ts"), stuck).unwrap();
        let mut apis = fastrsc_cli::lab::Apis::default();
        apis.of.insert("old.ts".into(), 0);
        apis.of.insert("stuck.ts".into(), 0);
        apis.of.insert("woodcutter.ts".into(), API_VERSION);
        let apis = std::sync::Arc::new(std::sync::Mutex::new(apis));
        let f = f.with_apis(apis.clone());
        let listed = |f: &ScriptsFolder| -> serde_json::Value {
            serde_json::from_slice(&f.answer("GET", "apis", &[], b"").unwrap().body).unwrap()
        };
        assert_eq!(listed(&f), serde_json::json!({"api": API_VERSION, "earlier": {"old.ts": 0, "stuck.ts": 0}}));

        let done = f.answer("POST", "update", &[], br#"{"path":"old.ts"}"#).unwrap();
        let now = std::fs::read_to_string(dir.join("old.ts")).unwrap();
        assert_eq!((done.status, etag(&done)), (200, rev_of(now.as_bytes())));
        assert_eq!(now, migrate(old, 0).unwrap().text);
        assert!(now.contains("bot.wallsAt(1, 2)[0]"), "{now}");
        assert_eq!(apis.lock().unwrap().of["old.ts"], API_VERSION);
        assert_eq!(fastrsc_cli::lab::Apis::load(&dir).of["old.ts"], API_VERSION, "saved");
        assert_eq!(
            std::fs::read_to_string(dir.join(".fastrsc/originals/old.ts")).unwrap(),
            old,
            "the earlier text kept"
        );
        assert_eq!(listed(&f), serde_json::json!({"api": API_VERSION, "earlier": {"stuck.ts": 0}}));

        let refused = f.answer("POST", "update", &[], br#"{"path":"stuck.ts"}"#).unwrap();
        assert_eq!((refused.status, refused.body.as_slice()), (422, &b"bot.wallAt not called"[..]));
        assert_eq!(std::fs::read_to_string(dir.join("stuck.ts")).unwrap(), stuck, "left as it is");
        assert!(!dir.join(".fastrsc/originals/stuck.ts").exists());
        assert_eq!(apis.lock().unwrap().of["stuck.ts"], 0);
        assert_eq!(f.answer("POST", "update", &[], br#"{"path":"woodcutter.ts"}"#).unwrap().status, 409);
        assert_eq!(f.answer("POST", "update", &[], br#"{"path":"../x.ts"}"#).unwrap().status, 400);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_write_names_its_base_and_a_stale_one_is_answered_with_the_file_as_it_is() {
        let (f, dir) = folder("write");
        let got = f.answer("GET", "files/woodcutter.ts", &[], b"").unwrap();
        assert_eq!(got.body, b"// chops\n");
        let base = etag(&got);
        assert_eq!(f.answer("PUT", "files/woodcutter.ts", &[], b"x").unwrap().status, 428);
        let ok =
            f.answer("PUT", "files/woodcutter.ts", &h(&[("if-match", &format!("\"{base}\""))]), b"// v2\n").unwrap();
        assert_eq!((ok.status, etag(&ok)), (200, rev_of(b"// v2\n")));
        let stale = f.answer("PUT", "files/woodcutter.ts", &h(&[("if-match", &format!("\"{base}\""))]), b"x").unwrap();
        assert_eq!((stale.status, stale.body.as_slice()), (412, &b"// v2\n"[..]));
        let made = f.answer("PUT", "files/new/one.ts", &h(&[("if-none-match", "*")]), b"1").unwrap();
        assert_eq!(made.status, 201);
        assert_eq!(f.answer("PUT", "files/new/one.ts", &h(&[("if-none-match", "*")]), b"2").unwrap().status, 412);
        assert_eq!(f.answer("PUT", "files/notes.txt", &h(&[("if-none-match", "*")]), b"").unwrap().status, 400);
        let moved = f.answer("POST", "rename", &[], br#"{"from":"new/one.ts","to":"lib/one.ts"}"#).unwrap();
        assert_eq!(moved.status, 204);
        assert_eq!(std::fs::read(dir.join("lib/one.ts")).unwrap(), b"1");
        assert_eq!(f.answer("PUT", "dirs/more/deep", &[], b"").unwrap().status, 204);
        assert!(dir.join("more/deep").is_dir());
        assert_eq!(f.answer("DELETE", "files/lib", &[], b"").unwrap().status, 204);
        assert!(!dir.join("lib").exists());
        assert!(f.answer("GET", "events", &[], b"").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_change_made_on_disk_is_heard_and_a_write_over_it_refused_keeping_the_disks_text() {
        let (f, dir) = folder("disk");
        let f = std::sync::Arc::new(f);
        let rt = tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap();
        rt.block_on(async {
            let mut changes = f.changes();
            let follow = f.clone();
            let followed = tokio::spawn(async move { follow.follow().await });
            let heard = |changes: &mut watch::Receiver<u64>| {
                let mut c = changes.clone();
                async move { tokio::time::timeout(LOOK_EVERY * 10, c.changed()).await.is_ok() }
            };
            let base = etag(&f.answer("GET", "files/woodcutter.ts", &[], b"").unwrap());
            tokio::time::sleep(LOOK_EVERY * 2).await;
            changes.mark_unchanged();
            std::fs::write(dir.join("woodcutter.ts"), "// another editor\n").unwrap();
            assert!(heard(&mut changes).await, "the change heard");
            let over = f
                .answer("PUT", "files/woodcutter.ts", &h(&[("if-match", &format!("\"{base}\""))]), b"// page\n")
                .unwrap();
            assert_eq!((over.status, over.body.as_slice()), (412, &b"// another editor\n"[..]));
            assert_eq!(std::fs::read(dir.join("woodcutter.ts")).unwrap(), b"// another editor\n", "the disk's kept");
            changes.mark_unchanged();
            std::fs::create_dir_all(dir.join("new")).unwrap();
            std::fs::write(dir.join("new/fisher.ts"), "").unwrap();
            assert!(heard(&mut changes).await, "a file in a new folder heard");
            let listed: serde_json::Value =
                serde_json::from_slice(&f.answer("GET", "files", &[], b"").unwrap().body).unwrap();
            assert!(listed["files"].as_array().unwrap().iter().any(|f| f["path"] == "new/fisher.ts"));
            changes.mark_unchanged();
            std::fs::write(dir.join("node_modules/x/a.ts"), "// npm's\n").unwrap();
            std::fs::write(dir.join(".fastrsc/bots.json"), "{\"bots\":[]}").unwrap();
            assert!(!heard(&mut changes).await, "npm's and the engine's own files are none of the page's");
            followed.abort();
        });
        let new = |path: &str| f.answer("PUT", path, &h(&[("if-none-match", "*")]), b"x").unwrap().status;
        assert_eq!(new("files/../outside.ts"), 400, "outside the folder");
        assert_eq!(new("files/node_modules/x/b.ts"), 400, "node_modules");
        assert_eq!(new("files/.fastrsc/x.ts"), 400, "the engine's own");
        assert!(!dir.join("../outside.ts").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
