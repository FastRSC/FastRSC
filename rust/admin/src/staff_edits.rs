//! `fastrsc.backbone.admin.StaffEdits`: a staff member's edits of characters from the website (docs/staff-edits.md):
//! each one transaction that checks the issuer's capability and the target's rank on locked rows, records the edit,
//! and makes it where the character is. A character no world holds is written there and then, under its session's and
//! its row's locks; one a world holds is posted to that world on the bus, inside the transaction, for its player at
//! the session's epoch alone, and the world marks it made in the save that stores it. An edit whose world found no
//! such player, or whose epoch has ended unanswered (a world gone down), is picked again under the same locks: made
//! once, never lost.
//! A deliberate deviation (design §2, D-staff-edits).

use crate::accounts::{self, Accounts, Error, Refusal, Refused};
use crate::json::{self, Value};
use crate::staff_actor::StaffActor;
use crate::staff_rule_rows;
use fastrsc_backbone::bus::message::Message;
use fastrsc_backbone::database::Database;
use fastrsc_backbone::social::wire::{self, Staff};
use fastrsc_backbone::sql::{Conn, P, get};
use fastrsc_backbone::store::pg_character_store;
use fastrsc_backbone::store::staff_edit_rows;
use fastrsc_server::fault::{Fault, Kind};
use fastrsc_server::player::json as server_json;
use fastrsc_server::social::staff_order::{CharacterEdit, StaffOrder};
use fastrsc_server::staff::staff_edit::{self, StaffEdit};
use fastrsc_server::staff::staff_rules;
use fastrsc_server::staff::stored_edits::StoredEdits;
use std::sync::Arc;

/// How long a missed edit waits before it is picked again where its character's session is still held.
pub const RETRY_MS: i64 = 2_000;
/// How long a posted edit goes unanswered, its session unmoved, before it is posted again (the post may be lost).
pub const REPOST_MS: i64 = 15_000;
/// The longest wait before a failing edit is looked at again.
pub const MOST_BACKOFF_MS: i64 = 300_000;

/// `Json.Malformed`'s class.
pub const MALFORMED: &str = "fastrsc.backbone.admin.Json$Malformed";

/// Each realm's rules for an edit of a stored character, its first world's conf and definitions.
pub type Realms = Arc<dyn Fn(&str) -> Result<Arc<StoredEdits<'static>>, Error> + Send + Sync>;

/// An edit and where it stands: pending until made or refused (a world's miss is pending too, picked again), its
/// line, what it read and left (JSON objects, none until made), the world it was posted to (none for none), and its
/// op.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub request_id: String,
    pub status: String,
    pub line: Option<String>,
    pub before: Option<String>,
    pub after: Option<String>,
    pub world: Option<i32>,
    pub realm: String,
    pub character: String,
    pub op: String,
    pub issuer: String,
    pub at_ms: i64,
}

impl Outcome {
    pub fn done(&self) -> bool {
        self.status == "applied" || self.status == "refused"
    }

    /// What the edit read, as an object; none until made.
    pub fn before_object(&self) -> Result<Option<Value>, json::Malformed> {
        self.before.as_deref().map(json::read).transpose()
    }

    /// What the edit left, as an object; none until made.
    pub fn after_object(&self) -> Result<Option<Value>, json::Malformed> {
        self.after.as_deref().map(json::read).transpose()
    }

    /// The edit asked for, as an object.
    pub fn op_object(&self) -> Result<Value, json::Malformed> {
        json::read(&self.op)
    }
}

/// An outcome the staff channel is owed: the edit made by `issuer` of `group`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Posted {
    pub issuer: String,
    pub group: i32,
    pub text: String,
}

pub struct StaffEdits {
    accounts: Arc<Accounts>,
    db: Database,
    realms: Realms,
}

/// Where a character is, as the locks taken found it.
struct Place {
    account: i64,
    character: i64,
    realm: String,
    world: Option<i32>,
    epoch: i64,
    holder: i64,
    world_realm: i32,
    world_live: bool,
    takes_edits: bool,
}

/// The issuer's group now (their stored rank, a player's while banned; none once their user is deleted), and the
/// target's user and rank.
struct Ranks {
    issuer: Option<i32>,
    target_user: i64,
    target: i32,
}

const OUTCOME: &str = "SELECT e.request_id, e.status, e.result, e.before::text, e.after::text, e.world, r.name, a.username, e.op::text, e.issuer_name, (extract(epoch FROM e.created_at) * 1000)::bigint FROM staff_edits e JOIN characters ch ON ch.id = e.character_id JOIN accounts a ON a.id = ch.account_id JOIN realms r ON r.id = ch.realm WHERE e.request_id = ?::uuid";

impl StaffEdits {
    /// `realms`: each realm's rules for an edit of a stored character, its first world's conf and definitions.
    pub fn new(accounts: Arc<Accounts>, realms: Realms) -> StaffEdits {
        let db = accounts.deployment().db().clone();
        StaffEdits { accounts, db, realms }
    }

    pub(crate) fn database(&self) -> &Database {
        &self.db
    }

    /// `edit` of the character `name` in `realm`, by `staff`, its id `request_id` the page's: made, refused or
    /// posted; asked again with the same id, the outcome it had.
    pub fn submit(
        &self,
        staff: &StaffActor,
        request_id: Option<&str>,
        name: &str,
        realm: &str,
        edit: &StaffEdit,
    ) -> Result<Option<Outcome>, Error> {
        let id = uuid(request_id)?;
        // A realm no world of this deployment's config plays has no rules to edit its stored characters by: refused
        // here, so no such edit is ever stored.
        let _ = (self.realms)(realm)?;
        let mut after = Vec::new();
        let o = accounts::tx(&self.db, |c| {
            after.clear();
            if let Some(known) = read(c, &id)? {
                return mine(c, staff, &id, known).map(Some);
            }
            let Some(stored) = self.group_now(c, staff.user_id())? else {
                return Err(Refused::new(Refusal::Denied, "no such staff member").into());
            };
            // The stricter of the stored rank, a player's while banned, and the session's group.
            let rank = stored.max(staff.group());
            if let Some(no) = staff_edit::not_allowed(&staff_rule_rows::read_in(c)?, staff.name(), rank, edit)? {
                return Err(Refused::new(Refusal::Forbidden, no).into());
            }
            let found = c.query(
                "SELECT a.id, ch.id, u.id, u.rank FROM accounts a JOIN characters ch ON ch.account_id = a.id JOIN realms r ON r.id = ch.realm JOIN users u ON u.id = a.user_id WHERE lower(a.username) = lower(?) AND r.name = ? FOR SHARE OF u",
                &[P::str(name), P::str(realm)],
            )?;
            let Some(rs) = found.first() else {
                return Err(Refused::new(Refusal::NotFound, format!("no character of {name} in {realm}")).into());
            };
            let account = get::long(rs, 1)?;
            let character = get::long(rs, 2)?;
            let target_user = get::long(rs, 3)?;
            let target_rank = get::int(rs, 4)?;
            // The commands' rank test (Moderator.java:1289, SuperModerator.java:185, Admins.java:3263) on the stored
            // rank, the user standing for the player: a staff member's own characters are never out of reach.
            if let Some(no) = staff_edit::outranked(rank, target_user == staff.user_id(), target_rank) {
                return Err(Refused::new(Refusal::Forbidden, no).into());
            }
            if c.update(
                "INSERT INTO staff_edits (request_id, character_id, account_id, issuer_user, issuer_name, issuer_group, op, status) VALUES (?::uuid, ?, ?, ?, ?, ?, ?::jsonb, 'pending') ON CONFLICT (request_id) DO NOTHING",
                &[
                    P::str(&id),
                    P::Long(character),
                    P::Long(account),
                    P::Long(staff.user_id()),
                    P::str(staff.name()),
                    P::Int(rank),
                    P::str(&edit.json()),
                ],
            )? == 0
            {
                return match read(c, &id)? {
                    Some(k) => mine(c, staff, &id, k).map(Some),
                    None => Ok(None),
                };
            }
            self.pick(c, &id, &mut after)?;
            read(c, &id)
        })?;
        self.accounts.flush(after)?;
        Ok(o)
    }

    /// The edit `request_id` as it stands, the asker's alone; none for none.
    pub fn outcome(&self, staff: &StaffActor, request_id: Option<&str>) -> Result<Option<Outcome>, Error> {
        let id = uuid(request_id)?;
        accounts::snapshot(&self.db, |c| match read(c, &id)? {
            None => Ok(None),
            Some(o) => mine(c, staff, &id, o).map(Some),
        })
    }

    /// The edit `request_id` as it stands; none for none (StaffEdits.java:177, which nothing in the crate reads).
    #[allow(dead_code)]
    pub(crate) fn outcome_of(&self, request_id: Option<&str>) -> Result<Option<Outcome>, Error> {
        let id = uuid(request_id)?;
        accounts::snapshot(&self.db, |c| read(c, &id))
    }

    /// The open edits due a look, each picked again where its character is ([`StaffEdits::settle`]): a miss past its
    /// wait, and a post whose session has moved on since, or that has gone unanswered past [`REPOST_MS`]; with
    /// `account` that account's alone, whatever their times. Each edit's look is its own: one that fails is logged to
    /// `log` and refused when it fails on its own data ([`permanent`]), else looked at again after a wait that
    /// doubles with each failure in a row ([`RETRY_MS`] to [`MOST_BACKOFF_MS`]). An edit failing waits behind none and
    /// holds up none: those that have failed least come first. Fails only when the database cannot be reached to
    /// record a failure. How many were looked at.
    pub fn sweep(&self, account: Option<i64>, log: &dyn Fn(&str)) -> Result<usize, Error> {
        let due = accounts::snapshot(&self.db, |c| {
            let mut out = Vec::new();
            for rs in c.query(
                "SELECT e.request_id FROM staff_edits e JOIN characters ch ON ch.id = e.character_id LEFT JOIN game_sessions s ON s.account_id = ch.account_id AND s.realm = ch.realm WHERE e.status IN ('pending', 'missed') AND (? OR e.account_id = ?) AND (e.failures = 0 OR coalesce(e.retry_at, now()) <= now()) AND (NOT ? OR e.status = 'missed' AND coalesce(e.retry_at, e.updated_at) <= now() OR e.status = 'pending' AND (s.world IS DISTINCT FROM e.world OR s.epoch IS DISTINCT FROM e.epoch OR ch.holder IS DISTINCT FROM e.epoch OR e.updated_at < now() - make_interval(secs => ?))) ORDER BY e.failures, e.created_at LIMIT 200",
                &[
                    P::Bool(account.is_none()),
                    P::Long(account.unwrap_or(0)),
                    P::Bool(account.is_none()),
                    P::Double(REPOST_MS as f64 / 1000.0),
                ],
            )? {
                out.push(get::opt_uuid(&rs, 1)?.unwrap_or_default());
            }
            Ok(out)
        })?;
        for id in &due {
            match self.settle(id) {
                Ok(()) => {}
                Err(e) if runtime(&e) => self.failed(id, &e, log)?,
                Err(e) => return Err(e),
            }
        }
        Ok(due.len())
    }

    /// The look at the open edit `id` that failed with `e`, recorded: refused with a terse reason when the failure is
    /// its own data's and no world can have made it ([`StaffEdits::refuse_unmade`]), else its wait before the next
    /// look doubled.
    fn failed(&self, id: &str, e: &Error, log: &dyn Fn(&str)) -> Result<(), Error> {
        let permanent = permanent(e);
        log(&format!(
            "staff edits: edit {id}{}{}",
            if permanent { " refused: " } else { " to be tried again: " },
            java_string(e)
        ));
        if permanent {
            let line = format!("not made: {}", terse(e));
            match accounts::tx(&self.db, |c| self.refuse_unmade(c, id, &line)) {
                Ok(true) => return Ok(()),
                Ok(false) => {}
                Err(again) if runtime(&again) => {
                    log(&format!("staff edits: edit {id} could not be refused: {}", java_string(&again)));
                }
                Err(again) => return Err(again),
            }
        }
        accounts::tx(&self.db, |c| {
            c.update(
                "UPDATE staff_edits SET failures = failures + 1, retry_at = now() + make_interval(secs => least(?, ? * power(2, least(failures, 16)))) WHERE request_id = ?::uuid AND status IN ('pending', 'missed')",
                &[P::Double(MOST_BACKOFF_MS as f64 / 1000.0), P::Double(RETRY_MS as f64 / 1000.0), P::str(id)],
            )?;
            Ok(())
        })
    }

    /// The open edit `id` refused with `line`, under the locks in the deployment's order, unless its last post went
    /// to the session that still holds the character at the epoch posted: that world may have made it, and its save
    /// would store the edit with no mark to take. False, and nothing written, then.
    fn refuse_unmade(&self, c: &mut Conn, id: &str, line: &str) -> Result<bool, Error> {
        let found = c.query(
            "SELECT account_id, character_id FROM staff_edits WHERE request_id = ?::uuid AND status IN ('pending', 'missed')",
            &[P::str(id)],
        )?;
        let Some(rs) = found.first() else {
            return Ok(true);
        };
        let account = get::long(rs, 1)?;
        let character = get::long(rs, 2)?;
        let at = self.place(c, account, character)?;
        let found = c.query(
            "SELECT status, world, epoch FROM staff_edits WHERE request_id = ?::uuid FOR UPDATE",
            &[P::str(id)],
        )?;
        let rs = first(&found)?;
        let status = get::string(rs, 1)?;
        if status != "pending" && status != "missed" {
            return Ok(true);
        }
        if may_be_made(c, &at, get::opt_int(rs, 2)?, get::opt_long(rs, 3)?.unwrap_or(0))? {
            return Ok(false);
        }
        refuse(c, id, line)?;
        Ok(true)
    }

    /// The open edit `id` looked at again under its session's and its character's locks ([`StaffEdits::pick`]).
    pub fn settle(&self, id: &str) -> Result<(), Error> {
        let mut after = Vec::new();
        accounts::tx(&self.db, |c| {
            after.clear();
            self.pick(c, id, &mut after)
        })?;
        self.accounts.flush(after)
    }

    /// The open edit `id` made where its character is, under the locks in the deployment's order: the issuer's and
    /// the target's users', its session's, its character's, then the edit's own row. Still posted to a session that
    /// holds the character at the epoch posted to, it waits for that world's answer, posted again past
    /// [`REPOST_MS`]. Otherwise it takes a new path or attempt, and the issuer's capability, rank and ban and the
    /// target's rank are checked again as they stand: an edit they no longer allow is refused, or, where its last
    /// post's world may yet store it ([`may_be_made`]), waits until that session ends. Then: with no world of the
    /// character's realm holding it, the stored row is edited here; held by a live world of the realm at the epoch the
    /// character's holder names, the edit is posted there at a new attempt, which no answer to an earlier attempt can
    /// mark; held while its holder is not that epoch (a final save committed, its session not yet released) or by a
    /// world not answering, it waits [`RETRY_MS`] and is picked again. A world whose jar takes no staff edits has the
    /// edit refused.
    fn pick(&self, c: &mut Conn, id: &str, after: &mut Vec<Message>) -> Result<(), Error> {
        let found = c.query(
            "SELECT account_id, character_id, issuer_user FROM staff_edits WHERE request_id = ?::uuid AND status IN ('pending', 'missed')",
            &[P::str(id)],
        )?;
        let Some(rs) = found.first() else {
            return Ok(());
        };
        let account = get::long(rs, 1)?;
        let character = get::long(rs, 2)?;
        let issuer_user = get::opt_long(rs, 3)?;
        let ranks = self.ranks(c, issuer_user, account)?;
        let at = self.place(c, account, character)?;
        let found = c.query(
            "SELECT status, world, epoch, attempt, op::text, issuer_name, issuer_group, (extract(epoch FROM now() - updated_at) * 1000)::bigint FROM staff_edits WHERE request_id = ?::uuid FOR UPDATE",
            &[P::str(id)],
        )?;
        let rs = first(&found)?;
        let status = get::string(rs, 1)?;
        let world = get::opt_int(rs, 2)?;
        let epoch = get::opt_long(rs, 3)?.unwrap_or(0);
        let attempt = get::int(rs, 4)?;
        let op = get::string(rs, 5)?;
        let issuer = get::string(rs, 6)?;
        let mut group = get::int(rs, 7)?;
        let updated_ago_ms = get::long(rs, 8)?;
        if status != "pending" && status != "missed" {
            return Ok(());
        }
        let edit = StaffEdit::of(&map(&op)?)?;
        let may_be_made = may_be_made(c, &at, world, epoch)?;
        if status == "pending" && may_be_made {
            if updated_ago_ms >= REPOST_MS {
                self.post(c, id, attempt, &at, &issuer, group, issuer_user, &edit, after)?;
            }
            return Ok(());
        }
        // The stricter of the group the edit was asked with and the issuer's stored rank now, a player's while banned.
        group = match ranks.issuer {
            None => staff_rules::USER,
            Some(i) => group.max(i),
        };
        let mut no = match ranks.issuer {
            None => Some(format!("{issuer}'s user is gone")),
            Some(_) => staff_edit::not_allowed(&staff_rule_rows::read_in(c)?, &issuer, group, &edit)?,
        };
        if no.is_none() {
            no = staff_edit::outranked(group, issuer_user == Some(ranks.target_user), ranks.target).map(str::to_string);
        }
        if let Some(no) = no {
            if may_be_made {
                wait_again(c, id)?;
            } else {
                refuse(c, id, &no)?;
            }
            return Ok(());
        }
        if !held(c, &at)? {
            self.stored(c, id, attempt + 1, &at, &edit)?;
        } else if at.holder == at.epoch && at.world_live {
            if !at.takes_edits {
                refuse(
                    c,
                    id,
                    &format!(
                        "world {} takes no staff edits until it restarts",
                        at.world.map_or("null".to_string(), |w| w.to_string())
                    ),
                )?;
                return Ok(());
            }
            self.post(c, id, attempt + 1, &at, &issuer, group, issuer_user, &edit, after)?;
        } else {
            wait_again(c, id)?;
        }
        Ok(())
    }

    /// [`Ranks`] read on the issuer's and the target's user rows, locked `FOR SHARE` in id order, as
    /// [`StaffEdits::submit`] reads them. Thrown, for a later look, when the account moved to another user
    /// meanwhile.
    fn ranks(&self, c: &mut Conn, issuer_user: Option<i64>, account: i64) -> Result<Ranks, Error> {
        let target_user = target_user(c, account)?;
        let mut issuer = None;
        let mut target = staff_rules::USER;
        for rs in c.query(
            "SELECT id, rank, banned_until_ms FROM users WHERE id = ? OR id = ? ORDER BY id FOR SHARE",
            &[P::Long(issuer_user.unwrap_or(target_user)), P::Long(target_user)],
        )? {
            let id = get::long(&rs, 1)?;
            if issuer_user == Some(id) {
                issuer = Some(if self.accounts.banned_now(get::long(&rs, 3)?) {
                    staff_rules::USER
                } else {
                    get::int(&rs, 2)?
                });
            }
            if id == target_user {
                target = get::int(&rs, 2)?;
            }
        }
        if self::target_user(c, account)? != target_user {
            return Err(Fault::illegal_state(format!(
                "account {account} moved to another user while its edit was looked at"
            ))
            .into());
        }
        Ok(Ranks { issuer, target_user, target })
    }

    /// The user's group as their row, locked `FOR SHARE`, stands: their rank, a player's while banned; none for
    /// none.
    fn group_now(&self, c: &mut Conn, user: i64) -> Result<Option<i32>, Error> {
        let found = c.query("SELECT rank, banned_until_ms FROM users WHERE id = ? FOR SHARE", &[P::Long(user)])?;
        match found.first() {
            None => Ok(None),
            Some(rs) => {
                Ok(Some(if self.accounts.banned_now(get::long(rs, 2)?) { staff_rules::USER } else { get::int(rs, 1)? }))
            }
        }
    }

    /// The character's session (its realm's) and row locked, in that order, and where it is.
    fn place(&self, c: &mut Conn, account: i64, character: i64) -> Result<Place, Error> {
        c.update(
            "INSERT INTO game_sessions (account_id, realm) SELECT account_id, realm FROM characters WHERE id = ? ON CONFLICT DO NOTHING",
            &[P::Long(character)],
        )?;
        let found = c.query(
            "SELECT s.world, s.instance, s.epoch FROM game_sessions s JOIN characters ch ON ch.account_id = s.account_id AND ch.realm = s.realm WHERE ch.id = ? FOR UPDATE OF s",
            &[P::Long(character)],
        )?;
        let rs = first(&found)?;
        let world = get::opt_int(rs, 1)?;
        let instance = get::opt_long(rs, 2)?.unwrap_or(0);
        let epoch = get::opt_long(rs, 3)?.unwrap_or(0);
        let found = c.query(
            "SELECT ch.holder, r.name FROM characters ch JOIN realms r ON r.id = ch.realm WHERE ch.id = ? FOR UPDATE OF ch",
            &[P::Long(character)],
        )?;
        let rs = first(&found)?;
        let holder = get::opt_long(rs, 1)?.unwrap_or(0);
        let realm = get::string(rs, 2)?;
        let mut world_realm = -1;
        let mut live = false;
        let mut takes = false;
        if let Some(number) = world {
            let found = c.query(
                "SELECT realm, up AND instance = ? AND heartbeat > now() - make_interval(secs => ?), staff_edits IS NOT DISTINCT FROM instance FROM worlds WHERE number = ?",
                &[
                    P::Long(instance),
                    P::Double(self.accounts.deployment().expiry().as_millis() as i64 as f64 / 1000.0),
                    P::Int(number),
                ],
            )?;
            if let Some(rs) = found.first() {
                world_realm = i32::from(get::short(rs, 1)?);
                live = get::bool(rs, 2)?;
                takes = get::bool(rs, 3)?;
            }
        }
        Ok(Place { account, character, realm, world, epoch, holder, world_realm, world_live: live, takes_edits: takes })
    }

    /// The edit made to the stored row of a character no world of its realm holds, here, at `attempt`: only while
    /// the character's row is held by no session (its holder 0). The save sequence moves on, so a login that read the
    /// character before reads it again at its claim; and as a stored item's change outside a save moves it on
    /// (`PgCharacterStore.unheld`), a session no world holds has its epoch moved on and its resume token dropped with
    /// the write. A session a world of another realm holds is left as it is: that world holds its own character by
    /// it.
    fn stored(&self, c: &mut Conn, id: &str, attempt: i32, at: &Place, edit: &StaffEdit) -> Result<(), Error> {
        if at.holder != 0 {
            return refuse(c, id, "the character's row is held by a session that is not live");
        }
        let Some(row) = pg_character_store::read_stored(c, at.character, self.accounts.keys())? else {
            return refuse(c, id, "the character's stored row could not be read");
        };
        let rules = (self.realms)(&at.realm)?;
        let r = match rules.apply(&row.row, edit)? {
            Ok(applied) => applied,
            Err(refused) => return refuse(c, id, &refused),
        };
        pg_character_store::write_stored(c, self.accounts.keys(), &row, &r.next)?;
        c.update(
            "UPDATE game_sessions s SET epoch = epoch + 1, token_hash = NULL FROM characters ch WHERE ch.id = ? AND s.account_id = ch.account_id AND s.realm = ch.realm AND s.world IS NULL",
            &[P::Long(at.character)],
        )?;
        c.update(
            "UPDATE staff_edits SET status = 'pending', attempt = ?, world = NULL, epoch = NULL WHERE request_id = ?::uuid",
            &[P::Int(attempt), P::str(id)],
        )?;
        if !staff_edit_rows::made(c, 0, id, &r.before, &r.after, &r.line)? {
            return Err(Fault::illegal_state(format!("staff edit {id} moved while its row was locked")).into());
        }
        Ok(())
    }

    /// The edit posted to the world holding the character, for its player at the session's epoch, at `attempt`.
    #[allow(clippy::too_many_arguments)]
    fn post(
        &self,
        c: &mut Conn,
        id: &str,
        attempt: i32,
        at: &Place,
        issuer: &str,
        group: i32,
        issuer_user: Option<i64>,
        edit: &StaffEdit,
        after: &mut Vec<Message>,
    ) -> Result<(), Error> {
        let found = c.query("SELECT username, user_id FROM accounts WHERE id = ?", &[P::Long(at.account)])?;
        let rs = first(&found)?;
        let username = get::string(rs, 1)?;
        let target_user = get::long(rs, 2)?;
        // `setInt` of a world unboxed: a post is made only where a world holds the session.
        let world = at.world.ok_or_else(Fault::null_pointer)?;
        c.update(
            "UPDATE staff_edits SET status = 'pending', attempt = ?, world = ?, epoch = ?, retry_at = NULL, failures = 0, updated_at = now() WHERE request_id = ?::uuid",
            &[P::Int(attempt), P::Int(world), P::Long(at.epoch), P::str(id)],
        )?;
        let order = CharacterEdit {
            request_id: id.to_string(),
            attempt,
            world,
            epoch: at.epoch,
            character_id: at.character,
            username,
            issuer_name: issuer.to_string(),
            issuer_group: group,
            own: issuer_user == Some(target_user),
            edit: edit.clone(),
        };
        let body = wire::staff(&Staff { realm: String::new(), order: StaffOrder::CharacterEdit(order) })?;
        self.accounts.within(c, after, Message::of(world, wire::STAFF, body))?;
        Ok(())
    }

    /// The outcomes the staff channel is owed, each claimed once: an edit made, as its line; one refused is claimed
    /// with nothing to post.
    pub fn owed(&self) -> Result<Vec<Posted>, Error> {
        accounts::tx(&self.db, |c| {
            let mut out = Vec::new();
            for rs in c.query(
                "UPDATE staff_edits e SET posted = true FROM characters ch, accounts a, realms r WHERE e.request_id IN (SELECT request_id FROM staff_edits WHERE NOT posted AND status IN ('applied', 'refused') ORDER BY created_at LIMIT 50 FOR UPDATE SKIP LOCKED) AND ch.id = e.character_id AND a.id = ch.account_id AND r.id = ch.realm RETURNING e.status, e.issuer_name, e.issuer_group, e.result, a.username, r.name",
                &[],
            )? {
                if get::string(&rs, 1)? == "applied" {
                    out.push(Posted {
                        issuer: get::string(&rs, 2)?,
                        group: get::int(&rs, 3)?,
                        text: format!(
                            "{} ({}): {}",
                            get::string(&rs, 5)?,
                            get::string(&rs, 6)?,
                            get::opt_string(&rs, 4)?.unwrap_or_else(|| "null".to_string())
                        ),
                    });
                }
            }
            Ok(out)
        })
    }
}

/// `rs.next()` read without its answer: the row the statement's locks guarantee.
fn first(rows: &[tokio_postgres::Row]) -> Result<&tokio_postgres::Row, Error> {
    rows.first().ok_or_else(|| {
        Error::Sql(fastrsc_backbone::sql::SqlError::new(
            Some("24000"),
            "ResultSet not positioned properly, perhaps you need to call next.",
        ))
    })
}

/// `known`, an edit asked for again: the asker's alone.
fn mine(c: &mut Conn, staff: &StaffActor, id: &str, known: Outcome) -> Result<Outcome, Error> {
    let found = c.query("SELECT issuer_user FROM staff_edits WHERE request_id = ?::uuid", &[P::str(id)])?;
    if let Some(rs) = found.first() {
        // `getLong` of a null is 0.
        if get::opt_long(rs, 1)?.unwrap_or(0) != staff.user_id() {
            return Err(Refused::new(Refusal::Rules, "that edit id is another staff member's").into());
        }
    }
    Ok(known)
}

fn read(c: &mut Conn, id: &str) -> Result<Option<Outcome>, Error> {
    let found = c.query(OUTCOME, &[P::str(id)])?;
    let Some(rs) = found.first() else {
        return Ok(None);
    };
    let status = get::string(rs, 2)?;
    Ok(Some(Outcome {
        request_id: get::opt_uuid(rs, 1)?.unwrap_or_default(),
        status: if status == "missed" { "pending".to_string() } else { status },
        line: get::opt_string(rs, 3)?,
        before: get::opt_string(rs, 4)?,
        after: get::opt_string(rs, 5)?,
        world: get::opt_int(rs, 6)?,
        realm: get::string(rs, 7)?,
        character: get::string(rs, 8)?,
        op: get::string(rs, 9)?,
        issuer: get::string(rs, 10)?,
        at_ms: get::long(rs, 11)?,
    }))
}

/// Whether `e` is a failure of the edit's own data, which no later look mends: a refusal, a value out of range or
/// malformed, a string too long for the bus, a statement the database refused for its data.
pub fn permanent(e: &Error) -> bool {
    match e {
        Error::Refused(_) => true,
        Error::Thrown(f) => matches!(
            f.exception,
            "java.lang.IllegalArgumentException"
                | "java.lang.NumberFormatException"
                | crate::login_history_reads::BAD_CURSOR
                | MALFORMED
                | "java.io.UTFDataFormatException"
        ),
        Error::Sql(_) | Error::Store(_) => e.sql_state().is_some_and(|s| s.starts_with("22")),
        Error::Hosted(_) => false,
    }
}

/// Whether `catch (RuntimeException e)` takes `e`: everything but a programming bug's `Error`.
pub(crate) fn runtime(e: &Error) -> bool {
    !matches!(e, Error::Thrown(f) if !f.is_runtime())
}

/// `e.toString()` as the Java class's log lines write it.
pub(crate) fn java_string(e: &Error) -> String {
    match e {
        Error::Refused(r) => format!("fastrsc.backbone.admin.Accounts$Refused: {}", r.message()),
        Error::Sql(s) => format!("fastrsc.backbone.Database$DatabaseException: {}", s.message),
        Error::Store(s) => format!("{}: {s}", s.exception()),
        Error::Thrown(f) => f.to_string(),
        Error::Hosted(h) => format!("fastrsc.backbone.admin.HostedRefused: {}", h.message()),
    }
}

/// `e`'s reason in a few words: the innermost message, at most 200 characters.
fn terse(e: &Error) -> String {
    let m = match e {
        Error::Refused(r) => r.message().to_string(),
        Error::Sql(s) => s.message.clone(),
        Error::Store(s) => s.to_string(),
        Error::Thrown(f) => match &f.message {
            Some(m) => m.clone(),
            None => f.exception.rsplit(['.', '$']).next().unwrap_or(f.exception).to_string(),
        },
        Error::Hosted(h) => h.message().to_string(),
    };
    let units: Vec<u16> = m.encode_utf16().collect();
    if units.len() > 200 { String::from_utf16_lossy(&units[..200]) } else { m }
}

/// Whether a world may have made an edit last posted to `world` at `epoch` whose save has not yet stored it: the
/// session that holds the character is still that one, at that epoch, as its holder.
fn may_be_made(c: &mut Conn, at: &Place, world: Option<i32>, epoch: i64) -> Result<bool, Error> {
    Ok(world.is_some() && held(c, at)? && at.world == world && at.epoch == epoch && at.holder == epoch)
}

/// Whether a session of a world of the character's realm, or of a world no longer known, holds the character.
fn held(c: &mut Conn, at: &Place) -> Result<bool, Error> {
    Ok(at.world.is_some() && (at.world_realm == -1 || at.world_realm == i32::from(realm_id(c, &at.realm)?)))
}

/// The open edit `id` missed, to be picked again after [`RETRY_MS`].
fn wait_again(c: &mut Conn, id: &str) -> Result<(), Error> {
    c.update(
        "UPDATE staff_edits SET status = 'missed', retry_at = now() + make_interval(secs => ?), failures = 0, updated_at = now() WHERE request_id = ?::uuid",
        &[P::Double(RETRY_MS as f64 / 1000.0), P::str(id)],
    )?;
    Ok(())
}

fn target_user(c: &mut Conn, account: i64) -> Result<i64, Error> {
    let found = c.query("SELECT user_id FROM accounts WHERE id = ?", &[P::Long(account)])?;
    Ok(get::long(first(&found)?, 1)?)
}

fn realm_id(c: &mut Conn, realm: &str) -> Result<i16, Error> {
    Ok(pg_character_store::realm_id(c, realm)?)
}

fn refuse(c: &mut Conn, id: &str, line: &str) -> Result<(), Error> {
    c.update(
        "UPDATE staff_edits SET status = 'refused', result = ?, retry_at = NULL, updated_at = now() WHERE request_id = ?::uuid AND status IN ('pending', 'missed')",
        &[P::str(line), P::str(id)],
    )?;
    Ok(())
}

/// The admin module's JSON value as the server's `Json` holds one, which `StaffEdit.of` reads: a map is a `HashMap`.
fn server_value(v: &Value) -> server_json::Value {
    match v {
        Value::Null => server_json::Value::Null,
        Value::Bool(b) => server_json::Value::Bool(*b),
        Value::Long(l) => server_json::Value::Long(*l),
        Value::Double(d) => server_json::Value::Double(*d),
        Value::Str(s) => server_json::Value::Str(s.clone()),
        Value::List(l) => server_json::Value::Array(l.iter().map(server_value).collect()),
        Value::Map(m) => server_json::Value::Object(server_object(m)),
    }
}

fn server_object(m: &[(String, Value)]) -> server_json::Object {
    let mut o = server_json::Object::new();
    for (k, v) in m {
        o.put(k.clone(), server_value(v));
    }
    o
}

/// `Json.read` failing as the Java class's `Json.Malformed`.
fn malformed(e: json::Malformed) -> Fault {
    Fault::new(Kind::Runtime, MALFORMED, Some(e.message))
}

fn map(text: &str) -> Result<server_json::Object, Error> {
    match json::read(text).map_err(malformed)? {
        Value::Map(m) => Ok(server_object(&m)),
        _ => Err(Fault::illegal_argument("an edit is an object").into()),
    }
}

/// An edit's id as the page drew it: a UUID, lower case.
pub fn uuid(request_id: Option<&str>) -> Result<String, Error> {
    request_id
        .and_then(uuid_from_string)
        .map(|(most, least)| uuid_text(most, least))
        .ok_or_else(|| Refused::new(Refusal::Rules, "an edit's id is a UUID").into())
}

/// `UUID.fromString`'s bits, none where it throws.
fn uuid_from_string(name: &str) -> Option<(i64, i64)> {
    let units: Vec<u16> = name.encode_utf16().collect();
    if units.len() == 36 && units[8] == 0x2d && units[13] == 0x2d && units[18] == 0x2d && units[23] == 0x2d {
        let nibbles = |pos: usize| -> i64 {
            let ch = &units[pos..pos + 4];
            if ch.iter().any(|c| *c > 0xff) {
                return -1;
            }
            let n =
                |c: u16| (c as u8 as char).to_digit(16).filter(|_| (c as u8).is_ascii_hexdigit()).map_or(-1, i64::from);
            let (a, b, c, d) = (n(ch[0]), n(ch[1]), n(ch[2]), n(ch[3]));
            // `ns[ch1] << 12 | …` of bytes, -1 for a character that is no hex digit: negative where any is.
            a << 12 | b << 8 | c << 4 | d
        };
        let parts = [0, 4, 9, 14, 19, 24, 28, 32].map(nibbles);
        if parts.iter().fold(0, |x, p| x | p) >= 0 {
            return Some((
                parts[0] << 48 | parts[1] << 32 | parts[2] << 16 | parts[3],
                parts[4] << 48 | parts[5] << 32 | parts[6] << 16 | parts[7],
            ));
        }
    }
    // `fromString1`.
    if units.len() > 36 {
        return None;
    }
    let dashes: Vec<usize> = name.match_indices('-').map(|(i, _)| i).collect();
    if dashes.len() != 4 {
        return None;
    }
    let (d1, d2, d3, d4) = (dashes[0], dashes[1], dashes[2], dashes[3]);
    let hex = |s: &str| fastrsc_java::number::parse_long(s, 16).ok();
    let mut most = hex(&name[..d1])? & 0xffff_ffff;
    most <<= 16;
    most |= hex(&name[d1 + 1..d2])? & 0xffff;
    most <<= 16;
    most |= hex(&name[d2 + 1..d3])? & 0xffff;
    let mut least = hex(&name[d3 + 1..d4])? & 0xffff;
    least <<= 48;
    least |= hex(&name[d4 + 1..])? & 0xffff_ffff_ffff;
    Some((most, least))
}

/// `UUID.toString`.
fn uuid_text(most: i64, least: i64) -> String {
    let (m, l) = (most as u64, least as u64);
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        m >> 32,
        (m >> 16) & 0xffff,
        m & 0xffff,
        l >> 48,
        l & 0xffff_ffff_ffff
    )
}

/// `json`, the page's edit, as an edit; refused when it is none.
pub fn edit(json: &str) -> Result<StaffEdit, Error> {
    let o = match json::read(json) {
        Err(e) => return Err(Refused::new(Refusal::Rules, e.message).into()),
        Ok(Value::Map(m)) => server_object(&m),
        Ok(_) => return Err(Refused::new(Refusal::Rules, "an edit is an object").into()),
    };
    StaffEdit::of(&o).map_err(|f| match f.exception {
        "java.lang.IllegalArgumentException" | "java.lang.NumberFormatException" => {
            Refused::new(Refusal::Rules, f.message.unwrap_or_else(|| "null".to_string())).into()
        }
        _ => f.into(),
    })
}
