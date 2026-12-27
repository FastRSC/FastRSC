//! `fastrsc.backbone.importer.Importer`: upstream accounts into fastrsc's schema (design §9), one transaction each: a
//! new account under the name the importer was handed, its rank the `group` hook's answer, its character in the realm
//! the policy names, the socials, the former names, what the policy carries over, and the provenance row. Every
//! account handed over leaves an `imports` row, imported or refused, with the source server, the upstream account and
//! the export's timestamp.
//!
//! The design's rules (§9), fixed here rather than asked:
//! - Once per source character, ever. A second import of the same (source server, upstream account) is refused at
//!   "repeat"; `imports_once` holds it against two imports at once.
//! - The source's bans, mutes and offences are ignored. They are recorded as provenance and nothing more: the account
//!   has no ban (`banned_until_ms` 0) and no mute, as the cache's mutes (`mute_expires`, `global_mute`,
//!   `shadow_mute`, Player.java:1351-1374), the user's flags, are not carried.
//! - The name is the importer's choice, by default the old one. It must pass registration's rules for the realm's
//!   conf, upstream's reserved names among them, and be free across the deployment; a taken or refused name is
//!   answered at "name" and the chooser is asked again ([`NameChooser`]), so a reserved old name ("Mod Bob") forces a
//!   new one.
//! - Clans start empty. The account's `clan_players` row is kept aside and named in the report; the character is in
//!   no clan.

use crate::import_policy::{self, Candidate, GroupDecision, ImportPolicy, MarketDecision, Sanctions};
use crate::import_report::{Entry, ImportReport, Outcome};
use crate::name_chooser::NameChooser;
use crate::upstream_account::{FormerName, Row, Security, Tables, UpstreamAccount, Value};
use crate::upstream_schema::{self, NO_SKILL_ROW, SourceError, UpstreamSchema};
use fastrsc_backbone::Deployment;
use fastrsc_backbone::bus::{EVERY_WORLD, Message};
use fastrsc_backbone::database::Database;
use fastrsc_backbone::social::wire;
use fastrsc_backbone::sql::{Conn, Failure, P, SqlError, get};
use fastrsc_backbone::store::{CacheKeys, auction_ops, pg_character_store};
use fastrsc_java::string::{equals_ignore_case, is_blank, length, to_lower_case, trim};
use fastrsc_server::market::auction_store::{Answer, Auction, Claim};
use fastrsc_server::model::player::player;
use fastrsc_server::model::player::player_cache::CacheValue;
use fastrsc_server::persist::StoreError;
use fastrsc_server::persist::character_row::{
    Appearance, CacheMap, CharacterRow, Counts, Friend, Ignore, IronMan, JavaKey, Preset, Settings, Slot,
};
use fastrsc_server::persist::character_store::{Flag, SecurityChange};
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::Arc;

/// What an import fails with, past the account it refuses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// The source database's own failure (`SQLException`).
    Source(SourceError),
    /// The deployment's database (`Database.DatabaseException`), or another failure of its store.
    Database(StoreError),
    IllegalState(String),
    IllegalArgument(String),
    /// `NumberFormatException` and any other `RuntimeException`.
    Runtime(String),
    /// `IOException`: a file of the import's own that could not be written or removed.
    Io(String),
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImportError::Source(e) => f.write_str(&e.message),
            ImportError::Database(e) => write!(f, "{e}"),
            ImportError::IllegalState(m)
            | ImportError::IllegalArgument(m)
            | ImportError::Runtime(m)
            | ImportError::Io(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for ImportError {}

impl From<StoreError> for ImportError {
    fn from(e: StoreError) -> ImportError {
        ImportError::Database(e)
    }
}

impl From<SourceError> for ImportError {
    fn from(e: SourceError) -> ImportError {
        ImportError::Source(e)
    }
}

impl From<upstream_schema::Failure> for ImportError {
    fn from(e: upstream_schema::Failure) -> ImportError {
        match e {
            upstream_schema::Failure::Sql(e) => ImportError::Source(e),
            upstream_schema::Failure::IllegalState(m) => ImportError::IllegalState(m),
            upstream_schema::Failure::Unreadable(m) | upstream_schema::Failure::Runtime(m) => ImportError::Runtime(m),
        }
    }
}

/// Where an account comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub kind: String,
    pub server: String,
    pub exported_at: i64,
    pub signed: bool,
    pub sanctions: Option<Sanctions>,
}

impl Source {
    /// An upstream database read at `read_at`: its players rows hold the bans and mutes.
    pub fn database(server: &str, read_at: i64) -> Source {
        Source {
            kind: "database".to_string(),
            server: server.to_string(),
            exported_at: read_at,
            signed: false,
            sanctions: None,
        }
    }

    /// The website's export: its players row has the bans, mutes and offences reset to 0
    /// (PlayerExportService.php:188), so they come from metadata.txt.
    pub fn website_export(server: &str, timestamp: i64, metadata: Sanctions) -> Source {
        Source {
            kind: "website-export".to_string(),
            server: server.to_string(),
            exported_at: timestamp,
            signed: true,
            sanctions: Some(metadata),
        }
    }
}

/// A realm as the importer writes into it: its skills' short names, lower-cased, in id order (the columns of
/// upstream's skills tables, MySqlQueries.java:54-63), each one's starting level and experience, where an equipped
/// item sits (`-1` for an item that cannot be worn), which upstream's `equipped` table does not keep, the realm conf's
/// name rules (`char_name_can_contain_mod`, `char_name_can_equal_global`), how many stacks a bank holds
/// (`World.maxBankSize`, World.java:147), whether it keeps bank presets (`want_bank_presets`), which items it defines
/// and which of them stack, which a preset's bytes are read by, and whether it has an auction house
/// (`spawn_auction_npcs`), and whether its worlds keep recovery questions and contact details (`account_recovery`).
#[derive(Clone)]
pub struct Realm {
    pub skills: Vec<String>,
    pub start_level: Vec<i32>,
    pub start_xp: Vec<i32>,
    pub wield_position: Arc<dyn Fn(i32) -> i32 + Send + Sync>,
    pub name_can_contain_mod: bool,
    pub name_can_equal_global: bool,
    pub max_bank_size: i32,
    pub bank_presets: bool,
    pub item_defined: Arc<dyn Fn(i32) -> bool + Send + Sync>,
    pub stackable: Arc<dyn Fn(i32) -> bool + Send + Sync>,
    pub auction_house: bool,
    pub account_recovery: bool,
}

/// `nameRule`'s refusal as a code: its letters, its length, or not allowed.
pub const CHARACTERS: &str = "characters";
pub const LENGTH: &str = "length";
pub const NOT_ALLOWED: &str = "not_allowed";

/// A refusal, with the hook that made it.
#[derive(Clone, Debug)]
struct Refused {
    hook: &'static str,
    why: String,
}

impl Refused {
    fn new(hook: &'static str, why: impl Into<String>) -> Refused {
        Refused { hook, why: why.into() }
    }
}

/// What ends an import's attempt early: a refusal, recorded, or a failure, thrown.
enum Halt {
    Refused(Refused),
    Error(ImportError),
}

impl From<Refused> for Halt {
    fn from(r: Refused) -> Halt {
        Halt::Refused(r)
    }
}

impl From<StoreError> for Halt {
    fn from(e: StoreError) -> Halt {
        Halt::Error(ImportError::Database(e))
    }
}

/// What the import's writes fail with inside the transaction: the database's, which the transaction may run again
/// after, or an end of the attempt.
enum WriteFail {
    Db(Failure),
    Halt(Halt),
}

impl From<SqlError> for WriteFail {
    fn from(e: SqlError) -> WriteFail {
        WriteFail::Db(Failure::Sql(e))
    }
}

impl From<Failure> for WriteFail {
    fn from(e: Failure) -> WriteFail {
        WriteFail::Db(e)
    }
}

impl From<Refused> for WriteFail {
    fn from(r: Refused) -> WriteFail {
        WriteFail::Halt(Halt::Refused(r))
    }
}

impl From<Halt> for WriteFail {
    fn from(h: Halt) -> WriteFail {
        WriteFail::Halt(h)
    }
}

/// A wire message that does not encode, which Java's writer throws unchecked.
fn thrown(e: impl fmt::Display) -> Failure {
    Failure::Thrown(StoreError::IllegalState(e.to_string()))
}

/// An earlier import of the same upstream account, which refuses this one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PriorImport {
    pub import_id: i64,
    pub realm: Option<String>,
    pub account_id: i64,
    pub character_id: i64,
    pub exported_at: i64,
}

/// The upstream account as one of the realm's characters, before anything is written: its group the rank the account
/// takes.
struct Translated {
    row: CharacterRow,
    leftovers: Tables,
}

pub struct Importer<'d> {
    deployment: &'d Deployment,
    keys: CacheKeys,
    policy: Arc<dyn ImportPolicy>,
    realms: HashMap<String, Realm>,
}

impl<'d> Importer<'d> {
    /// `deployment`: the database the import writes, and the bus that tells its running worlds.
    pub fn new(
        deployment: &'d Deployment,
        policy: Arc<dyn ImportPolicy>,
        realms: HashMap<String, Realm>,
    ) -> Importer<'d> {
        Importer { deployment, keys: CacheKeys::new(deployment.db().clone()), policy, realms }
    }

    fn db(&self) -> &Database {
        self.deployment.db()
    }

    /// Every account of `src`, in id order, each under the name `names` chooses: asked first with no refusal, then
    /// again with each refusal of its name, until a name is taken up or it gives up.
    pub fn import_all(
        &self,
        src: &mut UpstreamSchema,
        source: &Source,
        names: &mut dyn NameChooser,
    ) -> Result<ImportReport, ImportError> {
        let mut out = Vec::new();
        for id in src.accounts()? {
            out.push(self.import_named(src, id, source, names)?);
        }
        Ok(ImportReport::of(out))
    }

    /// One account under the name `names` chooses. A name that breaks the rules or is held is answered before any
    /// row is written; only one taken in between (by a registration, or another import) is refused inside the
    /// import, leaving a refused row, and asked again too.
    pub fn import_named(
        &self,
        src: &mut UpstreamSchema,
        id: i64,
        source: &Source,
        names: &mut dyn NameChooser,
    ) -> Result<Entry, ImportError> {
        let a = match src.account(id) {
            Ok(a) => a,
            Err(upstream_schema::Failure::Unreadable(_)) => return self.import_one(src, id, source, Some("")),
            Err(e) => return Err(e.into()),
        };
        let c = Candidate::new(&source.server, a.id, &a.username, source.exported_at);
        let realm = self.policy.realm_for(&c);
        // What refuses whatever the name, refused before anyone is asked for one.
        let refused_anyway = match &realm {
            None => true,
            Some(r) if !self.realms.contains_key(r) => true,
            _ => {
                a.group_id != 10 && matches!(self.policy.group(&c, a.group_id), GroupDecision::Refuse(_))
                    || (!a.auctions.is_empty() || !a.expired_auctions.is_empty())
                        && matches!(
                            self.policy.market(&c, a.auctions.len(), a.expired_auctions.len()),
                            MarketDecision::Refuse(_)
                        )
                    || self.prior_import(&c)?.is_some()
            }
        };
        if refused_anyway {
            return self.import_one(src, id, source, Some(&a.username));
        }
        let realm = realm.expect("a realm the importer has");
        let mut refused: Option<String> = None;
        loop {
            let Some(name) = names.choose(&c, refused.as_deref()) else {
                return self.import_checked(src, id, source, None, refused.as_deref());
            };
            refused = self.name_refusal(&name, &realm)?;
            if refused.is_some() {
                continue;
            }
            let e = self.import_one(src, id, source, Some(&name))?;
            if e.outcome == Outcome::Imported || e.hook.as_deref() != Some("name") {
                return Ok(e);
            }
            refused = e.why;
        }
    }

    /// Why `name` cannot be taken in `realm`, or none when it can: registration's tests for a custom client
    /// (CharacterCreateRequest.java:50-60, :133-160: the name set, two to twelve characters, the disallowed words under
    /// the realm conf's flags), then the deployment's names and their hashes.
    pub fn name_refusal(&self, name: &str, realm: &str) -> Result<Option<String>, ImportError> {
        let Some(r) = self.realms.get(realm) else {
            return Err(ImportError::IllegalArgument(format!("the importer has no shape for realm {realm}")));
        };
        if let Some(rule) = name_rule(name, r.name_can_contain_mod, r.name_can_equal_global) {
            return Ok(Some(rule));
        }
        let hash = fastrsc_prelogin::usernames::username_to_hash(name);
        Ok(self.db().tx(|c| Ok(holder(c, name, hash)?.map(|_| format!("{name} is taken"))))?)
    }

    /// One account under `name`, none for none chosen (refused at "name"). A source row that does not read
    /// ([`upstream_schema::Failure::Unreadable`]), or a write the database refuses, refuses this account alone, at
    /// the hook "read" or "error", and is recorded like any refusal. A failure of the source database itself is
    /// returned.
    pub fn import_one(
        &self,
        src: &mut UpstreamSchema,
        id: i64,
        source: &Source,
        name: Option<&str>,
    ) -> Result<Entry, ImportError> {
        self.import_checked(src, id, source, name, None)
    }

    /// `gave_up`: with no name chosen, why the last one chosen was refused; none when none was.
    fn import_checked(
        &self,
        src: &mut UpstreamSchema,
        id: i64,
        source: &Source,
        name: Option<&str>,
        gave_up: Option<&str>,
    ) -> Result<Entry, ImportError> {
        let a = match src.account(id) {
            Ok(a) => a,
            Err(upstream_schema::Failure::Unreadable(why)) => {
                let stub = stub(id);
                let c = Candidate::new(&source.server, id, "", source.exported_at);
                return Ok(self.refuse(&c, &stub, source, &Sanctions::new("0", "0", 0), None, "read", &why)?);
            }
            Err(e) => return Err(e.into()),
        };
        match self.import_account(&a, source, name, gave_up) {
            Err(ImportError::Database(e @ StoreError::Sql { .. })) => {
                let c = Candidate::new(&source.server, a.id, &a.username, source.exported_at);
                if once_only(&e) {
                    return Ok(self.refuse(
                        &c,
                        &a,
                        source,
                        &sanctions(&a, source),
                        None,
                        "repeat",
                        "imported at the same time by another import",
                    )?);
                }
                let StoreError::Sql { message, .. } = &e else { unreachable!() };
                Ok(self.refuse(&c, &a, source, &sanctions(&a, source), None, "error", message)?)
            }
            other => other,
        }
    }

    fn import_account(
        &self,
        a: &UpstreamAccount,
        source: &Source,
        name: Option<&str>,
        gave_up: Option<&str>,
    ) -> Result<Entry, ImportError> {
        let c = Candidate::new(&source.server, a.id, &a.username, source.exported_at);
        let s = sanctions(a, source);
        let mut warnings = Vec::new();
        let mut realm_name: Option<String> = None;
        match self.attempt(a, source, name, gave_up, &c, &s, &mut warnings, &mut realm_name) {
            Ok(e) => Ok(e),
            Err(Halt::Refused(r)) => Ok(self.refuse(&c, a, source, &s, realm_name.as_deref(), r.hook, &r.why)?),
            Err(Halt::Error(e)) => Err(e),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn attempt(
        &self,
        a: &UpstreamAccount,
        source: &Source,
        name: Option<&str>,
        gave_up: Option<&str>,
        c: &Candidate,
        s: &Sanctions,
        warnings: &mut Vec<String>,
        realm_name: &mut Option<String>,
    ) -> Result<Entry, Halt> {
        let named = self.policy.realm_for(c).ok_or_else(|| {
            Refused::new(
                "realm",
                format!(
                    "no realm for source server {}: the deployment config maps none (import.{})",
                    source.server,
                    to_lower_case(&source.server)
                ),
            )
        })?;
        *realm_name = Some(named.clone());
        let Some(realm) = self.realms.get(&named) else {
            return Err(Refused::new("realm", format!("the importer has no shape for realm {named}")).into());
        };
        // Any group but 10 is staff on its server (Group.java:8-16); it comes over as the policy maps it, a player
        // by default, a deliberate deviation (design §2, D-import-staff).
        let mut group = a.group_id;
        if group != 10 {
            let from = group;
            match self.policy.group(c, group) {
                GroupDecision::Refuse(why) => return Err(Refused::new("group", why).into()),
                GroupDecision::Demote => group = 10,
                GroupDecision::Assign(to) => group = to,
                GroupDecision::Keep => {}
            }
            warnings.push(format!(
                "source group {from} ({}) imported as {group}",
                import_policy::groups(from).unwrap_or("unknown")
            ));
        }
        // A source ban refuses a login upstream (LoginRequest.java:254-263); here it is reported and ignored, a
        // deliberate deviation (design §2, D-import-sanctions).
        if active(Some(&s.banned), source.exported_at) || active(Some(&s.muted), source.exported_at) || s.offences != 0
        {
            warnings.push(format!("ignored: banned {}, muted {}, offences {}", s.banned, s.muted, s.offences));
        }
        // A cancel and a collection put a listing's items and a claim in the bank (CancelMarketItemTask.java:52-56,
        // PlayerCollectItemsTask.java:40-48); by default they carry into the realm's house, a
        // deliberate deviation (design §2, D-import-auctions).
        let mut market: Option<MarketDecision> = None;
        if !a.auctions.is_empty() || !a.expired_auctions.is_empty() {
            let m = self.policy.market(c, a.auctions.len(), a.expired_auctions.len());
            if let MarketDecision::Refuse(why) = m {
                return Err(Refused::new("market", why).into());
            }
            if m == MarketDecision::Carry && !realm.auction_house {
                warnings.push(format!(
                    "auction house: realm {named} has none (spawn_auction_npcs off), so returned to the bank"
                ));
                market = Some(MarketDecision::Bank);
            } else {
                market = Some(m);
            }
        }
        // A repeat refuses whatever the name, so before the name's rules: the write tests it again under its lock.
        if let Some(prior) = self.prior_import(c).map_err(Halt::Error)? {
            return Err(repeat(&prior).into());
        }
        let Some(name) = name else {
            return Err(Refused::new(
                "name",
                match gave_up {
                    None => "no name was chosen".to_string(),
                    Some(g) => format!("{g}, and no other name was chosen"),
                },
            )
            .into());
        };
        // Registration's rules (CharacterCreateRequest.java:317-394), which upstream applies to no import, a
        // deliberate deviation (design §2, D-reserved-names).
        if let Some(rule) = name_rule(name, realm.name_can_contain_mod, realm.name_can_equal_global) {
            return Err(Refused::new("name", rule).into());
        }
        let t = translate(a, name, realm, group, market.as_ref(), warnings)?;
        let recovery = self.policy.account_recovery().unwrap_or(realm.account_recovery);
        if !recovery && !a.security.is_empty() {
            // The account keeps none of them, a deliberate deviation (design §2, D-security-details-unkept).
            warnings.push(format!(
                "not carried, {}: {}",
                if self.policy.account_recovery().is_some() {
                    "import_account_recovery false"
                } else {
                    "account_recovery off"
                },
                security_rows(&a.security)
            ));
        }
        let mut after: Vec<Message> = Vec::new();
        let mut reported: Vec<String> = Vec::new();
        let mut halt: Option<Halt> = None;
        let written = self.db().tx(|conn| {
            // The transaction may run again after a deadlock: each attempt reports from the translation's warnings.
            reported.clear();
            reported.extend(warnings.iter().cloned());
            after.clear();
            let mut news: Vec<Message> = Vec::new();
            let w = match self.write(
                conn,
                c,
                a,
                name,
                source,
                s,
                &named,
                &t,
                market.as_ref(),
                recovery,
                &mut reported,
                &mut news,
            ) {
                Ok(w) => w,
                Err(WriteFail::Db(f)) => return Err(f),
                Err(WriteFail::Halt(h)) => {
                    halt = Some(h);
                    return Err(Failure::Thrown(StoreError::IllegalState("refused in the transaction".to_string())));
                }
            };
            // The account goes on the bus with its rows, so every running world's account index takes it at a tick
            // boundary, as a registration's does (PgCharacterStore's account message); the auction house's rows
            // carried with it, so every world of the realm holds them.
            news.insert(0, announcement(conn, w.0)?);
            for m in news {
                if !self.deployment.bus().announce_within(conn, &m)? {
                    after.push(m);
                }
            }
            Ok(w)
        });
        let written = match written {
            Ok(w) => w,
            Err(e) => return Err(halt.take().unwrap_or(Halt::Error(e.into()))),
        };
        for m in after {
            self.deployment.bus().announce(m)?;
        }
        Ok(Entry {
            candidate: c.clone(),
            outcome: Outcome::Imported,
            hook: None,
            why: None,
            realm: Some(named),
            identity_id: written.0,
            character_id: written.1,
            import_id: written.2,
            warnings: reported,
        })
    }

    /// The import's writes, in the caller's transaction: account id, character id, import id.
    #[allow(clippy::too_many_arguments)]
    fn write(
        &self,
        c: &mut Conn,
        cand: &Candidate,
        a: &UpstreamAccount,
        name: &str,
        source: &Source,
        s: &Sanctions,
        realm: &str,
        t: &Translated,
        market: Option<&MarketDecision>,
        recovery: bool,
        warnings: &mut Vec<String>,
        news: &mut Vec<Message>,
    ) -> Result<(i64, i64, i64), WriteFail> {
        // Imports of one account wait for each other here, so the second reads the first's row once it commits.
        c.query(
            "SELECT pg_advisory_xact_lock(hashtextextended(lower(?) || '#' || ?, 0))",
            &[P::str(&cand.source_server), P::Long(cand.source_account)],
        )?;
        if let Some(prior) = prior(c, cand)? {
            return Err(repeat(&prior).into());
        }
        let hash = fastrsc_prelogin::usernames::username_to_hash(name);
        if holder(c, name, hash)?.is_some() {
            return Err(Refused::new("name", format!("{name} is taken")).into());
        }
        // The account's rank is the group hook's answer; its ban and mutes stay none, the source's being ignored.
        let account = pg_character_store::insert_account(
            c,
            name,
            hash,
            &a.pass,
            t.row.group_id,
            a.creation_date,
            &a.creation_ip,
        )?;
        let renamed = name != a.username;
        account_extras(c, account, &a.salt, if renamed { &a.username } else { &a.former_name })?;
        let mut ord = next_former_ord(c, account)?;
        let mut former_names: Vec<FormerName> = a.former_names.clone();
        if renamed {
            // UsernameChangeType's VOLUNTARY, or CAPITALIZATION when only the case changed (UsernameChangeType.java:6-13).
            let type_ = if equals_ignore_case(name, &a.username) { 2 } else { 0 };
            former_names.push(FormerName {
                name: a.username.clone(),
                change_type: type_,
                time: source.exported_at / 1000,
                who_changed: "import".to_string(),
                reason: format!("named {name} on import from {}", source.server),
            });
            warnings.push(format!("imported as {name}"));
        }
        for f in &former_names {
            c.update(
                "INSERT INTO account_former_names (account_id, ord, former_name, change_type, changed_ws, changed_by, reason) VALUES (?, ?, ?, ?, ?, ?, ?)",
                &[
                    P::Long(account),
                    P::Int(ord),
                    P::str(&f.name),
                    P::Int(f.change_type),
                    P::Long(f.time),
                    P::str(&f.who_changed),
                    P::str(&f.reason),
                ],
            )?;
            ord = ord.wrapping_add(1);
        }
        let r = &t.row;
        let realm_id = pg_character_store::realm_id(c, realm)?;
        // The character's row and the account's socials: a friend named twice kept once, at its first place; the
        // ignores as the source lists them, a repeated hash included, as upstream's list keeps one (Social.java:39-42).
        let character = pg_character_store::insert_character(c, account, realm_id, r, true, &self.keys)?;
        // Its character in every other realm, as an account made there is made with it.
        news.extend(pg_character_store::new_characters(c, account, &self.keys)?);
        let mut leftovers = t.leftovers.clone();
        if recovery {
            security(c, account, &a.username, &a.security, &mut leftovers, warnings)?;
        }
        match market {
            Some(MarketDecision::Carry) => {
                let seller = account_name(c, account)?;
                let carried = carry_market(c, realm_id, a, character, &seller, &mut leftovers, warnings)?;
                if !carried.auctions.is_empty() || !carried.claims.is_empty() {
                    news.push(auction_ops::rows(realm, &carried).map_err(thrown)?);
                }
            }
            Some(MarketDecision::Drop) => {
                warnings.push(format!(
                    "dropped: {} auctions, {} auction claims",
                    a.auctions.len(),
                    a.expired_auctions.len()
                ));
            }
            _ => {}
        }
        if !leftovers.is_empty() {
            warnings.push(format!("kept aside: {}", leftovers.key_set()));
        }
        let import_id =
            record(c, cand, a, source, s, Some(realm), account, character, "imported", None, &Entry::text(warnings))?;
        c.update("UPDATE imports SET account_made = true WHERE id = ?", &[P::Long(import_id)])?;
        let mut rows: Vec<Vec<P>> = Vec::new();
        for (table, list) in &leftovers.tables {
            for row in list {
                rows.push(vec![P::Long(import_id), P::str(table), P::str(&json_object(row))]);
            }
        }
        if !rows.is_empty() {
            c.insert_batch(
                "INSERT INTO import_leftovers (import_id, source_table, row_data) VALUES (?, ?, ?::jsonb)",
                &rows,
            )?;
        }
        Ok((account, character, import_id))
    }

    /// The earlier import of the candidate's account, read outside any import's transaction.
    pub fn prior_import(&self, cand: &Candidate) -> Result<Option<PriorImport>, ImportError> {
        Ok(self.db().tx(|c| Ok(prior(c, cand)?))?)
    }

    #[allow(clippy::too_many_arguments)]
    fn refuse(
        &self,
        cand: &Candidate,
        a: &UpstreamAccount,
        source: &Source,
        s: &Sanctions,
        realm: Option<&str>,
        hook: &str,
        why: &str,
    ) -> Result<Entry, StoreError> {
        let known_realm = realm.filter(|r| self.realms.contains_key(*r));
        let import_id =
            self.db().tx(|c| Ok(record(c, cand, a, source, s, known_realm, 0, 0, "refused", Some(hook), why)?))?;
        Ok(Entry {
            candidate: cand.clone(),
            outcome: Outcome::Refused,
            hook: Some(hook.to_string()),
            why: Some(why.to_string()),
            realm: realm.map(str::to_string),
            identity_id: 0,
            character_id: 0,
            import_id,
            warnings: Vec::new(),
        })
    }
}

/// The account a source row that does not read stands for: its id alone.
fn stub(id: i64) -> UpstreamAccount {
    UpstreamAccount {
        id,
        username: String::new(),
        former_name: String::new(),
        pass: String::new(),
        salt: String::new(),
        group_id: 10,
        x: 0,
        y: 0,
        fatigue: 0,
        combat_style: 0,
        block_chat: 0,
        block_private: 0,
        block_trade: 0,
        block_duel: 0,
        camera_auto: true,
        one_mouse: false,
        sound_off: false,
        hair_colour: 0,
        top_colour: 0,
        trouser_colour: 0,
        skin_colour: 0,
        head_sprite: 0,
        body_sprite: 0,
        male: true,
        creation_date: 0,
        creation_ip: String::new(),
        login_date: 0,
        login_ip: String::new(),
        banned: "0".to_string(),
        muted: "0".to_string(),
        offences: 0,
        kills: 0,
        deaths: 0,
        npc_kills: 0,
        quest_points: 0,
        skills: Vec::new(),
        inventory: Vec::new(),
        equipped: Vec::new(),
        bank: Vec::new(),
        cache: Vec::new(),
        quests: Vec::new(),
        npc_kill_counts: Vec::new(),
        friends: Vec::new(),
        ignores: Vec::new(),
        iron_man: None,
        former_names: Vec::new(),
        auctions: Vec::new(),
        expired_auctions: Vec::new(),
        bank_presets: Vec::new(),
        leftovers: Tables::default(),
        security: Security::NONE,
    }
}

/// Registration's tests of a name (CharacterCreateRequest.java:50-60, :153-164), under a realm conf's two flags: the
/// client's name set, two to twelve characters, and upstream's disallowed and reserved names (`isDisallowedUsername`,
/// :317-394: a staff word such as "mod" alone or set apart, "global", the friends list's own names), and the names
/// only an Admin gives (`fastrsc_server::login::admin_only_names`); none when it passes.
pub fn name_rule(name: &str, can_contain_mod: bool, can_equal_global: bool) -> Option<String> {
    name_rule_given(name, can_contain_mod, can_equal_global, false)
}

/// [`name_rule`], a name only an Admin gives passing when `admin_only` says the operator or an Admin gives it.
pub fn name_rule_given(name: &str, can_contain_mod: bool, can_equal_global: bool, admin_only: bool) -> Option<String> {
    let code = name_rule_code(name, can_contain_mod, can_equal_global, admin_only)?;
    Some(match code {
        CHARACTERS => "a name holds letters, digits and single spaces, with none at either end".to_string(),
        LENGTH => "a name is two to twelve characters".to_string(),
        _ => format!("{name} is not allowed"),
    })
}

/// Which of registration's tests `name` fails, as [`CHARACTERS`], [`LENGTH`] or [`NOT_ALLOWED`]; none for none.
pub fn name_rule_code(
    name: &str,
    can_contain_mod: bool,
    can_equal_global: bool,
    admin_only: bool,
) -> Option<&'static str> {
    if name.is_empty() || sanitized(name) != name {
        return Some(CHARACTERS);
    }
    if length(name) < 2 || length(name) > 12 {
        return Some(LENGTH);
    }
    if fastrsc_server::login::register_request::disallowed(name, can_contain_mod, can_equal_global) {
        return Some(NOT_ALLOWED);
    }
    // A name only an Admin gives is refused as a reserved one, a deliberate deviation (design §2, D-admin-only-names).
    if !admin_only && fastrsc_server::login::admin_only_names::holds(name) {
        return Some(NOT_ALLOWED);
    }
    None
}

/// `DataConversions.sanitizeUsername` (DataConversions.java:470-474) after the client's name set
/// (LoginPacketHandler.java:735): what a registration of this name would be made under. Its pattern,
/// `[^=,\da-zA-Z\s]|(?<!,)\s`, puts a space for each character outside the set and each whitespace not after a comma.
fn sanitized(name: &str) -> String {
    let whitespace = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r');
    let mut out = String::with_capacity(name.len());
    let mut before: Option<char> = None;
    for ch in name.chars() {
        let kept =
            if whitespace(ch) { before == Some(',') } else { ch == '=' || ch == ',' || ch.is_ascii_alphanumeric() };
        out.push(if kept { ch } else { ' ' });
        before = Some(ch);
    }
    trim(&out).to_string()
}

fn sanctions(a: &UpstreamAccount, source: &Source) -> Sanctions {
    match &source.sanctions {
        Some(s) => s.clone(),
        None => Sanctions::new(&a.banned, &a.muted, a.offences),
    }
}

/// Whether the database refused the write on `imports_once`: another import of the account committed first. The
/// driver's error names no constraint here; Postgres's message does.
fn once_only(e: &StoreError) -> bool {
    matches!(e, StoreError::Sql { state: Some(s), message } if s == "23505" && message.contains("\"imports_once\""))
}

/// The account message of `account`, as its row now stands and as a world's boot reads it
/// (`PgCharacterStore.accounts`): the name, the former name and the rank, the same in every realm.
fn announcement(c: &mut Conn, account: i64) -> Result<Message, Failure> {
    let found = c.query(
        "SELECT a.username, a.former_name, u.rank FROM accounts a JOIN users u ON u.id = a.user_id WHERE a.id = ?",
        &[P::Long(account)],
    )?;
    let r = &found[0];
    let body = wire::account(&wire::Account {
        realm: String::new(),
        username: get::string(r, 1)?,
        former_name: get::string(r, 2)?,
        group_id: get::int(r, 3)?,
    })
    .map_err(thrown)?;
    Ok(Message::of(EVERY_WORLD, wire::ACCOUNT, body))
}

/// A ban or mute that had not run out at the export: "-1" for good, "0" none, else epoch milliseconds until
/// (LoginRequest.java:254-262, Player.java:2120-2127).
pub fn active(value: Option<&str>, at: i64) -> bool {
    let Some(value) = value else {
        return false;
    };
    if is_blank(value) || value == "0" {
        return false;
    }
    match fastrsc_java::number::parse_long(trim(value), 10) {
        Ok(until) => until == -1 || until > at,
        Err(_) => true,
    }
}

/// A skill table's column as upstream's int, kept aside as it stood; a table with no row as the int's least value.
fn column(v: i64) -> i32 {
    if v == NO_SKILL_ROW { i32::MIN } else { v as i32 }
}

/// `Integer.parseInt` and `Long.parseLong`'s refusal.
fn number_format(s: &str) -> Halt {
    Halt::Error(ImportError::Runtime(fastrsc_java::number::parse_message(s, 10)))
}

fn translate(
    a: &UpstreamAccount,
    name: &str,
    realm: &Realm,
    group: i32,
    market: Option<&MarketDecision>,
    warnings: &mut Vec<String>,
) -> Result<Translated, Halt> {
    let n = realm.skills.len();
    let mut level = vec![0i32; n];
    let mut max = vec![0i32; n];
    let mut xp = vec![0i64; n];
    for i in 0..n {
        let v = a.skill(&realm.skills[i]);
        level[i] = match v {
            Some(v) if v[0] != NO_SKILL_ROW => v[0] as i32,
            _ => realm.start_level[i],
        };
        max[i] = match v {
            Some(v) if v[1] != NO_SKILL_ROW => v[1] as i32,
            _ => realm.start_level[i],
        };
        // Upstream's int read unsigned, as it compares it with the limit (Skills.java:214).
        xp[i] = i64::from(match v {
            Some(v) if v[2] != NO_SKILL_ROW => v[2] as i32,
            _ => realm.start_xp[i],
        } as u32);
    }
    let mut leftovers = a.leftovers.clone();
    let mut unknown_skills: Vec<Row> = Vec::new();
    // A skill the realm lacks is kept aside once trained: one never trained holds only its starting level.
    for (k, v) in &a.skills {
        if !realm.skills.contains(k) && v[2] != 0 && v[2] != NO_SKILL_ROW {
            let mut row = Row::new();
            row.put("skill", Value::Text(k.clone()));
            row.put("current", Value::Int(column(v[0])));
            row.put("max", Value::Int(column(v[1])));
            row.put("xp", Value::Int(column(v[2])));
            unknown_skills.push(row);
        }
    }
    if !unknown_skills.is_empty() {
        let names: Vec<String> = unknown_skills.iter().map(|r| r.shown("skill")).collect();
        leftovers.put("skills", unknown_skills);
        warnings.push(format!("skills the realm lacks kept aside: {}", list(&names)));
    }
    let mut inventory = Vec::new();
    for (i, it) in a.inventory.iter().enumerate() {
        inventory.push(Slot {
            slot: i as i32,
            id: it.catalog_id,
            amount: it.amount,
            noted: it.noted,
            wielded: it.wielded,
        });
    }
    // Each equipped item at its definition's wield position (PlayerService.java:267).
    let mut worn: BTreeMap<i32, Slot> = BTreeMap::new();
    for it in &a.equipped {
        let pos = (realm.wield_position)(it.catalog_id);
        if pos < 0 {
            return Err(Refused::new(
                "translate",
                format!("equipped item {} has no wield position in the realm", it.catalog_id),
            )
            .into());
        }
        let slot = Slot { slot: pos, id: it.catalog_id, amount: it.amount, noted: it.noted, wielded: true };
        if worn.insert(pos, slot).is_some() {
            return Err(Refused::new("translate", format!("two equipped items for wield position {pos}")).into());
        }
    }
    let mut bank = Vec::new();
    for (i, it) in a.bank.iter().enumerate() {
        bank.push(Slot { slot: i as i32, id: it.catalog_id, amount: it.amount, noted: it.noted, wielded: false });
    }
    if market == Some(&MarketDecision::Bank) {
        bank_the_market(a, realm, &mut bank, &mut leftovers, warnings)?;
    }
    // The source's membership is kept aside, not carried, a deliberate deviation (design §2, D-import-clans).
    if let Some(clans) = leftovers.get("clan_players") {
        let each: Vec<String> =
            clans.iter().map(|r| format!("clan {} rank {}", r.shown("clan_id"), r.shown("rank"))).collect();
        warnings
            .push(format!("clans start empty: the source's clan membership {} kept aside, not carried", list(&each)));
    }
    let mut cache: CacheMap = BTreeMap::new();
    let mut bad_cache: Vec<Row> = Vec::new();
    let mut mutes: Vec<String> = Vec::new();
    for k in &a.cache {
        // The user's flags' keys are the source's mutes (Player.java:1351-1374), which are ignored.
        if Flag::NAMES.contains(&k.key.as_str()) {
            mutes.push(format!("{}={}", k.key, k.value));
            continue;
        }
        let value = match k.type_ {
            0 => fastrsc_java::number::parse_int(&k.value, 10).ok().map(CacheValue::Int),
            2 => Some(CacheValue::Bool(equals_ignore_case(&k.value, "true"))),
            3 => fastrsc_java::number::parse_long(&k.value, 10).ok().map(CacheValue::Long),
            _ => Some(CacheValue::Str(k.value.clone())),
        };
        match value {
            Some(v) => {
                cache.insert(JavaKey(k.key.clone()), v);
            }
            None => {
                let mut row = Row::new();
                row.put("type", Value::Int(k.type_));
                row.put("key", Value::Text(k.key.clone()));
                row.put("value", Value::Text(k.value.clone()));
                bad_cache.push(row);
            }
        }
    }
    if !mutes.is_empty() {
        warnings.push(format!("ignored: the source's mutes {}", list(&mutes)));
    }
    if !bad_cache.is_empty() {
        let count = bad_cache.len();
        leftovers.put("player_cache", bad_cache);
        warnings.push(format!("cache values that do not parse as their type kept aside: {count}"));
    }
    let mut quests: Vec<(i32, i32)> = Vec::new();
    for &(q, stage) in &a.quests {
        match quests.iter_mut().find(|e| e.0 == q) {
            Some(e) => e.1 = stage,
            None => quests.push((q, stage)),
        }
    }
    let friends: Vec<Friend> = a
        .friends
        .iter()
        .map(|f| Friend { hash: f.hash, name: f.name.clone(), former_name: Some(f.former_name.clone()) })
        .collect();
    let ignores: Vec<Ignore> = a.ignores.iter().map(|g| Ignore { hash: g.hash, former_hash: g.former_hash }).collect();
    let iron_man = a.iron_man.map(|m| IronMan { mode: m.mode, restriction: m.restriction, hc_death: m.hc_death });
    let presets = presets(&a.bank_presets, realm, &mut leftovers, warnings)?;
    let row = CharacterRow {
        id: 0,
        username: name.to_string(),
        password: a.pass.clone(),
        group_id: group,
        x: a.x,
        y: a.y,
        created_at: a.creation_date,
        last_login: a.login_date,
        last_ip: a.login_ip.clone(),
        fatigue: a.fatigue,
        combat_style: a.combat_style,
        quest_points: a.quest_points,
        level,
        max_level: max,
        xp,
        inventory,
        equipment: worn.into_values().collect(),
        bank,
        cache,
        quests,
        kills: a.npc_kill_counts.clone(),
        appearance: Appearance {
            hair_colour: a.hair_colour,
            top_colour: a.top_colour,
            trouser_colour: a.trouser_colour,
            skin_colour: a.skin_colour,
            head_sprite: a.head_sprite,
            body_sprite: a.body_sprite,
            male: a.male,
        },
        counts: Counts { pk_kills: a.kills, pk_deaths: a.deaths, npc_kills: a.npc_kills },
        settings: Settings {
            block_chat: a.block_chat,
            block_private: a.block_private,
            block_trade: a.block_trade,
            block_duel: a.block_duel,
            camera_auto: a.camera_auto,
            one_mouse: a.one_mouse,
            sound_off: a.sound_off,
        },
        iron_man,
        friends,
        ignores,
        presets,
        exp_caps: None,
        account_version: 0,
        account_banned: 0,
        user_flags: fastrsc_server::persist::UserFlags::NONE,
        recovery_change_set: 0,
        socials: Default::default(),
    };
    Ok(Translated { row, leftovers })
}

/// `List.toString` of strings.
fn list(items: &[String]) -> String {
    format!("[{}]", items.join(", "))
}

/// Why a preset's bytes do not read: `IllegalArgumentException`'s message, or `BufferUnderflowException`.
enum PresetFail {
    Illegal(String),
    Underflow,
}

/// The account's bank presets, as a world of the realm loads them (PlayerService.java:312-330); none when there are
/// none to carry. A realm without bank presets keeps the rows aside, as its worlds would never read them
/// (PlayerService.java:315); so does it a row that upstream's load could not read whole: a slot past the two presets
/// (BankPreset.java:18), bytes that end early or name an item the realm does not define, where upstream's read leaves
/// the slot empty and reads the next from the wrong byte (BankPreset.java:62-64).
fn presets(
    rows: &[Row],
    realm: &Realm,
    leftovers: &mut Tables,
    warnings: &mut Vec<String>,
) -> Result<Option<Vec<Preset>>, Halt> {
    if rows.is_empty() {
        return Ok(None);
    }
    if !realm.bank_presets {
        leftovers.put("bankpresets", rows.to_vec());
        warnings.push("bank presets kept aside: the realm has none (want_bank_presets)".to_string());
        return Ok(None);
    }
    let mut out = CharacterRow::no_presets(player::BANK_PRESETS);
    let mut unread: Vec<Row> = Vec::new();
    let mut why: Vec<String> = Vec::new();
    for r in rows {
        let slot = num(r, "slot")?;
        let read = (|| {
            if slot < 0 || slot >= player::BANK_PRESETS as i32 {
                return Err(PresetFail::Illegal(format!("past the {} presets", player::BANK_PRESETS)));
            }
            let inventory = preset_bytes(r.get("inventory")).map_err(PresetFail::Illegal)?;
            let equipment = preset_bytes(r.get("equipment")).map_err(PresetFail::Illegal)?;
            decode(&inventory, &equipment, realm)
        })();
        match read {
            Ok(p) => out[slot as usize] = p,
            Err(e) => {
                unread.push(r.clone());
                why.push(format!(
                    "preset {slot}: {}",
                    match e {
                        PresetFail::Underflow => "its bytes end early".to_string(),
                        PresetFail::Illegal(m) => m,
                    }
                ));
            }
        }
    }
    if !unread.is_empty() {
        leftovers.put("bankpresets", unread);
        warnings.push(format!("bank presets that do not read kept aside: {}", list(&why)));
    }
    Ok(Some(out))
}

/// A preset column's bytes: a BLOB as is; hex text decoded, as a SQLite server writes it
/// (SqliteGameDatabase.java:153-162), inside the apostrophes its query's filling adds to a string
/// (NamedParameterQuery.java:84-85), which the double quotes around it keep as text (bank_presets.xml:7-8).
fn preset_bytes(v: Option<&Value>) -> Result<Vec<u8>, String> {
    match v {
        None | Some(Value::Null) => Err("no bytes".to_string()),
        Some(Value::Bytes(b)) => Ok(b.clone()),
        Some(Value::Text(s)) => {
            let mut hex = trim(s);
            if length(hex) >= 2 && hex.starts_with('\'') && hex.ends_with('\'') {
                hex = &hex[1..hex.len() - 1];
            }
            parse_hex(hex).ok_or_else(|| "text that is not hex".to_string())
        }
        Some(other) => Err(format!("bytes of type {}", other.class_name())),
    }
}

/// `HexFormat.of().parseHex`: pairs of hex digits, either case.
fn parse_hex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    let digits = s.as_bytes();
    let mut out = Vec::with_capacity(digits.len() / 2);
    for pair in digits.chunks(2) {
        let high = (pair[0] as char).to_digit(16)?;
        let low = (pair[1] as char).to_digit(16)?;
        out.push((high << 4 | low) as u8);
    }
    Some(out)
}

/// A `ByteBuffer` over a preset's bytes: big-endian, an underflow past its end.
struct Bytes<'a> {
    b: &'a [u8],
    at: usize,
}

impl Bytes<'_> {
    fn get(&mut self) -> Result<i8, PresetFail> {
        let v = *self.b.get(self.at).ok_or(PresetFail::Underflow)?;
        self.at += 1;
        Ok(v as i8)
    }

    fn get_int(&mut self) -> Result<i32, PresetFail> {
        let end = self.at + 4;
        let v = self.b.get(self.at..end).ok_or(PresetFail::Underflow)?;
        self.at = end;
        Ok(i32::from_be_bytes([v[0], v[1], v[2], v[3]]))
    }
}

/// `BankPreset.loadFromByteData` (BankPreset.java:52-95): per inventory slot a byte -1 for none, else the item's id
/// in two bytes, its noted byte and, for a stack or a note, its amount; per equipment slot the same without the noted
/// byte, the amount for a stack. An amount not written is 1. `Err` holds `IllegalArgumentException`'s message, or
/// none for a `BufferUnderflowException`.
pub fn decode_preset(inventory: &[u8], equipment: &[u8], realm: &Realm) -> Result<Preset, Option<String>> {
    decode(inventory, equipment, realm).map_err(|e| match e {
        PresetFail::Illegal(m) => Some(m),
        PresetFail::Underflow => None,
    })
}

fn decode(inventory: &[u8], equipment: &[u8], realm: &Realm) -> Result<Preset, PresetFail> {
    let mut b = Bytes { b: inventory, at: 0 };
    let mut inv = Vec::new();
    for i in 0..player::INVENTORY_SIZE as i32 {
        let id = preset_item(&mut b, realm)?;
        if id >= 0 {
            let noted = b.get()? == 1;
            let amount = if (realm.stackable)(id) || noted { b.get_int()? } else { 1 };
            inv.push(Slot { slot: i, id, amount, noted, wielded: false });
        }
    }
    let mut b = Bytes { b: equipment, at: 0 };
    let mut eq = Vec::new();
    for i in 0..player::EQUIPMENT_SLOTS as i32 {
        let id = preset_item(&mut b, realm)?;
        if id >= 0 {
            let amount = if (realm.stackable)(id) { b.get_int()? } else { 1 };
            eq.push(Slot { slot: i, id, amount, noted: false, wielded: false });
        }
    }
    Ok(Preset { inventory: inv, equipment: eq })
}

/// A preset slot's item id, or -1 for an empty slot (a first byte of -1, BankPreset.java:57-60).
fn preset_item(b: &mut Bytes<'_>, realm: &Realm) -> Result<i32, PresetFail> {
    let high = b.get()?;
    if high == -1 {
        return Ok(-1);
    }
    let id = ((i32::from(high) << 8) & 0xFF00) | (i32::from(b.get()?) & 0xFF);
    if !(realm.item_defined)(id) {
        return Err(PresetFail::Illegal(format!("item {id} has no definition in the realm")));
    }
    Ok(id)
}

/// The account's recovery rows, the source player's alone, as the account is made for it: the recovery questions
/// with the two passwords before the current one, and their pending change (`account_recovery`), the answers and the
/// passwords as stored, hashed with the source's salt, which the account's user keeps; the contact details; the
/// recovery attempts in their order, so the newest is the one `players.lastRecoveryTryId` names; and the security
/// change rows in their order, as world 0's, the importer's, since no world of the deployment wrote them. A change of
/// an event upstream does not write is kept aside.
fn security(
    c: &mut Conn,
    account: i64,
    source_name: &str,
    s: &Security,
    leftovers: &mut Tables,
    warnings: &mut Vec<String>,
) -> Result<(), SqlError> {
    for (r, pending) in [(&s.recovery, false), (&s.pending_recovery, true)] {
        let Some(r) = r else {
            continue;
        };
        // A password never set reads as none: no stored password matches it (Logins.checkPassword).
        c.update(
            "INSERT INTO account_recovery (account_id, pending, questions, answers, set_ws, set_ip, previous_pass, earlier_pass) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                P::Long(account),
                P::Bool(pending),
                P::Texts(r.questions.clone()),
                P::Texts(r.answers.clone()),
                P::Long(r.date_set),
                P::str(&r.ip_set),
                P::str(r.previous_pass.as_deref().unwrap_or("")),
                P::str(r.earlier_pass.as_deref().unwrap_or("")),
            ],
        )?;
    }
    if let Some(d) = &s.contact_details {
        c.update(
            "INSERT INTO account_contact_details (account_id, full_name, zip_code, country, email, modified_ws, ip) VALUES (?, ?, ?, ?, ?, ?, ?)",
            &[
                P::Long(account),
                P::str(&d.full_name),
                P::str(&d.zip_code),
                P::str(&d.country),
                P::Str(d.email.clone()),
                P::Long(d.date_modified),
                P::str(&d.ip),
            ],
        )?;
    }
    for at in &s.attempts {
        c.update(
            "INSERT INTO account_recovery_attempts (account_id, username, at_ws, ip) VALUES (?, ?, ?, ?)",
            &[P::Long(account), P::str(&at.username), P::Long(at.time), P::str(&at.ip)],
        )?;
    }
    let mut rewritten = 0;
    let mut unknown: Vec<Row> = Vec::new();
    for ch in &s.changes {
        if ![SecurityChange::PASSWORD, SecurityChange::RECOVERY, SecurityChange::CONTACT].contains(&ch.event.as_str()) {
            let mut row = Row::new();
            row.put("eventAlias", Value::Text(ch.event.clone()));
            row.put("date", Value::Long(ch.date));
            row.put("ip", Value::Text(ch.ip.clone()));
            row.put("message", Value::Text(ch.message.clone()));
            unknown.push(row);
            continue;
        }
        let message = security_message(&ch.event, &ch.message, source_name);
        if message != ch.message {
            rewritten += 1;
        }
        c.update(
            "INSERT INTO account_security_changes (account_id, world, event, at_ws, ip, message) VALUES (?, 0, ?, ?, ?, ?)",
            &[P::Long(account), P::str(&ch.event), P::Long(ch.date), P::str(&ch.ip), P::str(&message)],
        )?;
    }
    if rewritten > 0 {
        warnings.push(format!("security changes: {rewritten} messages carried without the hashes they held (U113)"));
    }
    if !unknown.is_empty() {
        let count = unknown.len();
        leftovers.put("player_security_changes", unknown);
        warnings.push(format!("security changes of an event upstream does not write kept aside: {count}"));
    }
    Ok(())
}

/// A security change's message as the account keeps it: a password change's is "Password changed", one by recovery
/// "(@Recovery) Password changed", and a recovery questions set that lists its questions and their answers' hashes
/// names the account (`source_name`) instead; any other is kept as it stands. A deliberate deviation (design §2, U113).
pub fn security_message(event: &str, message: &str, source_name: &str) -> String {
    if event == SecurityChange::PASSWORD {
        return if message.starts_with("(@Recovery)") { "(@Recovery) Password changed" } else { "Password changed" }
            .to_string();
    }
    if event == SecurityChange::RECOVERY && message.starts_with("Added questions/answers {(") {
        return format!("Added questions/answers {{{source_name}}}");
    }
    message.to_string()
}

/// What `s` holds, for the report: "recovery questions, their pending change, contact details, 2 recovery attempts,
/// ...".
fn security_rows(s: &Security) -> String {
    let mut out: Vec<String> = Vec::new();
    if s.recovery.is_some() {
        out.push("recovery questions".to_string());
    }
    if s.pending_recovery.is_some() {
        out.push("a pending change of them".to_string());
    }
    if s.contact_details.is_some() {
        out.push("contact details".to_string());
    }
    if !s.attempts.is_empty() {
        out.push(format!("{} recovery attempts", s.attempts.len()));
    }
    if !s.changes.is_empty() {
        out.push(format!("{} security changes", s.changes.len()));
    }
    out.join(", ")
}

/// [`MarketDecision::Bank`]: into `bank`, in id order, each listing still on sale's unsold items (`sold-out` 0,
/// MySqlQueries.java:210-211, a cancel setting it too, :205) and then each claim not collected (`claimed` 0,
/// :200-201), each as `Bank.add` puts an item (Bank.java:44-133): onto the first stack of its id below 2³¹−1, the
/// overflow a stack of its own, a new stack only while the bank holds fewer than the realm's stacks. What does not
/// fit is kept aside; the source's rows are kept aside whole.
fn bank_the_market(
    a: &UpstreamAccount,
    realm: &Realm,
    bank: &mut Vec<Slot>,
    leftovers: &mut Tables,
    warnings: &mut Vec<String>,
) -> Result<(), Halt> {
    let mut returned: Vec<String> = Vec::new();
    let mut unplaced: Vec<Row> = Vec::new();
    for r in &a.auctions {
        let left = num(r, "amount_left")?;
        if num(r, "sold-out")? == 0 && left > 0 {
            let from = format!("auction {}", num(r, "auctionid")?);
            returned.push(format!("{from}: {left} x item {} unsold", num(r, "itemid")?));
            bank_add(bank, num(r, "itemid")?, left, realm.max_bank_size, &from, &mut unplaced);
        }
    }
    for r in &a.expired_auctions {
        let amount = num(r, "item_amount")?;
        if num(r, "claimed")? == 0 && amount > 0 {
            let from = format!("claim {}", num(r, "claim_id")?);
            let explanation = match r.get("explanation") {
                None => String::new(),
                Some(v) => v.to_string(),
            };
            returned.push(format!("{from}: {amount} x item {} ({})", num(r, "item_id")?, trim(&explanation)));
            bank_add(bank, num(r, "item_id")?, amount, realm.max_bank_size, &from, &mut unplaced);
        }
    }
    if !a.auctions.is_empty() {
        leftovers.put("auctions", a.auctions.clone());
    }
    if !a.expired_auctions.is_empty() {
        leftovers.put("expired_auctions", a.expired_auctions.clone());
    }
    warnings.push(format!(
        "auction house: {}; the source's {} listings and {} claims kept aside",
        if returned.is_empty() {
            "nothing unsold or uncollected".to_string()
        } else {
            format!("returned to the bank {}", list(&returned))
        },
        a.auctions.len(),
        a.expired_auctions.len()
    ));
    if !unplaced.is_empty() {
        let each: Vec<String> = unplaced
            .iter()
            .map(|r| format!("{} {} x item {}", r.shown("from"), r.shown("amount"), r.shown("item_id")))
            .collect();
        leftovers.put("auction_returns", unplaced);
        warnings.push(format!(
            "auction house: did not fit the bank of {} stacks, kept aside: {}",
            realm.max_bank_size,
            list(&each)
        ));
    }
    Ok(())
}

/// `Bank.add(new Item(id, amount))` (Bank.java:44-133) on `bank`; what it refuses goes to `unplaced`.
fn bank_add(bank: &mut Vec<Slot>, id: i32, amount: i32, max_bank_size: i32, from: &str, unplaced: &mut Vec<Row>) {
    let Some(at) = bank.iter().position(|s| s.id == id && s.amount != i32::MAX) else {
        if bank.len() as i64 >= i64::from(max_bank_size) {
            let mut r = Row::new();
            r.put("from", Value::Text(from.to_string()));
            r.put("item_id", Value::Int(id));
            r.put("amount", Value::Int(amount));
            unplaced.push(r);
            return;
        }
        bank.push(Slot { slot: bank.len() as i32, id, amount, noted: false, wielded: false });
        return;
    };
    let s = bank[at];
    let room = i32::MAX.wrapping_sub(s.amount);
    if room >= amount {
        bank[at] = Slot { slot: s.slot, id, amount: s.amount.wrapping_add(amount), noted: s.noted, wielded: false };
    } else {
        // The full stack's overflow makes a second stack whatever the bank's size (Bank.java:111-120).
        bank[at] = Slot { slot: s.slot, id, amount: i32::MAX, noted: s.noted, wielded: false };
        bank.push(Slot {
            slot: bank.len() as i32,
            id,
            amount: amount.wrapping_sub(room),
            noted: false,
            wielded: false,
        });
    }
}

fn repeat(p: &PriorImport) -> Refused {
    Refused::new(
        "repeat",
        format!(
            "imported before, as import {} into {}: one import per source character",
            p.import_id,
            p.realm.as_deref().unwrap_or("null")
        ),
    )
}

fn prior(c: &mut Conn, cand: &Candidate) -> Result<Option<PriorImport>, SqlError> {
    let found = c.query(
        "SELECT i.id, r.name, i.account_id, i.character_id, i.exported_ms FROM imports i LEFT JOIN realms r ON r.id = i.realm WHERE lower(i.source_server) = lower(?) AND i.source_account = ? AND i.outcome = 'imported'",
        &[P::str(&cand.source_server), P::Long(cand.source_account)],
    )?;
    let Some(r) = found.first() else {
        return Ok(None);
    };
    Ok(Some(PriorImport {
        import_id: get::long(r, 1)?,
        realm: get::opt_string(r, 2)?,
        account_id: get::long(r, 3)?,
        character_id: get::long(r, 4)?,
        exported_at: get::long(r, 5)?,
    }))
}

/// The account holding the name or its hash anywhere in the deployment, as a registration's test reads it: its id
/// and name; none for none.
fn holder(c: &mut Conn, username: &str, hash: i64) -> Result<Option<(i64, String)>, SqlError> {
    let found = c.query(
        "SELECT id, username FROM accounts WHERE lower(username) = lower(?) OR username_hash = ?",
        &[P::str(username), P::Long(hash)],
    )?;
    match found.first() {
        None => Ok(None),
        Some(r) => Ok(Some((get::long(r, 1)?, get::string(r, 2)?))),
    }
}

/// The legacy salt every password check takes, and the former name friends lists show beside the name.
fn account_extras(c: &mut Conn, account: i64, salt: &str, former_name: &str) -> Result<(), SqlError> {
    c.update("UPDATE accounts SET former_name = ? WHERE id = ?", &[P::str(former_name), P::Long(account)])?;
    // The import made the account's user with it: the salt is its password's.
    c.update(
        "UPDATE users SET password_salt = ? WHERE id = (SELECT user_id FROM accounts WHERE id = ?)",
        &[P::str(salt), P::Long(account)],
    )?;
    Ok(())
}

fn next_former_ord(c: &mut Conn, account: i64) -> Result<i32, SqlError> {
    let found = c.query(
        "SELECT coalesce(max(ord) + 1, 0) FROM account_former_names WHERE account_id = ?",
        &[P::Long(account)],
    )?;
    get::int(&found[0], 1)
}

fn account_name(c: &mut Conn, account: i64) -> Result<String, SqlError> {
    let found = c.query("SELECT username FROM accounts WHERE id = ?", &[P::Long(account)])?;
    get::string(&found[0], 1)
}

/// `Long.parseLong(String.valueOf(r.getOrDefault(column, absent)).trim())`.
fn long_of(r: &Row, column: &str, absent: &str) -> Result<i64, Halt> {
    let text = r.get(column).map_or_else(|| absent.to_string(), Value::to_string);
    let t = trim(&text);
    fastrsc_java::number::parse_long(t, 10).map_err(|_| number_format(t))
}

/// [`MarketDecision::Carry`]: into the realm's auction house, which every world of the realm serves, under the
/// realm's next ids (`auction_book`), the rows announced to its worlds with the import.
/// - Each listing still on sale (`sold-out` 0, MySqlQueries.java:210-211) with something left becomes the
///   character's, with its amount, what is left of it, its price (for the whole of what is left,
///   BuyMarketItemTask.java:52-53, :101), its buyers, and its time, epoch seconds as a live world's clock counts them.
/// - Each claim not collected (`claimed` 0, :200-201) becomes the character's to collect.
/// - A sold-out or cancelled listing has nothing left to sell (a cancel's items are its claim,
///   CancelMarketItemTask.java:52-56), and a collected claim nothing left to give: those stay with the source's rows,
///   kept aside whole.
fn carry_market(
    c: &mut Conn,
    realm_id: i16,
    a: &UpstreamAccount,
    character: i64,
    seller: &str,
    leftovers: &mut Tables,
    warnings: &mut Vec<String>,
) -> Result<Answer, WriteFail> {
    if character > i64::from(i32::MAX) {
        return Err(Refused::new("market", format!("character {character} is past the auction house's int ids")).into());
    }
    let mut on_sale: Vec<&Row> = Vec::new();
    for r in &a.auctions {
        // An unsold row with nothing left is a sold-out one upstream never marked: nothing to carry.
        if num(r, "sold-out")? == 0 && num(r, "amount_left")? > 0 {
            on_sale.push(r);
        }
    }
    let mut uncollected: Vec<&Row> = Vec::new();
    for r in &a.expired_auctions {
        if num(r, "claimed")? == 0 {
            uncollected.push(r);
        }
    }
    let (first_auction, first_claim) =
        auction_ops::next_ids(c, realm_id, on_sale.len() as i32, uncollected.len() as i32)?;
    let mut carried: Vec<String> = Vec::new();
    let mut auctions: Vec<Auction> = Vec::new();
    let mut auction_id = first_auction;
    for r in on_sale {
        let row = Auction {
            id: auction_id,
            item_id: num(r, "itemid")?,
            amount: num(r, "amount")?,
            amount_left: num(r, "amount_left")?,
            price: num(r, "price")?,
            seller: character as i32,
            seller_name: seller.to_string(),
            buyers: r.get("buyer_info").map_or_else(String::new, Value::to_string),
            sold_out: false,
            cancelled: false,
            time: long_of(r, "time", "0")?,
            version: 1,
        };
        c.update(
            "INSERT INTO auctions (realm, id, item_id, amount, amount_left, price, seller, seller_name, buyers, sold_out, cancelled, time_ws, version) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, false, false, ?, ?)",
            &[
                P::Short(realm_id),
                P::Int(row.id),
                P::Int(row.item_id),
                P::Int(row.amount),
                P::Int(row.amount_left),
                P::Int(row.price),
                P::Int(row.seller),
                P::str(&row.seller_name),
                P::str(&row.buyers),
                P::Long(row.time),
                P::Int(row.version),
            ],
        )?;
        auctions.push(row);
        carried.push(format!(
            "auction {} as {auction_id}: {} x item {} for {}",
            num(r, "auctionid")?,
            num(r, "amount_left")?,
            num(r, "itemid")?,
            num(r, "price")?
        ));
        auction_id = auction_id.wrapping_add(1);
    }
    let mut claims: Vec<Claim> = Vec::new();
    let mut claim_id = first_claim;
    for r in uncollected {
        let k = Claim {
            id: claim_id,
            player_id: character as i32,
            item_id: num(r, "item_id")?,
            amount: num(r, "item_amount")?,
            time: long_of(r, "time", "0")?,
            claim_time: long_of(r, "claim_time", "0")?,
            claimed: false,
            explanation: r.get("explanation").map_or_else(|| " ".to_string(), Value::to_string),
            version: 1,
        };
        auction_ops::insert_claim(c, realm_id, &k)?;
        claims.push(k);
        carried.push(format!(
            "claim {} as {claim_id}: {} x item {}",
            num(r, "claim_id")?,
            num(r, "item_amount")?,
            num(r, "item_id")?
        ));
        claim_id = claim_id.wrapping_add(1);
    }
    if !a.auctions.is_empty() {
        leftovers.put("auctions", a.auctions.clone());
    }
    if !a.expired_auctions.is_empty() {
        leftovers.put("expired_auctions", a.expired_auctions.clone());
    }
    warnings.push(format!(
        "auction house: {}; the source's {} listings and {} claims kept aside",
        if carried.is_empty() {
            "nothing on sale or uncollected".to_string()
        } else {
            format!("carried {}", list(&carried))
        },
        a.auctions.len(),
        a.expired_auctions.len()
    ));
    Ok(Answer { auctions, claims })
}

/// `Number.intValue()` of a number, `Integer.parseInt` of anything else's text; a NULL or absent column 0.
fn num(r: &Row, column: &str) -> Result<i32, Halt> {
    match r.get(column) {
        None | Some(Value::Null) => Ok(0),
        Some(v) if v.is_number() => Ok(v.int_value()),
        Some(v) => {
            let text = v.to_string();
            let t = trim(&text);
            fastrsc_java::number::parse_int(t, 10).map_err(|_| number_format(t))
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn record(
    c: &mut Conn,
    cand: &Candidate,
    a: &UpstreamAccount,
    source: &Source,
    s: &Sanctions,
    realm: Option<&str>,
    account: i64,
    character: i64,
    outcome: &str,
    hook: Option<&str>,
    report: &str,
) -> Result<i64, SqlError> {
    let _ = cand;
    let realm = match realm {
        None => P::NullShort,
        Some(r) => P::Short(pg_character_store::realm_id(c, r)?),
    };
    let (account, character) =
        if account > 0 { (P::Long(account), P::Long(character)) } else { (P::NullLong, P::NullLong) };
    let found = c.query(
        "INSERT INTO imports (source_kind, source_server, source_account, source_username, exported_ms, signed, realm, account_id, character_id, outcome, hook, report, source_banned, source_muted, source_offences) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
        &[
            P::str(&source.kind),
            P::str(&source.server),
            P::Long(a.id),
            P::str(&a.username),
            P::Long(source.exported_at),
            P::Bool(source.signed),
            realm,
            account,
            character,
            P::str(outcome),
            P::Str(hook.map(str::to_string)),
            P::str(report),
            P::str(&s.banned),
            P::str(&s.muted),
            P::Int(s.offences),
        ],
    )?;
    get::long(&found[0], 1)
}

/// `Importer.Json.object`: just enough JSON for a leftover row: numbers, text, booleans, bytes as base64, null.
pub fn json_object(row: &Row) -> String {
    let mut b = String::from("{");
    let mut first = true;
    for (k, v) in &row.columns {
        if !first {
            b.push(',');
        }
        first = false;
        json_string(&mut b, k);
        b.push(':');
        match v {
            Value::Null => b.push_str("null"),
            Value::Bool(x) => b.push_str(if *x { "true" } else { "false" }),
            Value::Bytes(bytes) => json_string(&mut b, &format!("base64:{}", base64(bytes))),
            n if n.is_number() => b.push_str(&n.to_string()),
            other => json_string(&mut b, &other.to_string()),
        }
    }
    b.push('}');
    b
}

fn json_string(b: &mut String, s: &str) {
    b.push('"');
    for ch in s.chars() {
        match ch {
            '"' => b.push_str("\\\""),
            '\\' => b.push_str("\\\\"),
            c if (c as u32) < 0x20 => b.push_str(&format!("\\u{:04x}", c as u32)),
            c => b.push(c),
        }
    }
    b.push('"');
}

/// `Base64.getEncoder().encodeToString`: the standard alphabet, padded.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.len();
        let v = u32::from(chunk[0]) << 16
            | u32::from(if n > 1 { chunk[1] } else { 0 }) << 8
            | u32::from(if n > 2 { chunk[2] } else { 0 });
        for i in 0..4 {
            if i <= n {
                out.push(ALPHABET[(v >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}
