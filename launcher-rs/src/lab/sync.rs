//! The scripts folder kept in step with the account's script files (docs/self-hosted-bots.md §6.2, by the website's
//! contract, docs/hosted-engine.md §12.1), through the launcher's session (`/api/launcher/scripts`).
//!
//! `.fastrsc/sync.json` holds, for each path last in step, the account's version and the SHA-256 of the text both sides
//! had. A pass lists the account (each [`LIST_EVERY`] passes, or after a write it refused as stale) and reads the
//! folder, then for each path:
//!
//! - changed here and not there: written to the account on the version it was in step with, at most once a second a
//!   file ([`WRITE_GAP_MS`]); a new file on version 0;
//! - changed there and not here: written into the folder;
//! - deleted on one side and unchanged on the other: deleted on the other; one changed on the side that kept it is
//!   kept, and written back to the other;
//! - changed on both, to different texts: a conflict. The folder's text stays the file, as an open editor holds it, and
//!   the account's is written beside it as `name (account).ts`; the path is paused until that copy is deleted, and then
//!   the folder's text goes to the account on the version the copy was.
//!
//! Only `.ts` files sync: not those under `node_modules` or a folder or file whose name starts with a dot, nor the
//! `(account)` copies. A path the account does not take, a file past 128 KiB, one not UTF-8 text, or one past the
//! account's 256 files or 2 MiB stays in the folder alone, said once. The record is of one user: signed in as
//! another, the folder and the account are merged afresh, and nothing is deleted on either side.

use super::{Apis, ENGINE_DIR, SharedApis, write_atomic};
use crate::json::{self, Map, Value};
use crate::site::{ScriptFile, SiteApi, SiteError};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// An account's most files, and their most bytes together.
pub const FILES_MOST: usize = 256;
pub const BYTES_MOST: u64 = 2 << 20;
/// A file's most bytes.
pub const FILE_MOST: u64 = 128 << 10;
/// The least time between two writes of a file to the account.
pub const WRITE_GAP_MS: u64 = 1000;
/// A pass lists the account once in so many.
pub const LIST_EVERY: u64 = 5;
/// The time between passes.
pub const PASS_MS: u64 = 1000;
/// What a conflict's copy of the account's text ends with, in place of `.ts`.
pub const COPY: &str = " (account).ts";
pub const SYNC_FILE: &str = "sync.json";

/// What a file past the account's caps is told.
pub const PAST_CAPS: &str = "past your account's 256 files or 2 MiB";

/// A file of the account's, as its listing gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remote {
    pub path: String,
    pub version: i64,
    pub bytes: u64,
    pub api: u32,
}

/// A file of the account's, read whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteText {
    pub version: i64,
    pub text: String,
    pub api: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountError {
    /// The change was made on a version the account no longer has, or the file is gone: listed again.
    Stale,
    /// Past the account's caps.
    TooBig,
    /// The account refused the file, why.
    Refused(String),
    /// The session was refused: a sign-in is wanted.
    SignedOut,
    /// The website could not be reached, or failed.
    Down(String),
}

/// The account's script files.
pub trait Account {
    fn list(&self) -> impl Future<Output = Result<Vec<Remote>, AccountError>> + Send;
    fn read(&self, path: &str) -> impl Future<Output = Result<RemoteText, AccountError>> + Send;
    /// `text` written at `path` on version `base` (0 for a new file), of bot API `api`: the file as listed now.
    fn write(
        &self,
        path: &str,
        text: &str,
        base: i64,
        api: u32,
    ) -> impl Future<Output = Result<Remote, AccountError>> + Send;
    fn delete(&self, path: &str, base: i64) -> impl Future<Output = Result<(), AccountError>> + Send;
}

/// The account through the website's `/api/launcher/scripts`, with the machine's session token.
pub struct SiteAccount<'a> {
    pub site: &'a SiteApi,
    pub token: String,
}

fn remote_of(f: ScriptFile) -> Remote {
    Remote {
        path: f.path,
        version: f.version,
        bytes: f.bytes.max(0) as u64,
        api: f.api.clamp(0, i64::from(u32::MAX)) as u32,
    }
}

fn account_error(e: SiteError) -> AccountError {
    match e.status() {
        Some(401) => AccountError::SignedOut,
        Some(404 | 409) => AccountError::Stale,
        Some(413) => AccountError::TooBig,
        Some(400) => AccountError::Refused(e.to_string()),
        _ => AccountError::Down(e.to_string()),
    }
}

impl Account for SiteAccount<'_> {
    async fn list(&self) -> Result<Vec<Remote>, AccountError> {
        match self.site.scripts(&self.token).await {
            Ok(files) => Ok(files.into_iter().map(remote_of).collect()),
            Err(e) if e.status() == Some(401) => Err(AccountError::SignedOut),
            Err(e) => Err(AccountError::Down(e.to_string())),
        }
    }

    async fn read(&self, path: &str) -> Result<RemoteText, AccountError> {
        let t = self.site.script(&self.token, path).await.map_err(account_error)?;
        Ok(RemoteText { version: t.version, text: t.text, api: t.api.clamp(0, i64::from(u32::MAX)) as u32 })
    }

    async fn write(&self, path: &str, text: &str, base: i64, api: u32) -> Result<Remote, AccountError> {
        self.site.write_script(&self.token, path, text, base, api).await.map(remote_of).map_err(account_error)
    }

    async fn delete(&self, path: &str, base: i64) -> Result<(), AccountError> {
        self.site.delete_script(&self.token, path, base).await.map_err(account_error)
    }
}

/// Whether the account takes `path`: up to 8 segments of `[A-Za-z0-9_][A-Za-z0-9_. ()-]{0,63}` between `/`, at most
/// 200 bytes (hosted-engine §12.1).
pub fn account_path(path: &str) -> bool {
    let segments: Vec<&str> = path.split('/').collect();
    !path.is_empty()
        && path.len() <= 200
        && segments.len() <= 8
        && segments.iter().all(|s| {
            let b = s.as_bytes();
            !b.is_empty()
                && b.len() <= 64
                && (b[0].is_ascii_alphanumeric() || b[0] == b'_')
                && b[1..].iter().all(|c| c.is_ascii_alphanumeric() || b"_. ()-".contains(c))
        })
}

/// Whether a file at `path` is one that syncs, by its name: a `.ts` file, not under `node_modules` nor a dot name, and
/// not a conflict's copy.
pub fn synced(path: &str) -> bool {
    path.ends_with(".ts")
        && !path.ends_with(COPY)
        && path.split('/').all(|s| !s.is_empty() && !s.starts_with('.') && s != "node_modules")
}

/// The path of `path`'s conflict copy.
pub fn copy_of(path: &str) -> String {
    format!("{}{COPY}", path.strip_suffix(".ts").unwrap_or(path))
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// A path last in step: the account's version and the text's SHA-256.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub version: i64,
    pub hash: String,
}

/// `.fastrsc/sync.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    /// The user it is of.
    pub user: String,
    pub files: BTreeMap<String, Entry>,
    /// The paths paused while their conflict's copy is there.
    pub conflicts: BTreeSet<String>,
}

impl Record {
    pub fn file(folder: &Path) -> PathBuf {
        folder.join(ENGINE_DIR).join(SYNC_FILE)
    }

    /// `folder`'s; empty where it has none, or its file does not read.
    pub fn load(folder: &Path) -> Record {
        let Ok(o) =
            std::fs::read_to_string(Record::file(folder)).map_err(|e| e.to_string()).and_then(|t| json::object(&t))
        else {
            return Record::default();
        };
        let mut r = Record { user: o.string_or("user", Some("")).unwrap_or_default(), ..Record::default() };
        if let Ok(files) = o.map("files") {
            for (path, v) in &files.0 {
                if let Value::Map(e) = v
                    && let (Ok(version), Ok(hash)) = (e.number("version"), e.string("hash"))
                {
                    r.files.insert(path.clone(), Entry { version, hash });
                }
            }
        }
        r.conflicts = o.strings("conflicts").unwrap_or_default().into_iter().collect();
        r
    }

    pub fn save(&self, folder: &Path) -> Result<(), String> {
        let mut files = Map::new();
        for (path, e) in &self.files {
            files.put(
                path,
                Value::Map(Map::new().with("version", Value::Long(e.version)).with("hash", e.hash.as_str())),
            );
        }
        let o = Map::new()
            .with("user", self.user.as_str())
            .with("files", Value::Map(files))
            .with("conflicts", Value::List(self.conflicts.iter().map(|c| Value::Str(c.clone())).collect()));
        write_atomic(&Record::file(folder), format!("{}\n", json::pretty(&Value::Map(o))).as_bytes())
    }
}

/// A file of the folder's that syncs by its name, as a pass read it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Local {
    hash: String,
    bytes: u64,
    /// Why it stays in the folder alone, whatever its record.
    stays: Option<String>,
}

/// What the sync shows: the paths paused by a conflict, with their copies, and those staying here alone, with why.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub conflicts: Vec<(String, String)>,
    pub local: Vec<(String, String)>,
}

/// The scripts folder's sync with the account of one user.
pub struct FolderSync {
    folder: PathBuf,
    /// The bot API version a script first seen is taken as written for.
    api: u32,
    record: Record,
    changed: bool,
    apis: SharedApis,
    /// The account's files that sync by their names, by path, as last listed and since written; and the count and
    /// bytes of its others.
    remote: Option<BTreeMap<String, Remote>>,
    others: (usize, u64),
    relist: bool,
    /// Each file's time and length when its hash was last taken, and that hash or why it stays here.
    seen: HashMap<String, ((Option<SystemTime>, u64), Result<String, String>)>,
    /// When each path was last written to the account.
    wrote: HashMap<String, u64>,
    /// The paths said to stay here, with why, and those said so this pass.
    said: BTreeMap<String, String>,
    said_now: BTreeSet<String>,
    news: Vec<String>,
}

impl FolderSync {
    /// The sync of `folder` with `user`'s account, from its record; a record of another user's is merged afresh.
    pub fn new(folder: &Path, api: u32, user: &str) -> FolderSync {
        let mut record = Record::load(folder);
        let changed = record.user != user;
        if changed {
            record = Record { user: user.to_string(), ..Record::default() };
        }
        FolderSync {
            folder: folder.to_path_buf(),
            api,
            record,
            changed,
            apis: std::sync::Arc::new(std::sync::Mutex::new(Apis::load(folder))),
            remote: None,
            others: (0, 0),
            relist: false,
            seen: HashMap::new(),
            wrote: HashMap::new(),
            said: BTreeMap::new(),
            said_now: BTreeSet::new(),
            news: Vec::new(),
        }
    }

    /// Its scripts' bot API versions, for another writer of the folder's scripts.
    pub fn apis(&self) -> SharedApis {
        self.apis.clone()
    }

    fn apis_held(&self) -> std::sync::MutexGuard<'_, Apis> {
        self.apis.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn record(&self) -> &Record {
        &self.record
    }

    /// What happened since last asked, a line each.
    pub fn take_news(&mut self) -> Vec<String> {
        std::mem::take(&mut self.news)
    }

    pub fn status(&self) -> Status {
        Status {
            conflicts: self.record.conflicts.iter().map(|p| (p.clone(), copy_of(p))).collect(),
            local: self.said.iter().map(|(p, w)| (p.clone(), w.clone())).collect(),
        }
    }

    fn at(&self, path: &str) -> PathBuf {
        let mut p = self.folder.clone();
        p.extend(path.split('/'));
        p
    }

    /// The folder's files that sync by their names, each read where it changed since last read.
    fn scan(&mut self) -> BTreeMap<String, Local> {
        let mut out = BTreeMap::new();
        let mut todo = vec![(self.folder.clone(), String::new())];
        while let Some((dir, prefix)) = todo.pop() {
            let Ok(read) = std::fs::read_dir(&dir) else { continue };
            for e in read.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let path = format!("{prefix}{name}");
                if name.starts_with('.') || name == "node_modules" {
                    continue;
                }
                let Ok(meta) = e.metadata() else { continue };
                if meta.is_dir() {
                    todo.push((e.path(), format!("{path}/")));
                    continue;
                }
                if !meta.is_file() || !synced(&path) {
                    continue;
                }
                let stamp = (meta.modified().ok(), meta.len());
                let read = match self.seen.get(&path) {
                    Some((s, r)) if *s == stamp && stamp.0.is_some() => r.clone(),
                    _ => {
                        let r = if !account_path(&path) {
                            Err("a name your account does not take".to_string())
                        } else if meta.len() > FILE_MOST {
                            Err("more than 128 KiB".to_string())
                        } else {
                            match std::fs::read(e.path()) {
                                Ok(b) if std::str::from_utf8(&b).is_ok() && !b.contains(&0) => Ok(sha256(&b)),
                                Ok(_) => Err("not UTF-8 text".to_string()),
                                Err(_) => continue,
                            }
                        };
                        self.seen.insert(path.clone(), (stamp, r.clone()));
                        r
                    }
                };
                let (hash, stays) = match read {
                    Ok(h) => (h, None),
                    Err(why) => (String::new(), Some(why)),
                };
                out.insert(path, Local { hash, bytes: meta.len(), stays });
            }
        }
        self.seen.retain(|p, _| out.contains_key(p));
        out
    }

    /// The bot API version of each script recorded: a new one's as this engine's (`Apis::note`).
    fn note_apis(&mut self, local: &BTreeMap<String, Local>) {
        let mut apis = self.apis_held();
        if apis.note(local.keys(), self.api) {
            let _ = apis.save(&self.folder);
        }
    }

    /// The folder's scripts' bot API versions recorded, with no account: what a pass does while sync is off.
    pub fn note(&mut self) {
        let local = self.scan();
        self.note_apis(&local);
    }

    /// The text of `path` in the folder now, and its SHA-256; none where it is gone.
    fn now(&self, path: &str) -> Option<(String, String)> {
        let b = std::fs::read(self.at(path)).ok()?;
        let hash = sha256(&b);
        Some((String::from_utf8(b).ok()?, hash))
    }

    fn say(&mut self, path: &str, why: &str) {
        self.said_now.insert(path.to_string());
        if self.said.get(path).map(String::as_str) != Some(why) {
            self.said.insert(path.to_string(), why.to_string());
            self.news.push(format!("{path} stays on this machine only: {why}"));
        }
    }

    fn set(&mut self, path: &str, version: i64, hash: String) {
        self.record.files.insert(path.to_string(), Entry { version, hash });
        self.changed = true;
    }

    fn forget(&mut self, path: &str) {
        if self.record.files.remove(path).is_some() {
            self.changed = true;
        }
    }

    fn totals(&self) -> (usize, u64) {
        let r = self.remote.as_ref().map_or((0, 0), |m| (m.len(), m.values().map(|f| f.bytes).sum()));
        (r.0 + self.others.0, r.1 + self.others.1)
    }

    /// The account's refusal of `path`: a stale one lists it again, a cap or rule keeps the file here; the rest end
    /// the pass.
    fn refused(&mut self, path: &str, e: AccountError) -> Result<(), AccountError> {
        match e {
            AccountError::Stale => {
                self.relist = true;
                Ok(())
            }
            AccountError::TooBig => {
                self.say(path, PAST_CAPS);
                Ok(())
            }
            AccountError::Refused(why) => {
                self.say(path, &why);
                Ok(())
            }
            e => Err(e),
        }
    }

    /// One pass at `now_ms`: the account listed where `list` (or where a write found it stale), then each path brought
    /// into step. Ends at the first failure of the session or the website, its record kept.
    pub async fn pass<A: Account>(&mut self, account: &A, now_ms: u64, list: bool) -> Result<(), AccountError> {
        let r = self.pass_on(account, now_ms, list).await;
        let said_now = std::mem::take(&mut self.said_now);
        if r.is_ok() {
            self.said.retain(|p, _| said_now.contains(p));
        }
        if self.changed {
            if let Err(e) = self.record.save(&self.folder) {
                self.news.push(format!("the sync's record: {e}"));
            } else {
                self.changed = false;
            }
        }
        r
    }

    async fn pass_on<A: Account>(&mut self, account: &A, now_ms: u64, list: bool) -> Result<(), AccountError> {
        if list || self.relist || self.remote.is_none() {
            let all = account.list().await?;
            let (mine, others): (Vec<Remote>, Vec<Remote>) = all.into_iter().partition(|r| synced(&r.path));
            self.others = (others.len(), others.iter().map(|r| r.bytes).sum());
            self.remote = Some(mine.into_iter().map(|r| (r.path.clone(), r)).collect());
            self.relist = false;
        }
        let local = self.scan();
        self.note_apis(&local);
        let mut paths: BTreeSet<String> = local.keys().cloned().collect();
        paths.extend(self.remote.iter().flat_map(|m| m.keys().cloned()));
        paths.extend(self.record.files.keys().cloned());
        paths.extend(self.record.conflicts.iter().cloned());
        for p in paths {
            self.one(account, &p, local.get(&p), now_ms).await?;
        }
        Ok(())
    }

    async fn one<A: Account>(
        &mut self,
        account: &A,
        p: &str,
        local: Option<&Local>,
        now_ms: u64,
    ) -> Result<(), AccountError> {
        if self.record.conflicts.contains(p) {
            if self.at(&copy_of(p)).exists() {
                return Ok(());
            }
            self.record.conflicts.remove(p);
            self.changed = true;
            self.news.push(format!("{p} syncs again"));
        }
        if let Some(why) = local.and_then(|l| l.stays.clone()) {
            self.say(p, &why);
            return Ok(());
        }
        let remote = self.remote.as_ref().and_then(|m| m.get(p)).cloned();
        let entry = self.record.files.get(p).cloned();
        match (local, remote, entry) {
            (Some(l), Some(_), None) => self.meet(account, p, l).await,
            (Some(l), None, None) => self.upload(account, p, l, 0, now_ms).await,
            (None, Some(_), None) => self.download(account, p, None).await,
            (Some(l), Some(r), Some(e)) => match (l.hash != e.hash, r.version != e.version) {
                (false, false) => Ok(()),
                (true, false) => self.upload(account, p, l, e.version, now_ms).await,
                (false, true) => self.download(account, p, Some(&l.hash)).await,
                (true, true) => self.meet(account, p, l).await,
            },
            (Some(l), None, Some(e)) => {
                if l.hash != e.hash {
                    self.upload(account, p, l, 0, now_ms).await
                } else {
                    self.delete_here(p, &l.hash);
                    Ok(())
                }
            }
            (None, Some(r), Some(e)) => {
                if r.version != e.version {
                    self.download(account, p, None).await
                } else {
                    self.delete_there(account, p, e.version, now_ms).await
                }
            }
            (None, None, Some(_)) => {
                self.forget(p);
                Ok(())
            }
            (None, None, None) => Ok(()),
        }
    }

    /// `p` changed on both sides, or met for the first time: in step if the texts are the same, else a conflict.
    async fn meet<A: Account>(&mut self, account: &A, p: &str, l: &Local) -> Result<(), AccountError> {
        let t = match account.read(p).await {
            Ok(t) => t,
            Err(e) => return self.refused(p, e),
        };
        let hash = sha256(t.text.as_bytes());
        self.seen_remote(p, t.version, t.text.len() as u64, t.api);
        if hash == l.hash {
            let held = self.apis.clone();
            let mut apis = held.lock().unwrap_or_else(|e| e.into_inner());
            if self.now(p).map(|n| n.1) != Some(hash.clone()) {
                return Ok(());
            }
            self.set(p, t.version, hash);
            apis.of.insert(p.to_string(), t.api);
            let _ = apis.save(&self.folder);
            return Ok(());
        }
        let copy = copy_of(p);
        if let Err(e) = write_atomic(&self.at(&copy), t.text.as_bytes()) {
            self.news.push(format!("{copy}: {e}"));
            return Ok(());
        }
        self.set(p, t.version, hash);
        self.record.conflicts.insert(p.to_string());
        self.news.push(format!(
            "{p} changed here and on your account: your account's is beside it as {copy}; {p} syncs again once {copy} \
             is deleted"
        ));
        Ok(())
    }

    fn seen_remote(&mut self, p: &str, version: i64, bytes: u64, api: u32) {
        if let Some(m) = self.remote.as_mut() {
            m.insert(p.to_string(), Remote { path: p.to_string(), version, bytes, api });
        }
    }

    /// `l` written to the account on version `base`, within the gap and the caps.
    async fn upload<A: Account>(
        &mut self,
        account: &A,
        p: &str,
        l: &Local,
        base: i64,
        now_ms: u64,
    ) -> Result<(), AccountError> {
        if self.wrote.get(p).is_some_and(|t| now_ms < t + WRITE_GAP_MS) {
            return Ok(());
        }
        let (count, bytes) = self.totals();
        let old = self.remote.as_ref().and_then(|m| m.get(p)).map(|r| r.bytes);
        if (old.is_none() && count >= FILES_MOST) || bytes - old.unwrap_or(0) + l.bytes > BYTES_MOST {
            self.say(p, PAST_CAPS);
            return Ok(());
        }
        let (text, hash, api) = {
            let apis = self.apis_held();
            let Some((text, hash)) = self.now(p) else { return Ok(()) };
            (text, hash, apis.of.get(p).copied().unwrap_or(self.api))
        };
        if hash != l.hash {
            return Ok(());
        }
        self.wrote.insert(p.to_string(), now_ms);
        match account.write(p, &text, base, api).await {
            Ok(r) => {
                self.set(p, r.version, hash);
                self.seen_remote(p, r.version, r.bytes, r.api);
                Ok(())
            }
            Err(e) => self.refused(p, e),
        }
    }

    /// The account's `p` written into the folder, where the folder's is still the text hashed `expect` (none: no
    /// file).
    async fn download<A: Account>(&mut self, account: &A, p: &str, expect: Option<&str>) -> Result<(), AccountError> {
        let t = match account.read(p).await {
            Ok(t) => t,
            Err(e) => return self.refused(p, e),
        };
        let held = self.apis.clone();
        let mut apis = held.lock().unwrap_or_else(|e| e.into_inner());
        if self.now(p).map(|n| n.1).as_deref() != expect {
            return Ok(());
        }
        if let Err(e) = write_atomic(&self.at(p), t.text.as_bytes()) {
            self.news.push(format!("{p}: {e}"));
            return Ok(());
        }
        self.set(p, t.version, sha256(t.text.as_bytes()));
        self.seen_remote(p, t.version, t.text.len() as u64, t.api);
        apis.of.insert(p.to_string(), t.api);
        let _ = apis.save(&self.folder);
        Ok(())
    }

    /// The folder's `p` deleted, where it is still the text hashed `expect`.
    fn delete_here(&mut self, p: &str, expect: &str) {
        if self.now(p).map(|n| n.1).as_deref() != Some(expect) {
            return;
        }
        if let Err(e) = std::fs::remove_file(self.at(p)) {
            self.news.push(format!("{p}: {e}"));
            return;
        }
        self.forget(p);
    }

    /// The account's `p` deleted on version `base`, within the gap.
    async fn delete_there<A: Account>(
        &mut self,
        account: &A,
        p: &str,
        base: i64,
        now_ms: u64,
    ) -> Result<(), AccountError> {
        if self.wrote.get(p).is_some_and(|t| now_ms < t + WRITE_GAP_MS) {
            return Ok(());
        }
        self.wrote.insert(p.to_string(), now_ms);
        match account.delete(p, base).await {
            Ok(()) => {
                self.forget(p);
                if let Some(m) = self.remote.as_mut() {
                    m.remove(p);
                }
                Ok(())
            }
            Err(e) => self.refused(p, e),
        }
    }
}

/// `sync`'s folder kept in step while `on`, every [`PASS_MS`], through `site` with the token `token` holds; while off,
/// or signed out, its scripts' bot API versions alone recorded. `shown` is kept as the sync stands; each line of news
/// goes to `say`. Runs until the token's sender is dropped.
pub async fn keep_in_step(
    mut sync: FolderSync,
    on: bool,
    site: std::sync::Arc<SiteApi>,
    mut token: tokio::sync::watch::Receiver<String>,
    shown: std::sync::Arc<std::sync::Mutex<Shown>>,
    say: impl Fn(&str) + Send,
) {
    let mut n: u64 = 0;
    let mut down: Option<String> = None;
    loop {
        let state = if on {
            let account = SiteAccount { site: &site, token: token.borrow().clone() };
            let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
            match sync.pass(&account, now, n.is_multiple_of(LIST_EVERY)).await {
                Ok(()) => {
                    down = None;
                    "on"
                }
                Err(AccountError::SignedOut) => "signed out",
                Err(AccountError::Down(why)) => {
                    if down.as_ref() != Some(&why) {
                        say(&format!("the sync waits for the website: {why}"));
                        down = Some(why);
                    }
                    "waiting"
                }
                Err(_) => "on",
            }
        } else {
            sync.note();
            "off"
        };
        for line in sync.take_news() {
            say(&line);
        }
        *shown.lock().unwrap_or_else(|e| e.into_inner()) = Shown { state, status: sync.status() };
        n += 1;
        if state == "signed out" {
            if token.changed().await.is_err() {
                return;
            }
            n = 0;
            continue;
        }
        tokio::select! {
            _ = tokio::time::sleep(std::time::Duration::from_millis(PASS_MS)) => {}
            r = token.changed() => {
                if r.is_err() {
                    return;
                }
            }
        }
    }
}

/// The sync as the engine's control port shows it: `on`, `off`, `signed out` or `waiting` (for the website), and its
/// status.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub state: &'static str,
    pub status: Status,
}
