//! `fastrsc.backbone.importer.ImportPolicy`: what an import does where the hosting policy chooses (design §9): each
//! hook answers for one account.
//!
//! The design's decisions are fixed rules of the [`Importer`](crate::Importer), not hooks: one import per (source
//! server, upstream account), ever; the source's bans, mutes and offences ignored; the name the one the importer is
//! handed, free across the deployment and outside upstream's reserved names; clans left behind. What stays a hook is
//! where each source's characters go ([`ImportPolicy::realm_for`], configuration: `import.<source> = <realm>` in the
//! deployment config), the group a source group becomes ([`ImportPolicy::group`]: by default a player, as upstream
//! staff are not fastrsc staff), the auction house ([`ImportPolicy::market`]: by default carried into the realm's),
//! and whether the recovery rows come over ([`ImportPolicy::account_recovery`]: by default as the realm's
//! `account_recovery`).
//!
//! Every hook sees the [`Candidate`]: the source server, the upstream account and its username, and when the export
//! was taken.

use fastrsc_java::properties::Properties;
use fastrsc_java::string::{to_lower_case, trim};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// The account being imported.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Candidate {
    pub source_server: String,
    pub source_account: i64,
    pub username: String,
    pub exported_at: i64,
}

impl Candidate {
    pub fn new(source_server: &str, source_account: i64, username: &str, exported_at: i64) -> Candidate {
        Candidate {
            source_server: source_server.to_string(),
            source_account,
            username: username.to_string(),
            exported_at,
        }
    }
}

/// Upstream's `players.banned` and `muted` ("0" none, "-1" for good, else epoch milliseconds until) and `offences`,
/// recorded with the import and otherwise ignored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sanctions {
    pub banned: String,
    pub muted: String,
    pub offences: i32,
}

impl Sanctions {
    pub fn new(banned: &str, muted: &str, offences: i32) -> Sanctions {
        Sanctions { banned: banned.to_string(), muted: muted.to_string(), offences }
    }
}

/// The hooks, one answer each for one account.
pub trait ImportPolicy: Send + Sync {
    /// The realm a source server's characters go to; none refuses the account.
    fn realm_for(&self, c: &Candidate) -> Option<String>;

    /// The account has auctions or auction claims on its server.
    fn market(&self, c: &Candidate, auctions: usize, claims: usize) -> MarketDecision;

    /// The account is in a group other than upstream's `USER` (10, Group.java:16): staff, a tester, a player mod.
    fn group(&self, c: &Candidate, source_group: i32) -> GroupDecision;

    /// Whether the account's recovery questions, their pending change, contact details, recovery attempts and
    /// security change rows are carried: none follows the realm's `account_recovery` ([`crate::Realm`]).
    fn account_recovery(&self) -> Option<bool>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarketDecision {
    Refuse(String),
    /// Imported without them.
    Drop,
    /// Into the realm's auction house under new ids: each listing still on sale a listing of the imported
    /// character's, each claim not collected a claim of its; the rest kept aside. While a running world owns the
    /// house, which numbers its rows from what it loaded, the bank's answer instead.
    Carry,
    /// Each listing still on sale's unsold items, and each claim not collected (a sale's coins, an expired or
    /// cancelled listing's items), into the imported character's bank, as a cancel and a collection put them there
    /// (CancelMarketItemTask.java:52-56, PlayerCollectItemsTask.java:40-48).
    Bank,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupDecision {
    Refuse(String),
    /// Imported as an ordinary player, group 10.
    Demote,
    /// Imported in its source group.
    Keep,
    /// Imported in this group.
    Assign(i32),
}

/// The groups upstream knows (Group.java:8-30), by id.
pub fn groups(id: i32) -> Option<&'static str> {
    Some(match id {
        0 => "Owner",
        1 => "Admin",
        2 => "Super Moderator",
        3 => "Moderator",
        5 => "Developer",
        7 => "Event",
        8 => "Player Moderator",
        9 => "Tester",
        10 => "User",
        _ => return None,
    })
}

/// No source mapped to a realm; every source group a player, the auction house carried.
pub fn unmapped() -> Arc<dyn ImportPolicy> {
    builder().build()
}

/// [`unmapped`] with its answers replaced one at a time, so a decision is a line where the policy is built.
pub fn builder() -> Builder {
    Builder {
        realms: HashMap::new(),
        market: MarketDecision::Carry,
        group: GroupDecision::Demote,
        by_group: HashMap::new(),
        account_recovery: None,
    }
}

pub struct Builder {
    realms: HashMap<String, String>,
    market: MarketDecision,
    group: GroupDecision,
    by_group: HashMap<i32, GroupDecision>,
    account_recovery: Option<bool>,
}

impl Builder {
    /// Source server name to realm, as the deployment config's `import.<source>` keys give it; a source is matched
    /// ignoring case, as metadata.txt's Server or an operator names it.
    pub fn realms<'a>(mut self, source_to_realm: impl IntoIterator<Item = (&'a String, &'a String)>) -> Builder {
        let mut lower = HashMap::new();
        for (k, v) in source_to_realm {
            lower.insert(to_lower_case(k), v.clone());
        }
        self.realms = lower;
        self
    }

    /// What every source group but one [`Builder::group`] names becomes.
    pub fn groups(mut self, d: GroupDecision) -> Builder {
        self.group = d;
        self
    }

    /// What source group `source_group` becomes.
    pub fn group(mut self, source_group: i32, d: GroupDecision) -> Builder {
        self.by_group.insert(source_group, d);
        self
    }

    pub fn market(mut self, d: MarketDecision) -> Builder {
        self.market = d;
        self
    }

    /// Carry the recovery rows (`true`) or not (`false`) whatever the realm's `account_recovery`.
    pub fn account_recovery(mut self, carry: bool) -> Builder {
        self.account_recovery = Some(carry);
        self
    }

    pub fn build(self) -> Arc<dyn ImportPolicy> {
        Arc::new(Built {
            realms: self.realms,
            market: self.market,
            group: self.group,
            each: self.by_group,
            recovery: self.account_recovery,
        })
    }
}

struct Built {
    realms: HashMap<String, String>,
    market: MarketDecision,
    group: GroupDecision,
    each: HashMap<i32, GroupDecision>,
    recovery: Option<bool>,
}

impl ImportPolicy for Built {
    fn realm_for(&self, c: &Candidate) -> Option<String> {
        self.realms.get(&to_lower_case(&c.source_server)).cloned()
    }

    fn market(&self, _c: &Candidate, _auctions: usize, _claims: usize) -> MarketDecision {
        self.market.clone()
    }

    fn group(&self, _c: &Candidate, source_group: i32) -> GroupDecision {
        self.each.get(&source_group).unwrap_or(&self.group).clone()
    }

    fn account_recovery(&self) -> Option<bool> {
        self.recovery
    }
}

/// `Integer.parseInt(s)`, its `NumberFormatException`'s message the error.
fn parse_int(s: &str) -> Result<i32, String> {
    fastrsc_java::number::parse_int(s, 10).map_err(|_| fastrsc_java::number::parse_message(s, 10))
}

/// The policy a deployment config names: the realm map (`import.<source> = <realm>`), and the operator's answers to
/// the open hooks; an `IllegalArgumentException`'s message for a key that names none of them.
///
/// ```text
/// import_group.<source group> = <group> | keep | refuse    (default: every source group to 10, a player)
/// import_market = carry | bank | drop | refuse             (default: carry)
/// import_account_recovery = true | false                   (default: the realm's account_recovery)
/// ```
pub fn configured(source_to_realm: &BTreeMap<String, String>, p: &Properties) -> Result<Arc<dyn ImportPolicy>, String> {
    let mut b = builder().realms(source_to_realm);
    for key in p.string_property_names() {
        let Some(suffix) = key.strip_prefix("import_group.") else {
            continue;
        };
        let source = parse_int(trim(suffix))?;
        let v = to_lower_case(trim(p.get(&key).unwrap_or("")));
        let d = match v.as_str() {
            "keep" => GroupDecision::Keep,
            "refuse" => GroupDecision::Refuse(format!("source group {source}: refused by import_group.{source}")),
            _ => {
                let to = parse_int(&v)?;
                if groups(to).is_none() {
                    return Err(format!("{key} names group {to}, which upstream has not (Group.java:8-30)"));
                }
                if to == 10 { GroupDecision::Demote } else { GroupDecision::Assign(to) }
            }
        };
        b = b.group(source, d);
    }
    let market = to_lower_case(trim(p.get_or("import_market", "carry")));
    b = b.market(match market.as_str() {
        "bank" => MarketDecision::Bank,
        "drop" => MarketDecision::Drop,
        "carry" => MarketDecision::Carry,
        "refuse" => MarketDecision::Refuse("refused by import_market".to_string()),
        _ => return Err(format!("import_market is bank, drop, carry or refuse, not {market}")),
    });
    if let Some(recovery) = p.get("import_account_recovery") {
        match to_lower_case(trim(recovery)).as_str() {
            "true" => b = b.account_recovery(true),
            "false" => b = b.account_recovery(false),
            _ => return Err(format!("import_account_recovery is true or false, not {}", trim(recovery))),
        }
    }
    Ok(b.build())
}
