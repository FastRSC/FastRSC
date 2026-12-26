//! `fastrsc.backbone.admin.HostedBots`: a user's hosted bots as their owner wants them (docs/hosted-engine.md §12.2):
//! a character of theirs assigned a script compiled from their files, on a world of its realm, running or stopped. A
//! start takes the user's row first and holds them to their online limit in the bot's realm by the login's own count
//! (`online_accounts`, V37): their other characters logged in there however they logged in (a client, the launcher's
//! link, a hosted seat), and their other characters' bots wanted running there, which will log in; the world's login
//! holds the limit again as the bot logs in. The realm's JVMs read the rows (`HostedDesired`) and say what became of
//! each. A bot's program is of the bot API version it was compiled for: one of another than [`API`] is not run. The
//! website compiles a bot again as its script changes, a deploy's or its owner's (docs/hosted-engine.md §12.4): a new
//! program, or why its owner's latest version does not compile, written only on the row as it was read; a bot of an
//! earlier API from its own sources migrated, their texts before the last migration kept, or stopped, faulted with why.
//! A deliberate deviation (design §2, D-hosted-engine).
//!
//! [`API`], [`Bot`], its row and the statics on a connection of the caller's ([`list`], [`running`]) are the
//! backbone's (`fastrsc_backbone::hosted_bots`), which a realm's JVM reads them through too.

use std::time::Duration;

use fastrsc_backbone::database::Database;
pub use fastrsc_backbone::hosted_bots::{API, Bot, list, running};
use fastrsc_backbone::hosted_bots::{SELECT, bot, text};
use fastrsc_backbone::sql::{Conn, P, SqlError, get};
use fastrsc_server::fault::Fault;
use tokio_postgres::Row;

use crate::accounts::{self, Error};
use crate::hosted_refused::{self, HostedRefused};
use crate::json::Value;

/// `HostedBots.Compiled`: a script compiled for [`API`]: its IR, the IR's SHA-256, what its bot cares about, the
/// version of each file it read, and the texts it read, by path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compiled {
    ir: String,
    sha256: Vec<u8>,
    interests: i32,
    files: Vec<(String, i64)>,
    sources: Vec<(String, String)>,
}

impl Compiled {
    /// Refused (`IllegalArgumentException`) for a SHA-256 of other than 32 bytes.
    pub fn new(
        ir: String,
        sha256: Vec<u8>,
        interests: i32,
        files: Vec<(String, i64)>,
        sources: Vec<(String, String)>,
    ) -> Result<Compiled, Error> {
        if sha256.len() != 32 {
            return Err(Fault::illegal_argument(format!("a SHA-256 of {} bytes", sha256.len())).into());
        }
        Ok(Compiled { ir, sha256, interests, files, sources })
    }

    pub fn ir(&self) -> &str {
        &self.ir
    }

    pub fn sha256(&self) -> &[u8] {
        &self.sha256
    }

    pub fn interests(&self) -> i32 {
        self.interests
    }

    pub fn files(&self) -> &[(String, i64)] {
        &self.files
    }

    pub fn sources(&self) -> &[(String, String)] {
        &self.sources
    }
}

/// `HostedBots.Behind`: a bot whose program is of an earlier bot API than [`API`]: its character, entry, sources and
/// version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Behind {
    pub character: i64,
    pub entry: String,
    pub sources: Vec<(String, String)>,
    pub api: i32,
}

impl Behind {
    fn of(a: &Assigned) -> Behind {
        Behind { character: a.character, entry: a.entry.clone(), sources: a.sources.clone(), api: a.api }
    }
}

/// `HostedBots.Assigned`: a bot's script as it was assigned: its character, entry, the versions of the files it was
/// compiled from and their texts, by path, its program's bot API version and SHA-256 (hex), and the newest version of
/// its owner's files when their latest version of the script was last found not to compile, 0 for none since it was
/// compiled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assigned {
    pub character: i64,
    pub entry: String,
    pub files: Vec<(String, i64)>,
    pub sources: Vec<(String, String)>,
    pub api: i32,
    pub program: String,
    pub tried: i64,
}

impl Assigned {
    /// As a bot of an earlier bot API, for [`HostedBots::migrated`] and [`HostedBots::stuck`].
    pub fn behind(&self) -> Behind {
        Behind::of(self)
    }
}

/// `HostedBots.AS_READ`: the row of bot `was` as it was read: its script not assigned again since.
const AS_READ: &str = " WHERE character_id = ? AND entry = ? AND api = ? AND ir_sha256 = decode(?, 'hex') AND files = jsonb_object(?::text[], ?::text[])";

fn set_as_read(params: &mut Vec<P>, was: &Assigned) {
    params.push(P::Long(was.character));
    params.push(P::str(&was.entry));
    params.push(P::Int(was.api));
    params.push(P::str(&was.program));
    set_files(params, &was.files);
}

fn set_files(params: &mut Vec<P>, files: &[(String, i64)]) {
    params.push(P::Texts(files.iter().map(|(f, _)| f.clone()).collect()));
    params.push(P::Texts(files.iter().map(|(_, v)| v.to_string()).collect()));
}

/// `HostedBots.Store`: a store of a user's kept memory in a realm, as its row holds it (docs/hosted-engine.md §10.1):
/// `user` their `bot.userMemory`, `world` their `bot.worldMemory` on `world`, `bot` the `bot.memory` of `character`;
/// its bytes as kept, 0 for none, and when it was last written, none for never.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Store {
    pub kind: String,
    pub world: Option<i32>,
    pub character: Option<String>,
    pub bytes: i64,
    pub saved_ms: Option<i64>,
}

pub struct HostedBots {
    db: Database,
    /// The deployment's session expiry: a world whose heartbeat is older holds no live session.
    expiry: Duration,
}

fn no_bot(realm: &str, character: &str) -> Error {
    HostedRefused::not_found(format!("no bot of yours is {character} in {realm}")).into()
}

impl HostedBots {
    pub(crate) fn new(db: Database, expiry: Duration) -> HostedBots {
        HostedBots { db, expiry }
    }

    /// How many of the user's bots are wanted running; [`NOT_FOUND`](hosted_refused::NOT_FOUND) for no such user.
    pub fn running(&self, user: i64) -> Result<i64, Error> {
        accounts::snapshot(&self.db, |c| {
            let rows = c.query(
                "SELECT (SELECT count(*) FROM hosted_bots h WHERE h.user_id = u.id AND h.desired = 'running') FROM users u WHERE u.id = ?",
                &[P::Long(user)],
            )?;
            let Some(r) = rows.first() else {
                return Err(HostedRefused::not_found("no such user").into());
            };
            Ok(get::long(r, 1)?)
        })
    }

    /// The user's bots, by realm and name.
    pub fn list(&self, user: i64) -> Result<Vec<Bot>, Error> {
        accounts::snapshot(&self.db, |c| {
            let mut out = Vec::new();
            for r in
                c.query(&format!("{SELECT} WHERE h.user_id = ? ORDER BY r.name, lower(a.username)"), &[P::Long(user)])?
            {
                out.push(bot(&r)?);
            }
            Ok(out)
        })
    }

    /// The user's bot of character `character` of realm `realm`; [`NOT_FOUND`](hosted_refused::NOT_FOUND) for none.
    pub fn get(&self, user: i64, realm: &str, character: &str) -> Result<Bot, Error> {
        let b = accounts::snapshot(&self.db, |c| Ok(find(c, user, realm, character)?))?;
        b.ok_or_else(|| no_bot(realm, character))
    }

    /// Assigns `compiled`, from the user's file `entry`, to their character `character` of realm `realm`, to run on
    /// world `world` of that realm: a new bot stopped, or the bot's new program, which a bot running runs from its next
    /// tick (a new generation). `address` is the user's, as the website recorded the request, which the bot's seat logs
    /// in from.
    #[allow(clippy::too_many_arguments)]
    pub fn assign(
        &self,
        user: i64,
        realm: &str,
        character: &str,
        world: i32,
        entry: &str,
        compiled: &Compiled,
        address: &str,
    ) -> Result<Option<Bot>, Error> {
        accounts::tx(&self.db, |c| {
            lock_user(c, user)?;
            let ch = assignable(c, user, realm, character, world)?;
            let paths: Vec<String> = compiled.files.iter().map(|(f, _)| f.clone()).collect();
            let versions: Vec<String> = compiled.files.iter().map(|(_, v)| v.to_string()).collect();
            let mut params = vec![
                P::Long(ch[0]),
                P::Long(user),
                P::Short(ch[1] as i16),
                P::Int(world),
                P::str(entry),
                P::Texts(paths),
                P::Texts(versions),
                P::str(&compiled.ir),
                P::Bytes(Some(compiled.sha256.clone())),
                P::Int(compiled.interests),
            ];
            set_sources(&mut params, &compiled.sources);
            params.push(P::Int(API));
            params.push(P::str(address));
            c.update(
                "INSERT INTO hosted_bots (character_id, user_id, realm, world, entry, files, ir, ir_sha256, interests, sources, api, address) VALUES (?, ?, ?, ?, ?, jsonb_object(?::text[], ?::text[]), ?, ?, ?, jsonb_object(?::text[], ?::text[]), ?, ?) ON CONFLICT (character_id) DO UPDATE SET address = excluded.address, world = excluded.world, entry = excluded.entry, files = excluded.files, ir = excluded.ir, ir_sha256 = excluded.ir_sha256, interests = excluded.interests, sources = excluded.sources, api = excluded.api, original_sources = NULL, original_api = NULL, update_error = '', update_version = 0, updated_at = now(), generation = hosted_bots.generation + CASE WHEN hosted_bots.ir_sha256 = excluded.ir_sha256 AND hosted_bots.world = excluded.world THEN 0 ELSE 1 END",
                &params,
            )?;
            Ok(find(c, user, realm, character)?)
        })
    }

    /// The users with a bot to bring up to date at the website's start, by id: one of an earlier bot API than [`API`],
    /// one of an example (`examples/…`), whose text a build ships, and one compiled from a version of a file of theirs
    /// they no longer have.
    pub fn stale(&self) -> Result<Vec<i64>, Error> {
        accounts::snapshot(&self.db, |c| {
            let mut out = Vec::new();
            for r in c.query(
                "SELECT DISTINCT h.user_id FROM hosted_bots h WHERE h.api < ? OR h.entry LIKE 'examples/%' OR EXISTS (SELECT 1 FROM jsonb_each_text(h.files) f LEFT JOIN script_files s ON s.user_id = h.user_id AND s.path = f.key WHERE f.key NOT LIKE 'examples/%' AND s.version IS DISTINCT FROM f.value::bigint) ORDER BY h.user_id",
                &[P::Int(API)],
            )? {
                out.push(get::long(&r, 1)?);
            }
            Ok(out)
        })
    }

    /// The user's bots' scripts as they were assigned, by character.
    pub fn assigned(&self, user: i64) -> Result<Vec<Assigned>, Error> {
        accounts::snapshot(&self.db, |c| {
            let mut out = Vec::new();
            for r in c.query(
                "SELECT character_id, entry, ARRAY(SELECT f.key FROM jsonb_each_text(files) f ORDER BY f.key COLLATE \"C\"), ARRAY(SELECT f.value::bigint FROM jsonb_each_text(files) f ORDER BY f.key COLLATE \"C\"), ARRAY(SELECT s.key FROM jsonb_each_text(sources) s ORDER BY s.key COLLATE \"C\"), ARRAY(SELECT s.value FROM jsonb_each_text(sources) s ORDER BY s.key COLLATE \"C\"), api, encode(ir_sha256, 'hex'), update_version FROM hosted_bots WHERE user_id = ? ORDER BY character_id",
                &[P::Long(user)],
            )? {
                let paths = get::strings(&r, 3)?;
                let versions = get::longs(&r, 4)?;
                let files = paths.into_iter().zip(versions).map(|(p, v)| Ok((text(p)?, v))).collect::<Result<_, SqlError>>()?;
                let paths = get::strings(&r, 5)?;
                let texts = get::strings(&r, 6)?;
                let sources = paths.into_iter().zip(texts).map(|(p, t)| Ok((text(p)?, text(t)?))).collect::<Result<_, SqlError>>()?;
                out.push(Assigned {
                    character: get::long(&r, 1)?,
                    entry: get::string(&r, 2)?,
                    files,
                    sources,
                    api: get::int(&r, 7)?,
                    program: get::string(&r, 8)?,
                    tried: get::long(&r, 9)?,
                });
            }
            Ok(out)
        })
    }

    /// Bot `was` given `compiled`, its script compiled again from its files as they are now: a bot running runs it from
    /// its next tick (a new generation, where the IR changed), as an assign's. Nothing where the bot was assigned again
    /// since `was` was read.
    pub fn updated(&self, was: &Assigned, compiled: &Compiled) -> Result<(), Error> {
        accounts::tx(&self.db, |c| {
            let mut params = Vec::new();
            set_files(&mut params, &compiled.files);
            set_sources(&mut params, &compiled.sources);
            params.push(P::Int(API));
            params.push(P::str(&compiled.ir));
            params.push(P::Bytes(Some(compiled.sha256.clone())));
            params.push(P::Bytes(Some(compiled.sha256.clone())));
            params.push(P::Int(compiled.interests));
            set_as_read(&mut params, was);
            c.update(
                &format!("UPDATE hosted_bots SET files = jsonb_object(?::text[], ?::text[]), sources = jsonb_object(?::text[], ?::text[]), api = ?, ir = ?, generation = generation + CASE WHEN ir_sha256 = ? THEN 0 ELSE 1 END, ir_sha256 = ?, interests = ?, original_sources = NULL, original_api = NULL, update_error = '', update_version = 0, updated_at = now(){AS_READ}"),
                &params,
            )?;
            Ok(())
        })
    }

    /// Bot `was` left on the program it has, its owner's latest version of its script not compiling for `why`, tried
    /// with their files' newest version `tried`. Nothing where the bot was assigned again since `was` was read.
    pub fn not_updated(&self, was: &Assigned, why: &str, tried: i64) -> Result<(), Error> {
        accounts::tx(&self.db, |c| {
            let mut params = vec![P::str(why), P::Long(tried)];
            set_as_read(&mut params, was);
            c.update(&format!("UPDATE hosted_bots SET update_error = ?, update_version = ?{AS_READ}"), &params)?;
            Ok(())
        })
    }

    /// Bot `was`'s program compiled again for [`API`] from its sources migrated, `compiled`: a bot running runs it from
    /// its next tick (a new generation, where the IR changed). Its sources before this migration are kept. Nothing where
    /// the bot was assigned again since `was` was read.
    pub fn migrated(&self, was: &Behind, compiled: &Compiled) -> Result<(), Error> {
        accounts::tx(&self.db, |c| {
            let mut params = Vec::new();
            set_sources(&mut params, &compiled.sources);
            params.push(P::Int(API));
            params.push(P::str(&compiled.ir));
            params.push(P::Bytes(Some(compiled.sha256.clone())));
            params.push(P::Bytes(Some(compiled.sha256.clone())));
            params.push(P::Int(compiled.interests));
            params.push(P::Long(was.character));
            params.push(P::Int(was.api));
            c.update(
                "UPDATE hosted_bots SET original_sources = sources, original_api = api, sources = jsonb_object(?::text[], ?::text[]), api = ?, ir = ?, generation = generation + CASE WHEN ir_sha256 = ? THEN 0 ELSE 1 END, ir_sha256 = ?, interests = ?, updated_at = now() WHERE character_id = ? AND api = ?",
                &params,
            )?;
            Ok(())
        })
    }

    /// Bot `was` left of its bot API, its sources not migrated or not compiled for `why`: wanted running no more,
    /// faulted with why, as its owner sees it. Nothing where the bot was assigned again since `was` was read.
    pub fn stuck(&self, was: &Behind, why: &str) -> Result<(), Error> {
        accounts::tx(&self.db, |c| {
            c.update(
                "UPDATE hosted_bots SET desired = 'stopped', state = 'faulted', reason = ?, state_at = CASE WHEN state = 'faulted' AND reason = ? THEN state_at ELSE now() END, updated_at = now() WHERE character_id = ? AND api = ?",
                &[P::str(why), P::str(why), P::Long(was.character), P::Int(was.api)],
            )?;
            Ok(())
        })
    }

    /// Whether the user's character `character` of realm `realm` may be assigned a script on world `world`: refused as
    /// [`NOT_FOUND`](hosted_refused::NOT_FOUND) for no such character of theirs and
    /// [`RULES`](hosted_refused::RULES) for a world not of its realm, before a compile is spent on it.
    pub fn check(&self, user: i64, realm: &str, character: &str, world: i32) -> Result<(), Error> {
        accounts::snapshot(&self.db, |c| assignable(c, user, realm, character, world))?;
        Ok(())
    }

    /// Starts the user's bot of `character`: wanted running from now on, a new generation, its state `starting`.
    /// Refused as [`ONLINE_LIMIT`](hosted_refused::ONLINE_LIMIT) where the user has as many other characters in the
    /// realm as their online limit, counted as the world's login counts them (`online_admits`), their other bots wanted
    /// running there with them; a character logged in already is let attach, so it counts nothing more. A staff
    /// member's rank is held to no online limit, as the world's login holds it to none. `address` is the user's, as the
    /// website recorded the request, which the bot's seat logs in from.
    pub fn start(&self, user: i64, realm: &str, character: &str, address: &str) -> Result<Option<Bot>, Error> {
        accounts::tx(&self.db, |c| {
            let limits = lock_user(c, user)?;
            let Some(b) = find(c, user, realm, character)? else {
                return Err(no_bot(realm, character));
            };
            if b.running {
                return Ok(Some(b));
            }
            let ch = character_of(c, user, realm, character)?.ok_or_else(null_pointer)?;
            if limits[0] >= 8 {
                let others = self.others(c, user, ch[0], ch[1])?;
                if others >= i64::from(limits[1]) {
                    return Err(HostedRefused::new(
                        409,
                        hosted_refused::ONLINE_LIMIT,
                        format!(
                            "you have at most {} characters online in {realm} at once, your running bots counted",
                            limits[1]
                        ),
                        vec![
                            ("onlineLimit".to_string(), Value::from(limits[1])),
                            ("online".to_string(), Value::Long(others)),
                        ],
                    )
                    .into());
                }
            }
            c.update(
                "UPDATE hosted_bots SET desired = 'running', generation = generation + 1, state = 'starting', reason = '', state_at = now(), updated_at = now(), address = ? WHERE character_id = ?",
                &[P::str(address), P::Long(ch[0])],
            )?;
            Ok(find(c, user, realm, character)?)
        })
    }

    /// Stops the user's bot of `character`: wanted running no more; it logs out by the normal rules.
    pub fn stop(&self, user: i64, realm: &str, character: &str) -> Result<Option<Bot>, Error> {
        accounts::tx(&self.db, |c| {
            let ch = character_of(c, user, realm, character)?;
            let ch = match ch {
                Some(ch) if find(c, user, realm, character)?.is_some() => ch,
                _ => return Err(no_bot(realm, character)),
            };
            c.update(
                "UPDATE hosted_bots SET desired = 'stopped', updated_at = now(), state = CASE WHEN state = 'starting' THEN 'stopped' ELSE state END, state_at = CASE WHEN state = 'starting' THEN now() ELSE state_at END WHERE character_id = ? AND desired = 'running'",
                &[P::Long(ch[0])],
            )?;
            Ok(find(c, user, realm, character)?)
        })
    }

    /// The user's bot of `character` gone, stopped first where it runs.
    pub fn remove(&self, user: i64, realm: &str, character: &str) -> Result<(), Error> {
        accounts::tx(&self.db, |c| {
            let ch = character_of(c, user, realm, character)?;
            let mut n = 0;
            if let Some(ch) = ch {
                n = c.update(
                    "DELETE FROM hosted_bots WHERE character_id = ? AND user_id = ?",
                    &[P::Long(ch[0]), P::Long(user)],
                )?;
            }
            if n == 0 {
                return Err(no_bot(realm, character));
            }
            Ok(())
        })
    }

    /// The user's stores in realm `realm`: their `bot.userMemory`, a `bot.worldMemory` for each world of the realm they
    /// have one or a bot on, and a `bot.memory` for each character there with one or a bot, by world and name.
    /// [`NOT_FOUND`](hosted_refused::NOT_FOUND) for no such realm.
    pub fn memory(&self, user: i64, realm: &str) -> Result<Vec<Store>, Error> {
        accounts::snapshot(&self.db, |c| {
            let r = realm_id(c, realm)?;
            let mut out = Vec::new();
            let rows = c.query(
                "SELECT octet_length(memory), (extract(epoch FROM saved_at) * 1000)::bigint FROM hosted_user_memory WHERE user_id = ?",
                &[P::Long(user)],
            )?;
            out.push(match rows.first() {
                Some(rs) => Store {
                    kind: "user".to_string(),
                    world: None,
                    character: None,
                    bytes: get::long(rs, 1)?,
                    saved_ms: Some(get::long(rs, 2)?),
                },
                None => Store { kind: "user".to_string(), world: None, character: None, bytes: 0, saved_ms: None },
            });
            for rs in c.query(
                "SELECT w.number, coalesce(octet_length(m.base) + octet_length(m.log), 0), (extract(epoch FROM m.saved_at) * 1000)::bigint FROM worlds w LEFT JOIN hosted_world_memory m ON m.user_id = ? AND m.world = w.number WHERE w.realm = ? AND (m.user_id IS NOT NULL OR EXISTS (SELECT 1 FROM hosted_bots h WHERE h.user_id = ? AND h.world = w.number)) ORDER BY w.number",
                &[P::Long(user), P::Long(r), P::Long(user)],
            )? {
                let at = get::long(&rs, 3)?;
                let world = get::int(&rs, 1)?;
                let bytes = get::long(&rs, 2)?;
                // `wasNull` follows the read of the size, the last column read, which coalesce keeps from null: the
                // time read, 0 for none.
                let saved_ms = if get::is_null(&rs, 2)? { None } else { Some(at) };
                out.push(Store { kind: "world".to_string(), world: Some(world), character: None, bytes, saved_ms });
            }
            for rs in c.query(
                "SELECT a.username, coalesce(octet_length(m.base) + octet_length(m.log), 0), (extract(epoch FROM m.saved_at) * 1000)::bigint FROM characters ch JOIN accounts a ON a.id = ch.account_id LEFT JOIN hosted_memory m ON m.character_id = ch.id WHERE a.user_id = ? AND ch.realm = ? AND (m.character_id IS NOT NULL OR EXISTS (SELECT 1 FROM hosted_bots h WHERE h.character_id = ch.id)) ORDER BY lower(a.username)",
                &[P::Long(user), P::Long(r)],
            )? {
                let at = get::long(&rs, 3)?;
                let character = get::string(&rs, 1)?;
                let bytes = get::long(&rs, 2)?;
                // As above: the size's `wasNull`.
                let saved_ms = if get::is_null(&rs, 2)? { None } else { Some(at) };
                out.push(Store { kind: "bot".to_string(), world: None, character: Some(character), bytes, saved_ms });
            }
            Ok(out)
        })
    }

    /// The user's character `character` of realm `realm`: its id; [`NOT_FOUND`](hosted_refused::NOT_FOUND) for none
    /// of theirs.
    pub fn character_id(&self, user: i64, realm: &str, character: &str) -> Result<i64, Error> {
        let ch = accounts::snapshot(&self.db, |c| Ok(character_of(c, user, realm, character)?))?;
        match ch {
            Some(ch) => Ok(ch[0]),
            None => Err(HostedRefused::not_found(format!("no character of yours is {character} in {realm}")).into()),
        }
    }

    /// Whether world `world` is of realm `realm`; [`NOT_FOUND`](hosted_refused::NOT_FOUND) for no such realm.
    pub fn world_of(&self, realm: &str, world: i32) -> Result<bool, Error> {
        accounts::snapshot(&self.db, |c| {
            let r = realm_id(c, realm)?;
            Ok(!c
                .query("SELECT 1 FROM worlds WHERE number = ? AND realm = ?", &[P::Int(world), P::Long(r)])?
                .is_empty())
        })
    }

    /// The user's characters in realm `realm` but `character` the online limit counts: those logged in, as a login's
    /// claim counts them (`online_accounts`), and those whose bots are wanted running, each once.
    fn others(&self, c: &mut Conn, user: i64, character: i64, realm: i64) -> Result<i64, SqlError> {
        let rows = c.query(
            "SELECT count(*) FROM (SELECT o FROM online_accounts(?, ?, ?) o UNION SELECT ch.account_id FROM hosted_bots h JOIN characters ch ON ch.id = h.character_id WHERE h.user_id = ? AND h.realm = ? AND h.desired = 'running') n(account) WHERE n.account <> (SELECT account_id FROM characters WHERE id = ?)",
            &[
                P::Long(user),
                P::Short(realm as i16),
                P::Double(self.expiry.as_millis() as i64 as f64 / 1000.0),
                P::Long(user),
                P::Short(realm as i16),
                P::Long(character),
            ],
        )?;
        get::long(returned(&rows)?, 1)
    }
}

/// The `NullPointerException` of a character gone between two reads of one transaction.
fn null_pointer() -> Error {
    Fault::null_pointer().into()
}

/// The one row an aggregate gives, as `r.next()` takes it.
fn returned(rows: &[Row]) -> Result<&Row, SqlError> {
    rows.first().ok_or_else(|| {
        SqlError::new(Some("24000"), "ResultSet not positioned properly, perhaps you need to call next.")
    })
}

fn find(c: &mut Conn, user: i64, realm: &str, character: &str) -> Result<Option<Bot>, SqlError> {
    let rows = c.query(
        &format!("{SELECT} WHERE h.user_id = ? AND r.name = ? AND lower(a.username) = lower(?)"),
        &[P::Long(user), P::str(realm), P::str(character)],
    )?;
    match rows.first() {
        Some(r) => Ok(Some(bot(r)?)),
        None => Ok(None),
    }
}

/// `character`: the user's character `character` of realm `realm`: its id, and its realm's; none for none of theirs.
fn character_of(c: &mut Conn, user: i64, realm: &str, character: &str) -> Result<Option<[i64; 2]>, SqlError> {
    let rows = c.query(
        "SELECT ch.id, ch.realm FROM characters ch JOIN accounts a ON a.id = ch.account_id JOIN realms r ON r.id = ch.realm WHERE a.user_id = ? AND r.name = ? AND lower(a.username) = lower(?)",
        &[P::Long(user), P::str(realm), P::str(character)],
    )?;
    match rows.first() {
        Some(r) => Ok(Some([get::long(r, 1)?, get::long(r, 2)?])),
        None => Ok(None),
    }
}

fn set_sources(params: &mut Vec<P>, sources: &[(String, String)]) {
    params.push(P::Texts(sources.iter().map(|(p, _)| p.clone()).collect()));
    params.push(P::Texts(sources.iter().map(|(_, t)| t.clone()).collect()));
}

fn assignable(c: &mut Conn, user: i64, realm: &str, character: &str, world: i32) -> Result<[i64; 2], Error> {
    let Some(ch) = character_of(c, user, realm, character)? else {
        return Err(HostedRefused::not_found(format!("no character of yours is {character} in {realm}")).into());
    };
    if c.query("SELECT 1 FROM worlds WHERE number = ? AND realm = ?", &[P::Int(world), P::Long(ch[1])])?.is_empty() {
        return Err(HostedRefused::rules(format!("no world {world} in {realm}")).into());
    }
    Ok(ch)
}

fn realm_id(c: &mut Conn, realm: &str) -> Result<i64, Error> {
    let rows = c.query("SELECT id FROM realms WHERE name = ?", &[P::str(realm)])?;
    match rows.first() {
        Some(rs) => Ok(get::long(rs, 1)?),
        None => Err(HostedRefused::not_found(format!("no realm {realm}")).into()),
    }
}

/// The user's row taken: their rank and online limit.
fn lock_user(c: &mut Conn, user: i64) -> Result<[i32; 2], Error> {
    let rows = c.query(
        "SELECT u.rank, coalesce(u.online_limit, (SELECT s.default_online_limit FROM signup_policy s), 300) FROM users u WHERE u.id = ? FOR UPDATE OF u",
        &[P::Long(user)],
    )?;
    match rows.first() {
        Some(r) => Ok([get::int(r, 1)?, get::int(r, 2)?]),
        None => Err(HostedRefused::not_found("no such user").into()),
    }
}
