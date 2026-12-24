//! `fastrsc.backbone.admin.ScriptFiles`: a user's bot script files, as the lab syncs them (docs/hosted-engine.md
//! §12.1): each a path and its text, with a version that every change of it takes anew from one sequence, so no version
//! is ever a file's twice. A change names the version it was made on (`base`, 0 for a file new to the user): one made
//! on another is refused as [`STALE`](hosted_refused::STALE) with the version the file has, and the page merges and
//! tries again. Writes take the user's row first, so two of the user's at once go one after the other, and the caps
//! hold across them: [`FILE_MOST`] bytes a file, [`USER_MOST`] and [`USER_FILES`] the user's files together. Each file
//! is of the bot API version it was written for (`api`), and is migrated to the current one ([`hosted_bots::API`]) as
//! a deploy brings it (docs/hosted-engine.md §12.4): its text before its last migration kept, and why one left it as it
//! was.
//! A deliberate deviation (design §2, D-hosted-engine).

use fastrsc_backbone::database::Database;
use fastrsc_backbone::sql::{Conn, P, SqlError, get};
use tokio_postgres::Row;

use crate::accounts::{self, Error};
use crate::hosted_bots;
use crate::hosted_refused::{self, HostedRefused};
use crate::json::Value;

/// The most bytes of a file's text, as UTF-8.
pub const FILE_MOST: i32 = 128 * 1024;
/// The most bytes of a user's files together.
pub const USER_MOST: i32 = 2 * 1024 * 1024;
/// The most files a user has.
pub const USER_FILES: i32 = 256;
/// The most segments of a path.
pub const PATH_SEGMENTS: usize = 8;
/// The most bytes of a path.
pub const PATH_MOST: usize = 200;

/// `SEGMENT`, `[A-Za-z0-9_][A-Za-z0-9_. ()-]{0,63}`, matched whole.
fn segment(s: &str) -> bool {
    let b = s.as_bytes();
    let first = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let rest = |c: u8| first(c) || matches!(c, b'.' | b' ' | b'(' | b')' | b'-');
    !b.is_empty() && b.len() <= 64 && first(b[0]) && b[1..].iter().all(|&c| rest(c))
}

/// `ScriptFiles.File`: a file as a listing has it: its path, version, size in bytes, when it last changed (epoch ms),
/// the bot API version it is written for, and why the last migration left it at that one ("" for none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub version: i64,
    pub bytes: i32,
    pub updated_ms: i64,
    pub api: i32,
    pub stuck: String,
}

/// `ScriptFiles.Text`: a file whole, with the text and the version it had before its last migration, if one changed
/// it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    pub path: String,
    pub version: i64,
    pub text: String,
    pub api: i32,
    pub stuck: String,
    pub original: Option<String>,
    pub original_api: Option<i32>,
}

const TEXT: &str = "path, version, text, api, stuck, original, original_api";
const FILE: &str = "version, bytes, (extract(epoch FROM updated_at) * 1000)::bigint, api, stuck";

fn text(r: &Row) -> Result<Text, SqlError> {
    let original_api = get::int(r, 7)?;
    let original = get::opt_string(r, 6)?;
    // `wasNull` follows the read of `original`, the last column read: `original_api` is none where `original` is.
    let original_api = original.as_ref().map(|_| original_api);
    Ok(Text {
        path: get::string(r, 1)?,
        version: get::long(r, 2)?,
        text: get::string(r, 3)?,
        api: get::int(r, 4)?,
        stuck: get::string(r, 5)?,
        original,
        original_api,
    })
}

fn file(path: &str, r: &Row) -> Result<File, SqlError> {
    Ok(File {
        path: path.to_string(),
        version: get::long(r, 1)?,
        bytes: get::int(r, 2)?,
        updated_ms: get::long(r, 3)?,
        api: get::int(r, 4)?,
        stuck: get::string(r, 5)?,
    })
}

/// `db.idempotent(work)`, as [`accounts::tx`] carries an error made inside it.
fn idempotent<T>(db: &Database, mut work: impl FnMut(&mut Conn) -> Result<T, Error>) -> Result<T, Error> {
    let mut kept = None;
    let out = db.idempotent(|c| {
        kept = None;
        work(c).map_err(|e| e.into_failure(&mut kept))
    });
    out.map_err(|f| accounts::recover(f, &mut kept))
}

pub struct ScriptFiles {
    db: Database,
}

/// Whether `path` is a file's path: segments split by `/`, each of letters, digits and `_ . ( ) -` and spaces, none
/// starting with a dot or a space.
pub fn valid(path: Option<&str>) -> bool {
    let Some(path) = path else {
        return false;
    };
    if path.is_empty() || path.len() > PATH_MOST {
        return false;
    }
    let segments: Vec<&str> = path.split('/').collect();
    if segments.len() > PATH_SEGMENTS {
        return false;
    }
    segments.into_iter().all(segment)
}

fn path(path: Option<&str>) -> Result<String, Error> {
    match path {
        Some(p) if valid(Some(p)) => Ok(p.to_string()),
        _ => Err(HostedRefused::rules(format!(
            "not a file's path: segments of letters, digits, _ . ( ) - and spaces, at most {PATH_SEGMENTS} of them and {PATH_MOST} bytes"
        ))
        .into()),
    }
}

impl ScriptFiles {
    pub(crate) fn new(db: Database) -> ScriptFiles {
        ScriptFiles { db }
    }

    /// The user's files, by path.
    pub fn list(&self, user: i64) -> Result<Vec<File>, Error> {
        idempotent(&self.db, |c| {
            let mut out = Vec::new();
            for r in c.query(
                &format!("SELECT path, {FILE} FROM script_files WHERE user_id = ? ORDER BY path COLLATE \"C\""),
                &[P::Long(user)],
            )? {
                let path = get::string(&r, 1)?;
                out.push(File {
                    path,
                    version: get::long(&r, 2)?,
                    bytes: get::int(&r, 3)?,
                    updated_ms: get::long(&r, 4)?,
                    api: get::int(&r, 5)?,
                    stuck: get::string(&r, 6)?,
                });
            }
            Ok(out)
        })
    }

    /// The user's file at `path`; [`NOT_FOUND`](hosted_refused::NOT_FOUND) for none.
    pub fn read(&self, user: i64, path: Option<&str>) -> Result<Text, Error> {
        let at = self::path(path)?;
        let t = idempotent(&self.db, |c| {
            let rows = c.query(
                &format!("SELECT {TEXT} FROM script_files WHERE user_id = ? AND path = ?"),
                &[P::Long(user), P::str(&at)],
            )?;
            Ok(match rows.first() {
                Some(r) => Some(text(r)?),
                None => None,
            })
        })?;
        t.ok_or_else(|| HostedRefused::not_found(format!("no file {at} of yours")).into())
    }

    /// Every file of the user's whole, by path: what a compile of theirs reads.
    pub fn all(&self, user: i64) -> Result<Vec<(String, Text)>, Error> {
        accounts::snapshot(&self.db, |c| Ok(all_in(c, user)?))
    }

    /// The users with a file of an earlier bot API than [`hosted_bots::API`], stuck or not.
    pub fn behind(&self) -> Result<Vec<i64>, Error> {
        accounts::snapshot(&self.db, |c| {
            let mut out = Vec::new();
            for r in c.query(
                "SELECT DISTINCT user_id FROM script_files WHERE api < ? ORDER BY user_id",
                &[P::Int(hosted_bots::API)],
            )? {
                out.push(get::long(&r, 1)?);
            }
            Ok(out)
        })
    }

    /// The user's file `was` migrated to [`hosted_bots::API`]: `text` its text now, none where the migrations changed
    /// nothing, when it keeps its version; its text before this migration kept. Nothing where the file changed since
    /// `was` was read: what changed it migrates it again, at the next deploy.
    pub fn migrated(&self, user: i64, was: &Text, text: Option<&str>) -> Result<(), Error> {
        accounts::tx(&self.db, |c| {
            let sql = if text.is_none() {
                "UPDATE script_files SET api = ?, stuck = '' WHERE user_id = ? AND path = ? AND version = ?"
            } else {
                "UPDATE script_files SET api = ?, stuck = '', original = text, original_api = api, text = ?, version = nextval('script_file_versions'), updated_at = now() WHERE user_id = ? AND path = ? AND version = ?"
            };
            let mut params = vec![P::Int(hosted_bots::API)];
            if let Some(t) = text {
                params.push(P::str(t));
            }
            params.push(P::Long(user));
            params.push(P::str(&was.path));
            params.push(P::Long(was.version));
            c.update(sql, &params)?;
            Ok(())
        })
    }

    /// The user's file `was` left at its version by a migration that cannot rewrite it, for `why`.
    pub fn stuck(&self, user: i64, was: &Text, why: &str) -> Result<(), Error> {
        accounts::tx(&self.db, |c| {
            c.update(
                "UPDATE script_files SET stuck = ? WHERE user_id = ? AND path = ? AND version = ?",
                &[P::str(why), P::Long(user), P::str(&was.path), P::Long(was.version)],
            )?;
            Ok(())
        })
    }

    /// Writes `text`, of bot API version `api`, to the user's file at `path`, made on version `base` (0 for a file
    /// the user has not): its new version, the file as a listing has it.
    pub fn write(&self, user: i64, path: Option<&str>, text: Option<&str>, base: i64, api: i32) -> Result<File, Error> {
        let at = self::path(path)?;
        let text = match text {
            Some(t) if !t.contains('\0') => t,
            _ => return Err(HostedRefused::rules("a file's text is text, with no NUL").into()),
        };
        if !(0..=hosted_bots::API).contains(&api) {
            return Err(HostedRefused::rules(format!("api is a bot API version, 0 to {}", hosted_bots::API)).into());
        }
        let bytes = text.len() as i32;
        if bytes > FILE_MOST {
            return Err(too_big(format!("a file is at most {FILE_MOST} bytes; this is {bytes}")).into());
        }
        accounts::tx(&self.db, |c| {
            lock_user(c, user)?;
            let now = version(c, user, &at)?;
            stale(&at, now, base)?;
            caps(c, user, &at, bytes, now == 0)?;
            let rows = c.query(
                &format!(
                    "INSERT INTO script_files (user_id, path, text, version, api) VALUES (?, ?, ?, nextval('script_file_versions'), ?) ON CONFLICT (user_id, path) DO UPDATE SET text = excluded.text, version = excluded.version, api = excluded.api, stuck = '', updated_at = now() RETURNING {FILE}"
                ),
                &[P::Long(user), P::str(&at), P::str(text), P::Int(api)],
            )?;
            Ok(file(&at, returned(&rows)?)?)
        })
    }

    /// Renames the user's file at `from`, at version `base`, to `to`, which no file of theirs has: the file at its new
    /// path, its new version.
    pub fn rename(&self, user: i64, from: Option<&str>, to: Option<&str>, base: i64) -> Result<File, Error> {
        let a = path(from)?;
        let b = path(to)?;
        if a == b {
            return Err(HostedRefused::rules("a rename to the path it has").into());
        }
        accounts::tx(&self.db, |c| {
            lock_user(c, user)?;
            stale(&a, version(c, user, &a)?, base)?;
            let there = version(c, user, &b)?;
            if there != 0 {
                return Err(HostedRefused::new(
                    409,
                    hosted_refused::STALE,
                    format!("a file of yours is at {b}"),
                    vec![("path".to_string(), Value::from(&b)), ("version".to_string(), Value::Long(there))],
                )
                .into());
            }
            let rows = c.query(
                &format!(
                    "UPDATE script_files SET path = ?, version = nextval('script_file_versions'), updated_at = now() WHERE user_id = ? AND path = ? RETURNING {FILE}"
                ),
                &[P::str(&b), P::Long(user), P::str(&a)],
            )?;
            Ok(file(&b, returned(&rows)?)?)
        })
    }

    /// Deletes the user's file at `path`, at version `base`.
    pub fn delete(&self, user: i64, path: Option<&str>, base: i64) -> Result<(), Error> {
        let at = self::path(path)?;
        accounts::tx(&self.db, |c| {
            lock_user(c, user)?;
            stale(&at, version(c, user, &at)?, base)?;
            c.update("DELETE FROM script_files WHERE user_id = ? AND path = ?", &[P::Long(user), P::str(&at)])?;
            Ok(())
        })
    }
}

/// `all(Connection, long)`: [`ScriptFiles::all`] inside `c`'s transaction.
pub(crate) fn all_in(c: &mut Conn, user: i64) -> Result<Vec<(String, Text)>, SqlError> {
    let mut out: Vec<(String, Text)> = Vec::new();
    for r in c.query(
        &format!("SELECT {TEXT} FROM script_files WHERE user_id = ? ORDER BY path COLLATE \"C\""),
        &[P::Long(user)],
    )? {
        out.push((get::string(&r, 1)?, text(&r)?));
    }
    Ok(out)
}

/// The one row a `RETURNING` gives, as `r.next()` takes it.
fn returned(rows: &[Row]) -> Result<&Row, SqlError> {
    rows.first().ok_or_else(|| {
        SqlError::new(Some("24000"), "ResultSet not positioned properly, perhaps you need to call next.")
    })
}

fn lock_user(c: &mut Conn, user: i64) -> Result<(), Error> {
    if c.query("SELECT 1 FROM users WHERE id = ? FOR UPDATE", &[P::Long(user)])?.is_empty() {
        return Err(HostedRefused::not_found("no such user").into());
    }
    Ok(())
}

/// The version of the user's file at `path`, 0 for none.
fn version(c: &mut Conn, user: i64, path: &str) -> Result<i64, SqlError> {
    let rows =
        c.query("SELECT version FROM script_files WHERE user_id = ? AND path = ?", &[P::Long(user), P::str(path)])?;
    match rows.first() {
        Some(r) => get::long(r, 1),
        None => Ok(0),
    }
}

fn stale(path: &str, now: i64, base: i64) -> Result<(), Error> {
    if now != base {
        let message = if now == 0 {
            format!("no file of yours is at {path}")
        } else {
            format!("{path} changed since: it is at version {now}")
        };
        return Err(HostedRefused::new(
            409,
            hosted_refused::STALE,
            message,
            vec![("path".to_string(), Value::from(path)), ("version".to_string(), Value::Long(now))],
        )
        .into());
    }
    Ok(())
}

/// The user's files with `path`'s `bytes`, a new file when `adds`, held to the user's caps.
fn caps(c: &mut Conn, user: i64, path: &str, bytes: i32, adds: bool) -> Result<(), Error> {
    let rows = c.query(
        "SELECT coalesce(sum(bytes), 0), count(*) FROM script_files WHERE user_id = ? AND path <> ?",
        &[P::Long(user), P::str(path)],
    )?;
    let r = returned(&rows)?;
    let total = get::long(r, 1)? + i64::from(bytes);
    if total > i64::from(USER_MOST) {
        return Err(
            too_big(format!("your files are at most {USER_MOST} bytes together; these would be {total}")).into()
        );
    }
    if adds && get::long(r, 2)? + 1 > i64::from(USER_FILES) {
        return Err(too_big(format!("you have at most {USER_FILES} files")).into());
    }
    Ok(())
}

fn too_big(message: String) -> HostedRefused {
    HostedRefused::new(
        413,
        hosted_refused::TOO_BIG,
        message,
        vec![
            ("fileMost".to_string(), Value::from(FILE_MOST)),
            ("userMost".to_string(), Value::from(USER_MOST)),
            ("userFiles".to_string(), Value::from(USER_FILES)),
        ],
    )
}
