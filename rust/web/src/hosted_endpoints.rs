//! `HostedEndpoints`: the signed-in user's bot script files and hosted bots (docs/hosted-engine.md §12): the files the
//! lab syncs (`ScriptFiles`, each change naming the version it was made on), under `/api/me/scripts` with the website's
//! session and under `/api/launcher/scripts` with a launcher's or runner's session token, which the self-hosted bot
//! engine syncs its scripts folder through (docs/self-hosted-bots.md §6.2) while `site.launcher` is on; and their
//! characters' bots
//! (`HostedBots`), each assigned a script the website compiles from their files ([`BotCompiler`]) and started or
//! stopped, and compiled again as the files change ([`HostedUpdates`]). A user's writes of files are held to
//! [`FILE_WRITES`] a minute and their assigns' compiles to [`COMPILES`], past which 429 `rate_limited`; nothing changes
//! under View as. A deliberate deviation (design §2, D-hosted-engine).

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use fastrsc_admin::accounts::{MapPolicy, MapSession, Refusal, Refused};
use fastrsc_admin::hosted_bots::{self, Bot, Compiled};
use fastrsc_admin::hosted_refused::{self, HostedRefused};
use fastrsc_admin::script_files;
use fastrsc_map::json::Value;
use sha2::{Digest, Sha256};

use crate::backend::Backend;
use crate::bot_compiler::BotCompiler;
use crate::hosted_migrations::HostedMigrations;
pub use crate::hosted_updates::EXAMPLES;
use crate::hosted_updates::{Examples, HostedUpdates};
use crate::http::{Entity, Failure, Reply, Request, Site, bind, date};
use crate::launcher_endpoints;
use crate::logger::Logger;
use crate::map::map_settings::MapSettings;
use crate::map::staff_auth::StaffAuth;
use crate::records;
use crate::site_endpoints::{self, json, not_view_as, ok};
use crate::site_settings::SiteSettings;
use crate::staff_errors::{self, Error};

/// A user's writes of their files a minute.
pub const FILE_WRITES: i32 = 240;
/// A user's compiles a minute.
pub const COMPILES: i32 = 12;

pub struct HostedEndpoints {
    backend: Arc<Backend>,
    auth: Arc<StaffAuth>,
    policy: MapPolicy,
    map: Arc<MapSettings>,
    compiler: Arc<BotCompiler>,
    migrations: Arc<HostedMigrations>,
    updates: Arc<HostedUpdates>,
    writes: PerUser,
    compiles: PerUser,
    /// `site.launcher`: the launcher's routes are served.
    launcher: bool,
    /// `StaffErrors`' log.
    errors_log: Logger,
}

/// Who a script files' route is asked by: the website's session, or a launcher's or runner's session token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    Website,
    Launcher,
}

impl HostedEndpoints {
    /// Starts the migrations of the files of an earlier bot API ([`HostedMigrations`]), `migrations_log` theirs, then
    /// the bots' updates as their files change ([`HostedUpdates`], `updates_log` theirs); the examples are those among
    /// the website's resources, `classpath` the directory holding them.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        site: &SiteSettings,
        backend: Arc<Backend>,
        auth: Arc<StaffAuth>,
        policy: MapPolicy,
        map: Arc<MapSettings>,
        classpath: &Path,
        migrations_log: Logger,
        updates_log: Logger,
        errors_log: Logger,
    ) -> HostedEndpoints {
        let compiler = Arc::new(BotCompiler::new(site.hosted.clone()));
        let updates = Arc::new(HostedUpdates::new(
            Arc::clone(&backend),
            Arc::clone(&compiler),
            Examples::of(classpath),
            updates_log,
        ));
        let migrations = Arc::new(HostedMigrations::new(
            Arc::clone(&backend),
            Arc::clone(&compiler),
            Arc::clone(&updates),
            migrations_log,
        ));
        let compiles = site.hosted.compiler.is_some();
        if compiles {
            updates.start();
        }
        migrations.start(compiles);
        HostedEndpoints {
            backend,
            auth,
            policy,
            map,
            compiler,
            migrations,
            updates,
            writes: PerUser::new(FILE_WRITES),
            compiles: PerUser::new(COMPILES),
            launcher: site.launcher.enabled,
            errors_log,
        }
    }

    pub fn migrations(&self) -> &Arc<HostedMigrations> {
        &self.migrations
    }

    pub fn updates(&self) -> &Arc<HostedUpdates> {
        &self.updates
    }

    /// The routes, in the class's order.
    pub fn routes(self: &Arc<Self>, site: &mut Site) -> Result<(), String> {
        for (root, by) in [("/api/me/scripts", By::Website), ("/api/launcher/scripts", By::Launcher)] {
            let me = Arc::clone(self);
            site.route(&["GET"], &[root], move |req, _| me.files(req, by))?;
            let me = Arc::clone(self);
            site.route(&["GET"], &[format!("{root}/file").as_str()], move |req, _| me.file(req, by))?;
            let me = Arc::clone(self);
            site.route(&["PUT"], &[format!("{root}/file").as_str()], move |req, _| me.write(req, by))?;
            let me = Arc::clone(self);
            site.route(&["POST"], &[format!("{root}/rename").as_str()], move |req, _| me.rename(req, by))?;
            let me = Arc::clone(self);
            site.route(&["POST"], &[format!("{root}/delete").as_str()], move |req, _| me.delete(req, by))?;
        }
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/me/hosted"], move |req, _| me.bots(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/me/hosted/{realm}/{name}"], move |req, _| me.bot(req))?;
        let me = Arc::clone(self);
        site.route(&["PUT"], &["/api/me/hosted/{realm}/{name}"], move |req, _| me.assign(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/me/hosted/{realm}/{name}/start"], move |req, _| me.start(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/me/hosted/{realm}/{name}/stop"], move |req, _| me.stop(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/me/hosted/{realm}/{name}/remove"], move |req, _| me.remove(req))
    }

    fn fail(&self, e: Error) -> Failure {
        staff_errors::answer(&e, date::now_ms(), &self.errors_log)
    }

    /// The user's files: `{"files": [{"path", "version", "bytes", "updatedMs", "api", "stuck"}], "bytes",
    /// "fileMost", "userMost", "userFiles"}`, the bytes theirs together and the caps; each file's bot API version, and
    /// why the last migration left it there.
    fn files(&self, request: &mut Request, by: By) -> Result<Reply, Failure> {
        (|| {
            let user = self.reader(request, by)?;
            let files = self.backend.call(|op| op.accounts().scripts().list(user))?;
            let bytes: i64 = files.iter().map(|f| i64::from(f.bytes)).sum();
            Ok(ok(Value::object(vec![
                ("files", Value::Array(files.iter().map(records::script_file).collect())),
                ("bytes", Value::Int(bytes)),
                ("fileMost", Value::Int(script_files::FILE_MOST.into())),
                ("userMost", Value::Int(script_files::USER_MOST.into())),
                ("userFiles", Value::Int(script_files::USER_FILES.into())),
            ])))
        })()
        .map_err(|e| self.fail(e))
    }

    /// One of the user's files whole: `{"path", "version", "text", "api", "stuck", "original", "originalApi"}`, its
    /// version its ETag too, and its text before its last migration, if one changed it; 404 for none.
    fn file(&self, request: &mut Request, by: By) -> Result<Reply, Failure> {
        let path = bind::required(request, "path")?;
        (|| {
            let user = self.reader(request, by)?;
            let t = self.backend.call(|op| op.accounts().scripts().read(user, Some(&path)))?;
            Ok(Reply::Entity(
                Entity::new(200)
                    .header("Cache-Control", "no-store")
                    .header("ETag", &format!("\"{}\"", t.version))
                    .body(json(records::script_text(&t))),
            ))
        })()
        .map_err(|e| self.fail(e))
    }

    /// A file written: `{"path", "text", "base", "api"}`, `base` the version it was made on, 0 for a new file, and
    /// `api` the bot API version it is written for, the current one unless given; answers the file as
    /// `/api/me/scripts` lists it, its new version. 409 `stale` with the `version` it has for a base it no longer has;
    /// 413 `too_big` past a cap. Each change of a file brings the user's bots compiled from it up to date after the
    /// answer ([`HostedUpdates::saved`]).
    fn write(&self, request: &mut Request, by: By) -> Result<Reply, Failure> {
        let raw = bind::json_body(request)?;
        let p = bind::required_record(raw.as_ref())?;
        let (path, text, base, api) = (p.string("path")?, p.string("text")?, p.long("base")?, p.int("api")?);
        (|| {
            let user = self.writer_of(request, by)?;
            self.writes.take(user)?;
            let api = api.unwrap_or(hosted_bots::API);
            let base = base_of(base)?;
            let f = self
                .backend
                .call(|op| op.accounts().scripts().write(user, path.as_deref(), text.as_deref(), base, api))?;
            self.updates.saved(user);
            Ok(ok(records::script_file(&f)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// A file renamed: `{"from", "to", "base"}`; answers it at its new path, its new version. 409 `stale` as a
    /// write's.
    fn rename(&self, request: &mut Request, by: By) -> Result<Reply, Failure> {
        let raw = bind::json_body(request)?;
        let p = bind::required_record(raw.as_ref())?;
        let (from, to, base) = (p.string("from")?, p.string("to")?, p.long("base")?);
        (|| {
            let user = self.writer_of(request, by)?;
            self.writes.take(user)?;
            let base = base_of(base)?;
            let f =
                self.backend.call(|op| op.accounts().scripts().rename(user, from.as_deref(), to.as_deref(), base))?;
            self.updates.saved(user);
            Ok(ok(records::script_file(&f)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// A file deleted: `{"path", "base"}`; 409 `stale` as a write's.
    fn delete(&self, request: &mut Request, by: By) -> Result<Reply, Failure> {
        let raw = bind::json_body(request)?;
        let p = bind::required_record(raw.as_ref())?;
        let (path, base) = (p.string("path")?, p.long("base")?);
        (|| {
            let user = self.writer_of(request, by)?;
            self.writes.take(user)?;
            let base = base_of(base)?;
            self.backend.call(|op| op.accounts().scripts().delete(user, path.as_deref(), base))?;
            self.updates.saved(user);
            Ok(ok(Value::Object(Vec::new())))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The user's bots: `{"bots": [bot], "running"}`, each bot as [`bot`](Self::bot) answers it, and how many run.
    fn bots(&self, request: &mut Request) -> Result<Reply, Failure> {
        (|| {
            let s = self.session(request)?;
            let running = self.backend.call(|op| op.accounts().hosted().running(s.user_id))?;
            let bots = self.backend.call(|op| op.accounts().hosted().list(s.user_id))?;
            Ok(ok(Value::object(vec![
                ("bots", Value::Array(bots.iter().map(records::bot).collect())),
                ("running", Value::Int(running)),
            ])))
        })()
        .map_err(|e| self.fail(e))
    }

    /// One of the user's bots: `{"realm", "character", "world", "entry", "files": {path: version}, "program",
    /// "running", "generation", "state", "reason", "stateMs", "api", "updateError", "lastStatus"}`; 404 for none.
    fn bot(&self, request: &mut Request) -> Result<Reply, Failure> {
        let (realm, name) = (var(request, "realm"), var(request, "name"));
        (|| {
            let s = self.session(request)?;
            let b = self.backend.call(|op| op.accounts().hosted().get(s.user_id, &realm, &name))?;
            Ok(ok(records::bot(&b)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The user's character `name` of `realm` assigned the script of their file `entry`, compiled from their files as
    /// they stand, each of an earlier bot API migrated first, to run on world `world`: `{"entry", "world"}`; answers
    /// the bot. An entry in the lab's examples' folder ([`EXAMPLES`]) is a shipped script, compiled as this build ships
    /// it beside the user's files. 422 `compile` with its `errors`, each `{"file", "at", "end", "message"}`, for a
    /// script that does not compile or a file a migration cannot rewrite; 503 `compiler_unavailable` while none can be
    /// run.
    fn assign(&self, request: &mut Request) -> Result<Reply, Failure> {
        let (realm, name) = (var(request, "realm"), var(request, "name"));
        let raw = bind::json_body(request)?;
        let p = bind::required_record(raw.as_ref())?;
        let (entry, world) = (p.string("entry")?, p.int("world")?);
        (|| {
            let s = writer(self.session(request)?)?;
            let (Some(entry), Some(world)) = (entry, world) else {
                return Err(HostedRefused::of(400, hosted_refused::RULES, "an assign is {\"entry\", \"world\"}").into());
            };
            if !script_files::valid(Some(&entry)) {
                return Err(HostedRefused::of(400, hosted_refused::RULES, format!("not a file's path: {entry}")).into());
            }
            let example = entry.starts_with(EXAMPLES);
            let shipped = if example {
                match self.updates.examples().text(&entry) {
                    Some(t) => Some(t),
                    None => {
                        return Err(
                            HostedRefused::of(404, hosted_refused::NOT_FOUND, format!("no example {entry}")).into()
                        );
                    }
                }
            } else {
                None
            };
            self.backend.call(|op| op.accounts().hosted().check(s.user_id, &realm, &name, world))?;
            self.compiles.take(s.user_id)?;
            let mut all = self.backend.call(|op| op.accounts().scripts().all(s.user_id))?;
            all.retain(|(p, _)| !p.starts_with(EXAMPLES));
            if let Some(text) = shipped {
                all.push((
                    entry.clone(),
                    script_files::Text {
                        path: entry.clone(),
                        version: 0,
                        text,
                        api: hosted_bots::API,
                        stuck: String::new(),
                        original: None,
                        original_api: None,
                    },
                ));
            }
            if !all.iter().any(|(p, _)| *p == entry) {
                return Err(
                    HostedRefused::of(404, hosted_refused::NOT_FOUND, format!("no file {entry} of yours")).into()
                );
            }
            let texts: Vec<(String, String)> = all.iter().map(|(p, t)| (p.clone(), t.text.clone())).collect();
            let api: Vec<(String, i32)> = all.iter().map(|(p, t)| (p.clone(), t.api)).collect();
            let c = self.compiler.compile(s.user_id, &texts, &api, &entry)?;
            let mut versions = Vec::new();
            let mut sources = Vec::new();
            for f in &c.files {
                if let Some((_, t)) = all.iter().find(|(p, _)| p == f) {
                    versions.push((f.clone(), t.version));
                    let migrated = c.migrated.iter().find(|(p, _)| p == f).map(|(_, m)| m.clone());
                    sources.push((f.clone(), migrated.unwrap_or_else(|| t.text.clone())));
                }
            }
            let compiled = Compiled::new(c.ir.clone(), sha256(&c.ir), c.interests, versions, sources)?;
            let address = self.map.client_address.recorded_request(request);
            let b = self.backend.call(|op| {
                op.accounts().hosted().assign(s.user_id, &realm, &name, world, &entry, &compiled, &address)
            })?;
            Ok(bot_or_null(b.as_ref()))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The bot started; 409 `online_limit` where the user has their online limit's other characters in the realm,
    /// logged in however they logged in or their bots wanted running, as the world's login counts them. Answers the
    /// bot.
    fn start(&self, request: &mut Request) -> Result<Reply, Failure> {
        let (realm, name) = (var(request, "realm"), var(request, "name"));
        (|| {
            let s = writer(self.session(request)?)?;
            let address = self.map.client_address.recorded_request(request);
            let b = self.backend.call(|op| op.accounts().hosted().start(s.user_id, &realm, &name, &address))?;
            Ok(bot_or_null(b.as_ref()))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The bot stopped: it logs out by the normal rules. Answers the bot.
    fn stop(&self, request: &mut Request) -> Result<Reply, Failure> {
        let (realm, name) = (var(request, "realm"), var(request, "name"));
        (|| {
            let s = writer(self.session(request)?)?;
            let b = self.backend.call(|op| op.accounts().hosted().stop(s.user_id, &realm, &name))?;
            Ok(bot_or_null(b.as_ref()))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The bot gone, stopped first where it runs.
    fn remove(&self, request: &mut Request) -> Result<Reply, Failure> {
        let (realm, name) = (var(request, "realm"), var(request, "name"));
        (|| {
            let s = writer(self.session(request)?)?;
            self.backend.call(|op| op.accounts().hosted().remove(s.user_id, &realm, &name))?;
            Ok(ok(Value::Object(Vec::new())))
        })()
        .map_err(|e| self.fail(e))
    }

    fn session(&self, request: &Request) -> Result<MapSession, Error> {
        site_endpoints::session(&self.backend, &self.auth, &self.policy, request)
    }

    /// The user a script files' read is of: the website session's, or the launcher's session token's.
    fn reader(&self, request: &Request, by: By) -> Result<i64, Error> {
        match by {
            By::Website => Ok(self.session(request)?.user_id),
            By::Launcher => self.launcher_user(request),
        }
    }

    /// The user a script files' change is of: as a read's, but never under View as.
    fn writer_of(&self, request: &Request, by: By) -> Result<i64, Error> {
        match by {
            By::Website => Ok(writer(self.session(request)?)?.user_id),
            By::Launcher => self.launcher_user(request),
        }
    }

    /// The user of the request's launcher or runner session token; 404 while `site.launcher` is off.
    fn launcher_user(&self, request: &Request) -> Result<i64, Error> {
        if !self.launcher {
            return Err(Refused::new(Refusal::NotFound, "no launcher here").into());
        }
        Ok(launcher_endpoints::bearer(&self.backend, &self.map, request)?.user)
    }
}

fn var(request: &Request, name: &str) -> String {
    request.var(name).unwrap_or_default().to_string()
}

fn writer(s: MapSession) -> Result<MapSession, Error> {
    not_view_as(s)
}

/// `ok(bot)`: a null bot an empty body, as a `ResponseEntity` of none.
fn bot_or_null(b: Option<&Bot>) -> Reply {
    match b {
        Some(b) => ok(records::bot(b)),
        None => Reply::Entity(Entity::new(200).header("Cache-Control", "no-store")),
    }
}

fn base_of(base: Option<i64>) -> Result<i64, Error> {
    match base {
        Some(b) if b >= 0 => Ok(b),
        _ => Err(HostedRefused::of(
            400,
            hosted_refused::RULES,
            "base is the version the change was made on, 0 for a new file",
        )
        .into()),
    }
}

/// The SHA-256 of the IR's UTF-8 bytes.
pub fn sha256(ir: &str) -> Vec<u8> {
    Sha256::digest(ir.as_bytes()).to_vec()
}

/// A user's requests of one kind, held to so many a minute; at most [`PerUser::USERS`] users counted in a minute,
/// the rest refused.
pub struct PerUser {
    most: i32,
    /// The minute counted, and each user's count in it.
    counts: Mutex<(i64, HashMap<i64, i32>)>,
}

impl PerUser {
    pub const USERS: usize = 100_000;

    pub fn new(most: i32) -> PerUser {
        PerUser { most, counts: Mutex::new((0, HashMap::new())) }
    }

    pub fn take(&self, user: i64) -> Result<(), HostedRefused> {
        let now = date::now_ms() / 60_000;
        let mut c = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        if now != c.0 {
            c.1.clear();
            c.0 = now;
        }
        let count = if c.1.len() < Self::USERS { Some(c.1.entry(user).or_insert(0)) } else { c.1.get_mut(&user) };
        let over = match count {
            None => true,
            Some(n) if *n >= self.most => true,
            Some(n) => {
                *n += 1;
                false
            }
        };
        if over {
            return Err(HostedRefused::of(429, "rate_limited", "too many requests: try again shortly"));
        }
        Ok(())
    }
}
