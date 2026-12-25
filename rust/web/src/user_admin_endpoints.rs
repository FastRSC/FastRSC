//! `UserAdminEndpoints`: staff's user tools (docs/2026-11-27-users-and-accounts.md, The API), under
//! `/api/staff/users` behind `StaffGuard`: a user found by a provider's subject id, a login's name, an account's name
//! or the user's handle; a user's page; a provider login linked or unlinked; the online limit set. Each is the `users`
//! capability's (Admin unless the deployment's `staff_rules` move it; 403 `forbidden` below it), and each call is a
//! staff row, lookups included (`Users`). A user's rank is the `manage_ranks` capability's, a ban the `ban`
//! capability's and a mute the `mute` capability's, a kick the `kick` capability's, and the users related to a user by
//! address banned the `ban_related` capability's and muted the `mute` capability's, each posted to the staff Discord
//! channel as a change ([`StaffPosts`]). The staff member is the session's user as the database answers for it at the
//! call. A user is named by its handle, in the path and in every answer.
//!
//! Java's `Map.of` answers (`{users}`, `{user, online}`, `{user}`, `{user, deleted}`, `{token, until}`) iterate in an
//! order each JVM draws at its start: written here in the order given.

use std::sync::Arc;

use fastrsc_admin::accounts::{MapPolicy, Refusal, Refused};
use fastrsc_admin::staff_actor::StaffActor;
use fastrsc_admin::users::{self, By, Found, Related, Sanctioned};
use fastrsc_importer::import_policy;
use fastrsc_map::json::Value;
use fastrsc_server::staff::staff_rules::Capability;

use crate::backend::Backend;
use crate::http::bind::{self, Props};
use crate::http::{Entity, Failure, Reply, Request, Site, date};
use crate::logger::Logger;
use crate::map::map_settings::MapSettings;
use crate::map::staff_auth::StaffAuth;
use crate::records::{opt_str, strings};
use crate::site_endpoints::{json, ok, own_login, own_user};
use crate::staff_errors::{self, Error};
use crate::staff_posts::StaffPosts;
use crate::staff_sessions;

const MINUTES: &str = "minutes is -1 (for good), 0 (lifted) or more";

pub struct UserAdminEndpoints {
    backend: Arc<Backend>,
    auth: Arc<StaffAuth>,
    map: Arc<MapSettings>,
    policy: MapPolicy,
    posts: Arc<StaffPosts>,
    /// `StaffErrors`' log.
    errors_log: Logger,
}

/// `RelatedBody`.
struct RelatedBody {
    minutes: Option<i64>,
    shadow: Option<bool>,
    reason: Option<String>,
    force: Option<bool>,
    preview: Option<bool>,
    users: Option<Vec<Option<String>>>,
}

impl RelatedBody {
    fn of(p: &Props) -> Result<RelatedBody, Failure> {
        Ok(RelatedBody {
            minutes: p.long("minutes")?,
            shadow: p.boolean("shadow")?,
            reason: p.string("reason")?,
            force: p.boolean("force")?,
            preview: p.boolean("preview")?,
            users: p.strings("users")?,
        })
    }
}

impl UserAdminEndpoints {
    pub fn new(
        backend: Arc<Backend>,
        auth: Arc<StaffAuth>,
        map: Arc<MapSettings>,
        policy: MapPolicy,
        posts: Arc<StaffPosts>,
        errors_log: Logger,
    ) -> UserAdminEndpoints {
        UserAdminEndpoints { backend, auth, map, policy, posts, errors_log }
    }

    /// The routes, in the class's order.
    pub fn routes(self: &Arc<Self>, site: &mut Site) -> Result<(), String> {
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/users"], move |req, _| me.find(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/users/{user}"], move |req, _| me.user(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/staff/users/{user}/logins"], move |req, _| me.link(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/staff/users/{user}/logins/{provider}/unlink"], move |req, _| me.unlink(req))?;
        let me = Arc::clone(self);
        site.route(&["PUT"], &["/api/staff/users/{user}/rank"], move |req, _| me.rank(req))?;
        let me = Arc::clone(self);
        site.route(&["PUT"], &["/api/staff/users/{user}/ban"], move |req, _| me.ban(req))?;
        let me = Arc::clone(self);
        site.route(&["PUT"], &["/api/staff/users/{user}/mute"], move |req, _| me.mute(req))?;
        let me = Arc::clone(self);
        site.route(&["PUT"], &["/api/staff/users/{user}/ban-related"], move |req, _| me.ban_related(req))?;
        let me = Arc::clone(self);
        site.route(&["PUT"], &["/api/staff/users/{user}/mute-related"], move |req, _| me.mute_related(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/staff/users/{user}/kick"], move |req, _| me.kick(req))?;
        let me = Arc::clone(self);
        site.route(&["PUT"], &["/api/staff/users/{user}/online-limit"], move |req, _| me.online_limit(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/staff/users"], move |req, _| me.create(req))?;
        let me = Arc::clone(self);
        site.route(&["DELETE"], &["/api/staff/users/{user}"], move |req, _| me.delete(req))?;
        let me = Arc::clone(self);
        site.route(&["POST"], &["/api/staff/users/{user}/view-as"], move |req, _| me.view_as(req))
    }

    fn fail(&self, e: Error) -> Failure {
        staff_errors::answer(&e, date::now_ms(), &self.errors_log)
    }

    fn actor(&self, request: &Request) -> Result<StaffActor, Error> {
        staff_sessions::actor(&self.backend, &self.auth, &self.map, &self.policy, request)
    }

    fn find(&self, request: &mut Request) -> Result<Reply, Failure> {
        let by = bind::required(request, "by")?;
        let q = bind::required(request, "q")?;
        (|| {
            let how = match fastrsc_java::string::to_upper_case(&by).as_str() {
                "SUBJECT" => By::Subject,
                "LOGIN" => By::Login,
                "ACCOUNT" => By::Account,
                "HANDLE" => By::Handle,
                _ => return Err(Refused::new(Refusal::Rules, "by is subject, login, account or handle").into()),
            };
            let a = self.actor(request)?;
            let found = self.backend.call(|op| op.accounts().users().find(&a, how, Some(&q)))?;
            Ok(ok(Value::object(vec![("users", Value::Array(found.iter().map(found_of).collect()))])))
        })()
        .map_err(|e| self.fail(e))
    }

    fn user(&self, request: &mut Request) -> Result<Reply, Failure> {
        let user = var(request, "user");
        (|| {
            let a = self.actor(request)?;
            let u = self.backend.call(|op| {
                let users = op.accounts().users();
                users.look(&a, users.user_of(&a, Capability::Users, "user", Some(&user))?)
            })?;
            Ok(ok(own_user(&u, true)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// A provider's subject linked as the user's login of that provider: a recovery's new login.
    fn link(&self, request: &mut Request) -> Result<Reply, Failure> {
        let user = var(request, "user");
        let raw = bind::json_body(request)?;
        let body = match bind::record(raw.as_ref())? {
            Some(p) => (p.string("provider")?, p.string("subject")?, p.boolean("move")?),
            None => (None, None, None),
        };
        (|| {
            let a = self.actor(request)?;
            let u = self.backend.call(|op| {
                let users = op.accounts().users();
                let id = users.user_of(&a, Capability::Users, "link", Some(&user))?;
                users.link(Some(&a), id, body.0.as_deref(), body.1.as_deref(), body.2 == Some(true))?;
                users.user(id)
            })?;
            Ok(ok(own_user(&u, true)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The user's login of `provider` unlinked, and the sessions it started ended.
    fn unlink(&self, request: &mut Request) -> Result<Reply, Failure> {
        let user = var(request, "user");
        let provider = var(request, "provider");
        (|| {
            let a = self.actor(request)?;
            let u = self.backend.call(|op| {
                let users = op.accounts().users();
                let id = users.user_of(&a, Capability::Users, "unlink", Some(&user))?;
                users.unlink(Some(&a), id, Some(&provider))?;
                users.user(id)
            })?;
            Ok(ok(own_user(&u, true)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The user's rank, below the staff member's own and only for a user below it (`Users#setRank`).
    fn rank(&self, request: &mut Request) -> Result<Reply, Failure> {
        let user = var(request, "user");
        let raw = bind::json_body(request)?;
        let rank = bind::record(raw.as_ref())?.map(|p| p.int("rank")).transpose()?.flatten();
        (|| {
            let a = self.actor(request)?;
            let Some(rank) = rank else {
                return Err(Refused::new(Refusal::Rules, "rank is a group's id").into());
            };
            let r = self.backend.call(|op| {
                let users = op.accounts().users();
                users.set_rank_by_staff(&a, users.user_of(&a, Capability::ManageRanks, "rank", Some(&user))?, rank)
            })?;
            let before = import_policy::groups(r.before);
            let after = import_policy::groups(r.after);
            // Upstream's staff log line of ::setgroup (Event.java:1054-1056).
            self.posts.changed_by(
                &a,
                &format!("has changed {}'s group to {} from {}", r.label, java_null(after), java_null(before)),
            );
            Ok(ok(Value::object(vec![
                ("user", Value::str(user.as_str())),
                ("rank", Value::Int(r.after.into())),
                ("groupName", opt_str(after)),
                ("before", Value::Int(r.before.into())),
            ])))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The user banned, or their ban lifted (`Users#ban`); every character of theirs online kicked.
    fn ban(&self, request: &mut Request) -> Result<Reply, Failure> {
        let user = var(request, "user");
        let raw = bind::json_body(request)?;
        let body = match bind::record(raw.as_ref())? {
            Some(p) => Some((p.long("minutes")?, p.string("reason")?)),
            None => None,
        };
        (|| {
            let a = self.actor(request)?;
            let Some((Some(asked), reason)) = body else {
                return Err(Refused::new(Refusal::Rules, MINUTES).into());
            };
            let minutes = held(asked);
            let reason = stripped(reason);
            let s = self.backend.call(|op| {
                let users = op.accounts().users();
                users.ban(&a, users.user_of(&a, Capability::Ban, "ban", Some(&user))?, minutes, Some(&reason))
            })?;
            // Upstream's staff log line of ::ban and ::unban (GameDatabase.java:471-475), the player named once
            // (U112), its doubled space gone and the reason added.
            let line = if minutes == 0 {
                format!("{} was unbanned by {}", s.label, a.name())
            } else {
                let length =
                    if minutes == -1 { " permanently.".to_string() } else { format!(" for {minutes} minutes.") };
                format!("{} was banned by {}{length}{}", s.label, a.name(), reason_text(&reason))
            };
            self.posts.changed_by(&a, &line);
            Ok(ok(sanctioned(&user, &s, "bannedUntil")))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The user muted, or their mute lifted (`Users#mute`); every character of theirs online told.
    fn mute(&self, request: &mut Request) -> Result<Reply, Failure> {
        let user = var(request, "user");
        let raw = bind::json_body(request)?;
        let body = match bind::record(raw.as_ref())? {
            Some(p) => Some((
                p.long("minutes")?,
                p.boolean("global")?,
                p.boolean("shadow")?,
                p.string("reason")?,
                p.boolean("force")?,
            )),
            None => None,
        };
        (|| {
            let a = self.actor(request)?;
            let Some((Some(asked), global, shadow, reason, force)) = body else {
                return Err(Refused::new(Refusal::Rules, MINUTES).into());
            };
            let minutes = held(asked);
            let global = global == Some(true);
            let reason = stripped(reason);
            let s = self.backend.call(|op| {
                let users = op.accounts().users();
                users.mute(
                    &a,
                    users.user_of(&a, Capability::Mute, "mute", Some(&user))?,
                    minutes,
                    global,
                    shadow == Some(true),
                    Some(&reason),
                    force == Some(true),
                )
            })?;
            // Upstream's staff log line of the mutes (PlayerModerator.java:349-360), its doubled spaces gone and a
            // space before the reason.
            let mute_text = if global { "global chat " } else { "" };
            self.posts.changed_by(&a, &mute_line(&s.label, minutes, mute_text, &reason));
            Ok(ok(sanctioned(&user, &s, if global { "globalMute" } else { "muteExpires" })))
        })()
        .map_err(|e| self.fail(e))
    }

    /// Every user related to the user by address banned, or their bans lifted (`Users#banRelated`).
    fn ban_related(&self, request: &mut Request) -> Result<Reply, Failure> {
        let user = var(request, "user");
        let raw = bind::json_body(request)?;
        let body = bind::record(raw.as_ref())?.map(|p| RelatedBody::of(&p)).transpose()?;
        (|| {
            let a = self.actor(request)?;
            let (asked, b) = minutes_of(body)?;
            let minutes = held(asked);
            let reason = stripped(b.reason);
            let preview = b.preview == Some(true);
            let (previewed, null) = previewed(b.users, preview);
            let r = self.backend.call(|op| {
                let users = op.accounts().users();
                let id = users.user_of(&a, Capability::BanRelated, "ban_related", Some(&user))?;
                if null {
                    return Ok(Err(npe()));
                }
                users.ban_related(&a, id, minutes, Some(&reason), preview, previewed.as_deref()).map(Ok)
            })??;
            let action = if minutes == 0 { "unbanned" } else { "banned" };
            let duration = duration(minutes);
            if !r.webclient_only && !preview {
                // Upstream's staff log line of ::banall (SuperModerator.java:424-427), users for accounts, and the
                // reason after it.
                self.posts.changed_by(
                    &a,
                    &format!(
                        "{action} {} user(s) related to {}{duration}{}",
                        r.affected.len(),
                        r.label,
                        list(&r, action, &reason)
                    ),
                );
            }
            Ok(ok(related(&user, &r, action, &duration, preview)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// Every user related to the user by address muted, or their mutes lifted (`Users#muteRelated`).
    fn mute_related(&self, request: &mut Request) -> Result<Reply, Failure> {
        let user = var(request, "user");
        let raw = bind::json_body(request)?;
        let body = bind::record(raw.as_ref())?.map(|p| RelatedBody::of(&p)).transpose()?;
        (|| {
            let a = self.actor(request)?;
            let (asked, b) = minutes_of(body)?;
            let minutes = held(asked);
            let reason = stripped(b.reason);
            let preview = b.preview == Some(true);
            let (previewed, null) = previewed(b.users, preview);
            let r = self.backend.call(|op| {
                let users = op.accounts().users();
                let id = users.user_of(&a, Capability::Mute, "mute_related", Some(&user))?;
                if null {
                    return Ok(Err(npe()));
                }
                users
                    .mute_related(
                        &a,
                        id,
                        minutes,
                        b.shadow == Some(true),
                        Some(&reason),
                        b.force == Some(true),
                        preview,
                        previewed.as_deref(),
                    )
                    .map(Ok)
            })??;
            let action = if minutes == 0 { "unmuted" } else { "muted" };
            if !preview && r.webclient_only {
                // The user named muted alone, as ::mute's line says it (PlayerModerator.java:349-360).
                self.posts.changed_by(&a, &mute_line(&r.label, minutes, "", &reason));
            } else if !preview {
                // Upstream's staff log line of ::muteall (PlayerModerator.java:669-673), users for accounts, with the
                // length as ::banall's has it and the reason after it.
                self.posts.changed_by(
                    &a,
                    &format!(
                        "{action} {} user(s) related to {}{}{}",
                        r.affected.len(),
                        r.label,
                        duration(minutes),
                        list(&r, action, &reason)
                    ),
                );
            }
            let d = if minutes == 0 { ".".to_string() } else { duration(minutes) };
            Ok(ok(related(&user, &r, action, &d, preview)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// Every character of the user's online kicked (`Users#kick`).
    fn kick(&self, request: &mut Request) -> Result<Reply, Failure> {
        let user = var(request, "user");
        (|| {
            let a = self.actor(request)?;
            let s = self.backend.call(|op| {
                let users = op.accounts().users();
                users.kick(&a, users.user_of(&a, Capability::Kick, "kick", Some(&user))?)
            })?;
            // Upstream's staff log line of ::kick (Moderator.java:1052-1054).
            self.posts.changed_by(&a, &format!("{} has been kicked by {}", s.label, a.name()));
            Ok(ok(Value::object(vec![("user", Value::str(user.as_str())), ("online", Value::Int(s.online.into()))])))
        })()
        .map_err(|e| self.fail(e))
    }

    /// How many characters the user may have logged in at once; `limit` null for the policy's default.
    fn online_limit(&self, request: &mut Request) -> Result<Reply, Failure> {
        let user = var(request, "user");
        let raw = bind::json_body(request)?;
        let limit = bind::record(raw.as_ref())?.map(|p| p.int("limit")).transpose()?.flatten();
        (|| {
            let a = self.actor(request)?;
            let u = self.backend.call(|op| {
                let users = op.accounts().users();
                let id = users.user_of(&a, Capability::Users, "online_limit", Some(&user))?;
                users.set_online_limit(Some(&a), id, limit)?;
                users.user(id)
            })?;
            Ok(ok(own_user(&u, true)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// A test login named `name` (`Users#createTest`): a user no sign-in method opens, used by View as alone; 201
    /// with its handle.
    fn create(&self, request: &mut Request) -> Result<Reply, Failure> {
        let raw = bind::json_body(request)?;
        let name = bind::record(raw.as_ref())?.map(|p| p.string("name")).transpose()?.flatten();
        (|| {
            let a = self.actor(request)?;
            let handle = self.backend.call(|op| op.accounts().users().create_test(&a, name.as_deref()))?;
            Ok(Reply::Entity(
                Entity::new(201)
                    .header("Cache-Control", "no-store")
                    .body(json(Value::object(vec![("user", Value::str(handle))]))),
            ))
        })()
        .map_err(|e| self.fail(e))
    }

    /// A test login deleted (`Users#deleteTest`): refused while it owns an account.
    fn delete(&self, request: &mut Request) -> Result<Reply, Failure> {
        let user = var(request, "user");
        (|| {
            let a = self.actor(request)?;
            self.backend.call(|op| {
                let users = op.accounts().users();
                users.delete_test(&a, users.user_of(&a, Capability::Users, "delete", Some(&user))?)
            })?;
            Ok(ok(Value::object(vec![("user", Value::str(user.as_str())), ("deleted", Value::Bool(true))])))
        })()
        .map_err(|e| self.fail(e))
    }

    /// A View as session of the user (`Accounts#viewAs`), for a tab of its own to send in `StaffAuth.HEADER`:
    /// `{"token", "until"}`, when it ends (epoch ms). The token is in this answer alone.
    fn view_as(&self, request: &mut Request) -> Result<Reply, Failure> {
        let user = var(request, "user");
        (|| {
            let a = self.actor(request)?;
            let agent = request.header("User-Agent");
            let s = self.backend.call(|op| {
                let accounts = op.accounts();
                let users = accounts.users();
                accounts.view_as(
                    &a,
                    users.user_of(&a, Capability::ViewAs, "view_as", Some(&user))?,
                    agent,
                    &self.policy,
                )
            })?;
            // `Map.of` takes no null.
            let Some(token) = s.token else { return Err(npe()) };
            Ok(ok(Value::object(vec![("token", Value::str(token)), ("until", Value::Int(s.expires_ms))])))
        })()
        .map_err(|e| self.fail(e))
    }
}

fn var(request: &Request, name: &str) -> String {
    request.var(name).unwrap_or_default().to_string()
}

/// A user found as staff see it: `Users.Found` without the database's ids.
fn found_of(f: &Found) -> Value {
    Value::object(vec![
        ("handle", Value::str(f.handle.as_str())),
        ("label", Value::str(f.label.as_str())),
        ("rank", Value::Int(f.rank.into())),
        ("groupName", Value::str(f.group_name.as_str())),
        ("logins", Value::Array(f.logins.iter().map(own_login).collect())),
        ("accounts", strings(&f.accounts)),
        ("test", Value::Bool(f.test)),
    ])
}

/// A body's minutes, refused ([`Refusal::Rules`]) without.
fn minutes_of(body: Option<RelatedBody>) -> Result<(i64, RelatedBody), Error> {
    match body {
        Some(b) => match b.minutes {
            Some(m) => Ok((m, b)),
            None => Err(Refused::new(Refusal::Rules, MINUTES).into()),
        },
        None => Err(Refused::new(Refusal::Rules, MINUTES).into()),
    }
}

/// The handles a preview named, a null among them empty; and whether `Users#confirmed`'s `Set.copyOf` throws on
/// one: a confirmation (no preview) of no more than [`users::MAX_CONFIRMED`] handles, past which it is refused first.
fn previewed(users: Option<Vec<Option<String>>>, preview: bool) -> (Option<Vec<String>>, bool) {
    let Some(users) = users else { return (None, false) };
    let null = !preview && users.len() <= users::MAX_CONFIRMED && users.iter().any(Option::is_none);
    (Some(users.into_iter().map(Option::unwrap_or_default).collect()), null)
}

fn npe() -> Error {
    Error::Thrown("java.lang.NullPointerException".to_string())
}

/// Minutes past [`users::FOR_GOOD_PAST`] are for good.
fn held(asked: i64) -> i64 {
    if asked > users::FOR_GOOD_PAST { -1 } else { asked }
}

fn stripped(reason: Option<String>) -> String {
    reason.map_or_else(String::new, |r| fastrsc_java::string::strip(&r).to_string())
}

/// `String.valueOf` of a group's name: `null` for none.
fn java_null(s: Option<&str>) -> &str {
    s.unwrap_or("null")
}

fn mute_line(label: &str, minutes: i64, mute_text: &str, reason: &str) -> String {
    if minutes == 0 {
        return format!("{label} had their {mute_text}mute lifted.");
    }
    let length = if minutes == -1 { "permanent ".to_string() } else { format!("{minutes} minute ") };
    format!("{label} was given a {length}{mute_text}mute.{}", reason_text(reason))
}

fn duration(minutes: i64) -> String {
    match minutes {
        -1 => " permanently.".to_string(),
        0 => ".".to_string(),
        _ => format!(" for {minutes} minutes."),
    }
}

fn list(r: &Related, action: &str, reason: &str) -> String {
    let part = |items: &[String], head: String| if items.is_empty() { String::new() } else { head + &items.join(", ") };
    part(&r.affected, " Affected: ".to_string())
        + &part(&r.skipped, format!(" | Skipped already {action}: "))
        + &part(&r.staff, " | Skipped staff: ".to_string())
        + &part(&r.longer, " | Skipped held longer: ".to_string())
        + &(if reason.is_empty() { String::new() } else { format!(" | Reason: {reason}") })
}

/// The answer, with upstream's line to the staff member (SuperModerator.java:366, :413-415;
/// PlayerModerator.java:649-651), a preview's saying what would be; the user named by `user`, its handle.
fn related(user: &str, r: &Related, action: &str, duration: &str, preview: bool) -> Value {
    let count = |items: &[String], text: &str| {
        if items.is_empty() { String::new() } else { format!(" ({} {text})", items.len()) }
    };
    let message = if r.webclient_only {
        format!("{} was a webclient-only player.", r.label)
    } else {
        format!(
            "{} user(s) related to {}{}{action}{duration}{}{}{}{}{}",
            r.affected.len(),
            r.label,
            if preview { " will be " } else { " have been " },
            count(&r.skipped, "skipped"),
            count(&r.staff, "staff skipped"),
            count(&r.longer, "held longer skipped"),
            count(&r.gone, "no longer related"),
            count(&r.unpreviewed, "not in the preview"),
        )
    };
    Value::object(vec![
        ("user", Value::str(user)),
        ("affected", strings(&r.affected)),
        ("skipped", strings(&r.skipped)),
        ("staff", strings(&r.staff)),
        ("longer", strings(&r.longer)),
        ("gone", strings(&r.gone)),
        ("unpreviewed", strings(&r.unpreviewed)),
        ("users", strings(&r.users)),
        ("preview", Value::Bool(preview)),
        ("message", Value::str(message)),
    ])
}

fn reason_text(reason: &str) -> String {
    if reason.is_empty() { String::new() } else { format!(" Reason: {reason}") }
}

fn sanctioned(user: &str, s: &Sanctioned, key: &str) -> Value {
    Value::Object(vec![
        ("user".to_string(), Value::str(user)),
        (key.to_string(), Value::Int(s.until)),
        ("online".to_string(), Value::Int(s.online.into())),
    ])
}
