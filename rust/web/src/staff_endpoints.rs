//! `StaffEndpoints`: the staff pages' reads (docs/staff-pages.md, `staff-api.yaml`) under `/api/staff` behind
//! `StaffGuard`: each the admin module's `StaffReads`, which refuses it below its capability, hides what the staff
//! member's group may not see, and writes its staff row. The staff member is the session's user as the database
//! answers for it at the call. A user is named by its handle, an account by its name; no answer carries a row's id,
//! and a page's cursor is sealed ([`cursors`]).
//!
//! Java's `Map.of` answers (an action kind, a quest, a trade item, `{actions}`) iterate in an order each JVM draws at
//! its start: written here in the order given.

use std::collections::BTreeSet;
use std::sync::Arc;

use fastrsc_admin::accounts::{self, MapPolicy, Refusal, Refused};
use fastrsc_admin::json::Value as Json;
use fastrsc_admin::login_history_reads;
use fastrsc_admin::staff_actor::StaffActor;
use fastrsc_admin::staff_reads::{LogLine, Page, StaffRow, TradeItem};
use fastrsc_java::{number, string};
use fastrsc_map::json::Value;
use fastrsc_world::quests::QuestList;

use crate::audit_lines;
use crate::backend::Backend;
use crate::cursors;
use crate::http::{Failure, Reply, Request, Site, bind, date};
use crate::logger::Logger;
use crate::map::map_settings::MapSettings;
use crate::map::staff_auth::StaffAuth;
use crate::records::{self, opt_int, opt_str};
use crate::site_endpoints::ok;
use crate::staff_errors::{self, Error};
use crate::staff_sessions;

const PAGE: i32 = 100;
/// A login history item's ids: its own (its world instance's and its number there), its account's, character's and
/// user's.
const SESSION_IDS: [&str; 4] = ["id", "accountId", "characterId", "userId"];
/// A log line's detail keys that hold a character's id: the line names its characters already.
const LOG_IDS: [&str; 1] = ["playerID"];

pub struct StaffEndpoints {
    backend: Arc<Backend>,
    auth: Arc<StaffAuth>,
    map: Arc<MapSettings>,
    policy: MapPolicy,
    /// `StaffErrors`' log.
    errors_log: Logger,
}

/// The query's parameters as Spring binds each `@RequestParam(required = false) String`.
struct Query<'r>(&'r mut Request);

impl Query<'_> {
    fn get(&mut self, name: &str) -> Result<Option<String>, Failure> {
        bind::param(self.0, name)
    }
}

impl StaffEndpoints {
    pub fn new(
        backend: Arc<Backend>,
        auth: Arc<StaffAuth>,
        map: Arc<MapSettings>,
        policy: MapPolicy,
        errors_log: Logger,
    ) -> StaffEndpoints {
        StaffEndpoints { backend, auth, map, policy, errors_log }
    }

    /// The routes, in the class's order.
    pub fn routes(self: &Arc<Self>, site: &mut Site) -> Result<(), String> {
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/players"], move |req, _| me.player(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/players/activity"], move |req, _| me.activity(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/players/sessions"], move |req, _| me.sessions(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/actions"], move |req, _| me.actions(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/actions/kinds"], move |req, _| me.action_kinds(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/characters"], move |req, _| me.characters(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/logins"], move |req, _| me.logins(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/accounts/{name}/characters/{realm}"], move |req, _| me.character(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/characters/{realm}/{name}"], move |req, _| me.character_page(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/characters/{realm}/{name}/staff"], move |req, _| me.character_staff(req))?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/characters/{realm}/{name}/sessions"], move |req, _| {
            me.character_sessions(req)
        })?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/characters/{realm}/{name}/handovers"], move |req, _| {
            me.character_handovers(req)
        })?;
        let me = Arc::clone(self);
        site.route(&["GET"], &["/api/staff/characters/{realm}/{name}/log"], move |req, _| me.character_log(req))
    }

    fn fail(&self, e: Error) -> Failure {
        staff_errors::answer(&e, date::now_ms(), &self.errors_log)
    }

    fn actor(&self, request: &Request) -> Result<StaffActor, Error> {
        staff_sessions::actor(&self.backend, &self.auth, &self.map, &self.policy, request)
    }

    /// A player by an account's name (`account`) or the user's handle (`user`).
    fn player(&self, request: &mut Request) -> Result<Reply, Failure> {
        let mut q = Query(request);
        let (account, user) = (q.get("account")?, q.get("user")?);
        (|| {
            let a = self.actor(request)?;
            if user.is_none() == account.is_none() {
                return Err(Refused::new(Refusal::Rules, "name the player by account or by user").into());
            }
            let p =
                self.backend.call(|op| op.accounts().staff_reads().player(&a, account.as_deref(), user.as_deref()))?;
            Ok(ok(records::player(&p)))
        })()
        .map_err(|e| self.fail(e))
    }

    fn activity(&self, request: &mut Request) -> Result<Reply, Failure> {
        let mut q = Query(request);
        let (user, sort, desc, cursor, limit) =
            (q.get("user")?, q.get("sort")?, q.get("desc")?, q.get("cursor")?, q.get("limit")?);
        (|| {
            let a = self.actor(request)?;
            let handle = required("user", user.as_deref())?;
            let after = cursors::open(cursor.as_deref())?;
            let n = number_of("limit", limit.as_deref(), PAGE)?;
            let way = flag("desc", desc.as_deref())?;
            let p = self.backend.call(|op| {
                op.accounts().staff_reads().activity(
                    &a,
                    Some(&handle),
                    blank(sort.as_deref()),
                    way,
                    after.as_deref(),
                    n,
                )
            })?;
            Ok(ok(actions(&p)))
        })()
        .map_err(|e| self.fail(e))
    }

    fn sessions(&self, request: &mut Request) -> Result<Reply, Failure> {
        let mut q = Query(request);
        let (user, sort, desc, cursor, limit) =
            (q.get("user")?, q.get("sort")?, q.get("desc")?, q.get("cursor")?, q.get("limit")?);
        (|| {
            let a = self.actor(request)?;
            let handle = required("user", user.as_deref())?;
            let before = cursors::open(cursor.as_deref())?;
            let n = number_of("limit", limit.as_deref(), login_history_reads::DEFAULT_LIMIT)?
                .clamp(1, login_history_reads::MAX_LIMIT);
            let way = flag("desc", desc.as_deref())?;
            let p = self.backend.call(|op| {
                op.accounts().staff_reads().user_sessions(
                    &a,
                    Some(&handle),
                    blank(sort.as_deref()),
                    way,
                    before.as_deref(),
                    n,
                )
            })?;
            Ok(ok(sessions(&p)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The staff audit; below `audit_all` the caller's own rows alone. `action` repeated for a row of any of them,
    /// each whole: a value is never split; with none, every action but the routine ones (views and website sessions),
    /// which `routine` true adds. Times are epoch ms, `to` not included.
    fn actions(&self, request: &mut Request) -> Result<Reply, Failure> {
        let mut q = Query(request);
        let (issuer, account, routine, from, to) =
            (q.get("issuer")?, q.get("account")?, q.get("routine")?, q.get("from")?, q.get("to")?);
        let (sort, desc, cursor, limit) = (q.get("sort")?, q.get("desc")?, q.get("cursor")?, q.get("limit")?);
        let named: Vec<Option<String>> = bind::values(request, "action")?.into_iter().map(Some).collect();
        (|| {
            let a = self.actor(request)?;
            let from_ms = match from.as_deref() {
                Some(f) if !string::is_blank(f) => Some(whole("from", Some(f), 0)?),
                _ => None,
            };
            let to_ms = match to.as_deref() {
                Some(t) if !string::is_blank(t) => Some(whole("to", Some(t), 0)?),
                _ => None,
            };
            let n = number_of("limit", limit.as_deref(), PAGE)?;
            let after = cursors::open(cursor.as_deref())?;
            let way = flag("desc", desc.as_deref())?;
            let all = flag("routine", routine.as_deref())? == Some(true);
            let p = self.backend.call(|op| {
                op.accounts().staff_reads().actions(
                    &a,
                    blank(issuer.as_deref()),
                    blank(account.as_deref()),
                    Some(&named),
                    all,
                    from_ms,
                    to_ms,
                    blank(sort.as_deref()),
                    way,
                    after.as_deref(),
                    n,
                )
            })?;
            Ok(ok(actions(&p)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The actions the audit holds, each once, for its filter, by label: each its label and whether it is routine;
    /// below `audit_all` those of the caller's own rows.
    fn action_kinds(&self, request: &mut Request) -> Result<Reply, Failure> {
        (|| {
            let a = self.actor(request)?;
            let mut kinds: Vec<(String, String, bool)> = self
                .backend
                .call(|op| op.accounts().staff_reads().action_kinds(&a))?
                .into_iter()
                .map(|k| {
                    let label = audit_lines::label(&k);
                    let routine = audit_lines::routine(&k);
                    (k, label, routine)
                })
                .collect();
            // `String.compareTo`: by UTF-16 unit.
            kinds.sort_by(|x, y| {
                string::to_lower_case(&x.1)
                    .encode_utf16()
                    .cmp(string::to_lower_case(&y.1).encode_utf16())
                    .then_with(|| x.0.encode_utf16().cmp(y.0.encode_utf16()))
            });
            let kinds = kinds
                .into_iter()
                .map(|(action, label, routine)| {
                    Value::object(vec![
                        ("action", Value::str(action)),
                        ("label", Value::str(label)),
                        ("routine", Value::Bool(routine)),
                    ])
                })
                .collect();
            Ok(ok(Value::object(vec![("actions", Value::Array(kinds))])))
        })()
        .map_err(|e| self.fail(e))
    }

    /// Every character of a realm, newest made first; `q` the start of an account's name or a former name, or for
    /// those who see addresses an address; `online` true for those online now alone.
    fn characters(&self, request: &mut Request) -> Result<Reply, Failure> {
        let mut p = Query(request);
        let (realm, q, online) = (p.get("realm")?, p.get("q")?, p.get("online")?);
        let (sort, desc, cursor, limit) = (p.get("sort")?, p.get("desc")?, p.get("cursor")?, p.get("limit")?);
        (|| {
            let a = self.actor(request)?;
            let after = cursors::open(cursor.as_deref())?;
            let n = number_of("limit", limit.as_deref(), PAGE)?;
            let now = flag("online", online.as_deref())? == Some(true);
            let way = flag("desc", desc.as_deref())?;
            let page = self.backend.call(|op| {
                op.accounts().staff_reads().characters(
                    &a,
                    realm.as_deref(),
                    blank(q.as_deref()),
                    now,
                    blank(sort.as_deref()),
                    way,
                    after.as_deref(),
                    n,
                )
            })?;
            Ok(ok(page_of("characters", &page, records::listed_character)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// Every user's provider logins, newest linked first; `q` the start of a login's username or display name, or
    /// its user's label.
    fn logins(&self, request: &mut Request) -> Result<Reply, Failure> {
        let mut p = Query(request);
        let (q, sort, desc, cursor, limit) =
            (p.get("q")?, p.get("sort")?, p.get("desc")?, p.get("cursor")?, p.get("limit")?);
        (|| {
            let a = self.actor(request)?;
            let after = cursors::open(cursor.as_deref())?;
            let n = number_of("limit", limit.as_deref(), PAGE)?;
            let way = flag("desc", desc.as_deref())?;
            let page = self.backend.call(|op| {
                op.accounts().staff_reads().user_logins(
                    &a,
                    blank(q.as_deref()),
                    blank(sort.as_deref()),
                    way,
                    after.as_deref(),
                    n,
                )
            })?;
            Ok(ok(page_of("logins", &page, records::listed_login)))
        })()
        .map_err(|e| self.fail(e))
    }

    fn character(&self, request: &mut Request) -> Result<Reply, Failure> {
        let name = var(request, "name");
        let realm = var(request, "realm");
        (|| {
            let a = self.actor(request)?;
            let c = self.backend.call(|op| op.accounts().staff_reads().character(&a, Some(&name), Some(&realm)))?;
            Ok(ok(records::stored_character(&c)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// A character's page by its realm and its account's name: who it is, and for those who read characters what its
    /// last save stored and the look that save shows (`look`, the world feed's appearance token; null where the
    /// realm's game data is not here), and whether the realm's worn items go to an equipment tab (`equipmentTab`,
    /// null the same).
    fn character_page(&self, request: &mut Request) -> Result<Reply, Failure> {
        let realm = var(request, "realm");
        let name = var(request, "name");
        (|| {
            let a = self.actor(request)?;
            let (page, look, equipment_tab) = self.backend.call(|op| {
                let page = op.accounts().staff_reads().character_page(&a, Some(&name), Some(&realm))?;
                match &page.state {
                    None => Ok::<_, accounts::Error>((page, None, None)),
                    Some(s) => {
                        let look = op.look(&realm, s)?;
                        let tab = op.equipment_tab(&realm)?;
                        Ok((page, look, tab))
                    }
                }
            })?;
            let mut o = vec![
                ("identity", records::character_identity(&page.identity)),
                ("state", page.state.as_ref().map_or(Value::Null, records::character_state)),
                ("look", opt_str(look.as_deref())),
                ("equipmentTab", equipment_tab.map_or(Value::Null, Value::Bool)),
            ];
            if page.state.is_some() {
                let quests = QuestList::plugins()
                    .iter()
                    .map(|q| {
                        Value::object(vec![
                            ("quest", Value::Int(q.id.into())),
                            ("name", Value::str(q.name.as_str())),
                            ("members", Value::Bool(q.members)),
                            ("questPoints", Value::Int(q.quest_points.into())),
                        ])
                    })
                    .collect();
                o.push(("questList", Value::Array(quests)));
            }
            Ok(ok(Value::object(o)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The staff rows about the character's account, staff reads left out, newest first until another order is asked
    /// for.
    fn character_staff(&self, request: &mut Request) -> Result<Reply, Failure> {
        let name = var(request, "name");
        let mut q = Query(request);
        let (sort, desc, cursor, limit) = (q.get("sort")?, q.get("desc")?, q.get("cursor")?, q.get("limit")?);
        (|| {
            let a = self.actor(request)?;
            let after = cursors::open(cursor.as_deref())?;
            let n = number_of("limit", limit.as_deref(), PAGE)?;
            let way = flag("desc", desc.as_deref())?;
            let p = self.backend.call(|op| {
                op.accounts().staff_reads().history(&a, Some(&name), blank(sort.as_deref()), way, after.as_deref(), n)
            })?;
            Ok(ok(actions(&p)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The character's game sessions, newest first until another order is asked for.
    fn character_sessions(&self, request: &mut Request) -> Result<Reply, Failure> {
        let realm = var(request, "realm");
        let name = var(request, "name");
        let mut q = Query(request);
        let (sort, desc, cursor, limit) = (q.get("sort")?, q.get("desc")?, q.get("cursor")?, q.get("limit")?);
        (|| {
            let a = self.actor(request)?;
            let before = cursors::open(cursor.as_deref())?;
            let n = number_of("limit", limit.as_deref(), login_history_reads::DEFAULT_LIMIT)?
                .clamp(1, login_history_reads::MAX_LIMIT);
            let way = flag("desc", desc.as_deref())?;
            let p = self.backend.call(|op| {
                op.accounts().staff_reads().character_sessions(
                    &a,
                    Some(&name),
                    Some(&realm),
                    blank(sort.as_deref()),
                    way,
                    before.as_deref(),
                    n,
                )
            })?;
            Ok(ok(sessions(&p)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The items the character gave to or took from other characters, newest first until another order is asked
    /// for.
    fn character_handovers(&self, request: &mut Request) -> Result<Reply, Failure> {
        let realm = var(request, "realm");
        let name = var(request, "name");
        let mut q = Query(request);
        let (sort, desc, cursor, limit) = (q.get("sort")?, q.get("desc")?, q.get("cursor")?, q.get("limit")?);
        (|| {
            let a = self.actor(request)?;
            let after = cursors::open(cursor.as_deref())?;
            let n = number_of("limit", limit.as_deref(), PAGE)?;
            let way = flag("desc", desc.as_deref())?;
            let p = self.backend.call(|op| {
                op.accounts().staff_reads().handovers(
                    &a,
                    Some(&name),
                    Some(&realm),
                    blank(sort.as_deref()),
                    way,
                    after.as_deref(),
                    n,
                )
            })?;
            Ok(ok(page_of("handovers", &p, records::handover)))
        })()
        .map_err(|e| self.fail(e))
    }

    /// The game log's lines the character is party to, newest first, of the kinds named (`kinds`, comma-separated;
    /// all the caller may read when none are).
    fn character_log(&self, request: &mut Request) -> Result<Reply, Failure> {
        let realm = var(request, "realm");
        let name = var(request, "name");
        let mut q = Query(request);
        let (kinds, cursor, limit) = (q.get("kinds")?, q.get("cursor")?, q.get("limit")?);
        (|| {
            let a = self.actor(request)?;
            let after = cursors::open(cursor.as_deref())?;
            let n = number_of("limit", limit.as_deref(), 50)?;
            let mut asked = BTreeSet::new();
            if let Some(kinds) = &kinds {
                for k in kinds.split(',') {
                    if !string::is_blank(k) {
                        asked.insert(string::strip(k).to_string());
                    }
                }
            }
            let now_ws = date::now_ms() / 1000;
            let p = self.backend.call(|op| {
                op.accounts().staff_reads().character_log(
                    &a,
                    Some(&name),
                    Some(&realm),
                    &asked,
                    after.as_deref(),
                    n,
                    now_ws,
                )
            })?;
            Ok(ok(Value::object(vec![
                ("lines", Value::Array(p.rows.iter().map(line).collect())),
                ("cursor", opt_str(cursors::seal(p.next.as_deref()).as_deref())),
            ])))
        })()
        .map_err(|e| self.fail(e))
    }
}

fn var(request: &Request, name: &str) -> String {
    request.var(name).unwrap_or_default().to_string()
}

fn page_of<T>(key: &str, p: &Page<T>, each: impl Fn(&T) -> Value) -> Value {
    Value::Object(vec![
        (key.to_string(), Value::Array(p.rows.iter().map(each).collect())),
        ("cursor".to_string(), opt_str(cursors::seal(p.next.as_deref()).as_deref())),
    ])
}

/// A login history page, its items without their ids.
fn sessions(p: &login_history_reads::Page) -> Value {
    let sessions = p.items.iter().map(|s| without(s, &SESSION_IDS)).collect();
    Value::object(vec![
        ("sessions", Value::Array(sessions)),
        ("cursor", opt_str(cursors::seal(p.next.as_deref()).as_deref())),
    ])
}

/// A map's copy without `keys`.
fn without(v: &Json, keys: &[&str]) -> Value {
    match v {
        Json::Map(m) => Value::Object(
            m.iter()
                .filter(|(k, _)| !keys.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), records::admin(v)))
                .collect(),
        ),
        other => records::admin(other),
    }
}

/// A game log line as the pages see it: when (epoch ms), where, its kind, its two characters by their accounts'
/// names, its message, its detail with no character's id, and a trade's items each way.
pub fn line(l: &LogLine) -> Value {
    Value::object(vec![
        ("atMs", Value::Int(l.at_ws.wrapping_mul(1000))),
        ("world", Value::Int(l.world.into())),
        ("kind", Value::str(l.kind.as_str())),
        ("actor", opt_str(l.actor_name.as_deref())),
        ("target", opt_str(l.target_name.as_deref())),
        ("message", opt_str(l.message.as_deref())),
        ("detail", l.detail.as_ref().map_or(Value::Null, |d| without(d, &LOG_IDS))),
        ("actorItems", items(l.actor_items.as_deref())),
        ("targetItems", items(l.target_items.as_deref())),
    ])
}

fn items(items: Option<&[TradeItem]>) -> Value {
    items.map_or(Value::Null, |items| {
        Value::Array(
            items
                .iter()
                .map(|i| Value::object(vec![("item", Value::Int(i.id.into())), ("amount", Value::Int(i.amount))]))
                .collect(),
        )
    })
}

fn actions(p: &Page<StaffRow>) -> Value {
    Value::object(vec![
        ("actions", Value::Array(p.rows.iter().map(row).collect())),
        ("cursor", opt_str(cursors::seal(p.next.as_deref()).as_deref())),
    ])
}

/// A staff row as the pages see it: when, where, the account by its name, its version, the issuer by name and who
/// did it as the pages say it ([`audit_lines::by`]), the action, its label and what it did on one line
/// ([`audit_lines`]), its detail, and the user it is about and the issuer's user by their handles.
pub fn row(r: &StaffRow) -> Value {
    Value::object(vec![
        ("atMs", Value::Int(r.at_ms)),
        ("world", Value::Int(r.world.into())),
        ("account", opt_str(r.account.as_deref())),
        ("version", opt_int(r.version)),
        ("issuer", opt_str(r.issuer.as_deref())),
        ("by", Value::str(audit_lines::by(r))),
        ("action", opt_str(r.action.as_deref())),
        ("label", Value::str(audit_lines::label(r.action.as_deref().unwrap_or_default()))),
        ("line", Value::str(audit_lines::line(r))),
        ("detail", r.detail.as_ref().map_or(Value::Null, records::admin)),
        ("user", opt_str(r.user.as_deref())),
        ("issuerUser", opt_str(r.issuer_user.as_deref())),
    ])
}

fn blank(s: Option<&str>) -> Option<&str> {
    s.filter(|s| !string::is_blank(s)).map(string::strip)
}

/// A parameter that is true or false; none where it is absent.
fn flag(name: &str, value: Option<&str>) -> Result<Option<bool>, Error> {
    let Some(value) = value.filter(|v| !string::is_blank(v)) else { return Ok(None) };
    match string::strip(value) {
        "true" => Ok(Some(true)),
        "false" => Ok(Some(false)),
        _ => Err(Refused::new(Refusal::Rules, format!("{name} is true or false")).into()),
    }
}

fn required(key: &str, value: Option<&str>) -> Result<String, Error> {
    match value {
        Some(v) if !string::is_blank(v) => Ok(string::strip(v).to_string()),
        _ => Err(Refused::new(Refusal::Rules, format!("{key} is required")).into()),
    }
}

/// A whole number of the query; `otherwise` when absent.
fn number_of(key: &str, value: Option<&str>, otherwise: i32) -> Result<i32, Error> {
    Ok(whole(key, value, otherwise.into())?.clamp(i32::MIN.into(), i32::MAX.into()) as i32)
}

fn whole(key: &str, value: Option<&str>, otherwise: i64) -> Result<i64, Error> {
    match value {
        Some(v) if !string::is_blank(v) => number::parse_long(string::strip(v), 10)
            .map_err(|_| Refused::new(Refusal::Rules, format!("{key} is a whole number")).into()),
        _ => Ok(otherwise),
    }
}
