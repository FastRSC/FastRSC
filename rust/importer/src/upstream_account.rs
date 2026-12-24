//! `fastrsc.backbone.importer.UpstreamAccount`: one upstream account as its server's database holds it
//! (database/mysql/core.sql and its patches and add-ons at `273e630b6`), every table the importer reads, nothing
//! translated yet.

use std::fmt;

/// A column's value as the JDBC driver's `getObject` hands it over: the Java class it would be, with what its
/// `toString` gives.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    /// `Integer`.
    Int(i32),
    /// `Long`.
    Long(i64),
    /// `BigInteger`: a `BIGINT UNSIGNED`.
    BigInt(i128),
    /// `Float`.
    Float(f32),
    /// `Double`.
    Double(f64),
    /// `BigDecimal`, as its `toString` writes it.
    Decimal(String),
    /// `Boolean`.
    Bool(bool),
    /// `String`.
    Text(String),
    /// `byte[]`.
    Bytes(Vec<u8>),
    /// A date or time's object: its class's simple name, and what its `toString` writes.
    Temporal(&'static str, String),
}

impl Value {
    /// `getClass().getSimpleName()`.
    pub fn class_name(&self) -> &'static str {
        match self {
            Value::Null => "null",
            Value::Int(_) => "Integer",
            Value::Long(_) => "Long",
            Value::BigInt(_) => "BigInteger",
            Value::Float(_) => "Float",
            Value::Double(_) => "Double",
            Value::Decimal(_) => "BigDecimal",
            Value::Bool(_) => "Boolean",
            Value::Text(_) => "String",
            Value::Bytes(_) => "byte[]",
            Value::Temporal(class, _) => class,
        }
    }

    pub fn is_number(&self) -> bool {
        matches!(
            self,
            Value::Int(_) | Value::Long(_) | Value::BigInt(_) | Value::Float(_) | Value::Double(_) | Value::Decimal(_)
        )
    }

    /// `Number.intValue()` of a number.
    pub fn int_value(&self) -> i32 {
        match self {
            Value::Int(v) => *v,
            Value::Long(v) => *v as i32,
            Value::BigInt(v) => *v as i32,
            Value::Float(v) => *v as i32,
            Value::Double(v) => *v as i32,
            Value::Decimal(s) => decimal_long(s) as i32,
            _ => 0,
        }
    }

    /// `Number.longValue()` of a number.
    pub fn long_value(&self) -> i64 {
        match self {
            Value::Int(v) => i64::from(*v),
            Value::Long(v) => *v,
            Value::BigInt(v) => *v as i64,
            Value::Float(v) => *v as i64,
            Value::Double(v) => *v as i64,
            Value::Decimal(s) => decimal_long(s),
            _ => 0,
        }
    }
}

/// `BigDecimal.longValue()`: the integer part, its low 64 bits.
fn decimal_long(s: &str) -> i64 {
    let whole = s.split(['.', 'E', 'e']).next().unwrap_or("0");
    whole.parse::<i128>().map_or(0, |v| v as i64)
}

/// `String.valueOf(object)`.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Null => f.write_str("null"),
            Value::Int(v) => write!(f, "{v}"),
            Value::Long(v) => write!(f, "{v}"),
            Value::BigInt(v) => write!(f, "{v}"),
            Value::Float(v) => f.write_str(&fastrsc_java::decimal::float_to_string(*v)),
            Value::Double(v) => f.write_str(&fastrsc_java::decimal::double_to_string(*v)),
            Value::Decimal(s) | Value::Text(s) | Value::Temporal(_, s) => f.write_str(s),
            Value::Bool(b) => write!(f, "{b}"),
            // An array's identity, which no import reads: the class's name alone.
            Value::Bytes(_) => f.write_str("[B"),
        }
    }
}

/// A row by column name, in the order its query gave the columns (`LinkedHashMap<String, Object>`): a name put again
/// keeps its place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub columns: Vec<(String, Value)>,
}

impl Row {
    pub fn new() -> Row {
        Row::default()
    }

    pub fn put(&mut self, k: &str, v: Value) {
        match self.columns.iter_mut().find(|(c, _)| c == k) {
            Some(e) => e.1 = v,
            None => self.columns.push((k.to_string(), v)),
        }
    }

    /// `get`: none for a column the row lacks, [`Value::Null`] for a NULL.
    pub fn get(&self, k: &str) -> Option<&Value> {
        self.columns.iter().find(|(c, _)| c == k).map(|(_, v)| v)
    }

    pub fn contains_key(&self, k: &str) -> bool {
        self.get(k).is_some()
    }

    /// `String.valueOf(get(k))`, `null` for an absent column too.
    pub fn shown(&self, k: &str) -> String {
        self.get(k).map_or_else(|| "null".to_string(), Value::to_string)
    }
}

/// Rows of tables kept aside, by table, in the order each was first put (`LinkedHashMap`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tables {
    pub tables: Vec<(String, Vec<Row>)>,
}

impl Tables {
    pub fn put(&mut self, k: &str, rows: Vec<Row>) {
        match self.tables.iter_mut().find(|(t, _)| t == k) {
            Some(e) => e.1 = rows,
            None => self.tables.push((k.to_string(), rows)),
        }
    }

    pub fn get(&self, k: &str) -> Option<&Vec<Row>> {
        self.tables.iter().find(|(t, _)| t == k).map(|(_, r)| r)
    }

    pub fn is_empty(&self) -> bool {
        self.tables.is_empty()
    }

    /// `keySet().toString()`.
    pub fn key_set(&self) -> String {
        format!("[{}]", self.tables.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(", "))
    }
}

/// One skill's columns: current level, maximum level, experience; [`crate::upstream_schema::NO_SKILL_ROW`] where a
/// table has no row.
pub type SkillColumns = [i64; 3];

/// One upstream account.
///
/// `skills`: by the skills tables' column name (a skill's short name, lower-cased, MySqlQueries.java:54-63), in the
/// order the columns came. `equipped`: the `equipped` add-on's items, which keep no slot: a world places each by
/// its definition. `bank_presets`: the `bankpresets` add-on's rows in `id` order, as the database holds them: a
/// MySQL server writes each preset's bytes as a BLOB (MySqlGameDatabase.java:1722-1746), a SQLite one as hex text
/// in apostrophes (SqliteGameDatabase.java:147-164, bank_presets.xml:7-8, NamedParameterQuery.java:84-85).
/// `leftovers`: rows of tables the schema has no place for yet, by table, each row by column. `security`: the
/// recovery questions, their pending change, the contact details, the recovery attempts and the security change
/// rows.
#[derive(Clone, Debug, PartialEq)]
pub struct UpstreamAccount {
    pub id: i64,
    pub username: String,
    pub former_name: String,
    pub pass: String,
    pub salt: String,
    pub group_id: i32,
    pub x: i32,
    pub y: i32,
    pub fatigue: i32,
    pub combat_style: i32,
    pub block_chat: i32,
    pub block_private: i32,
    pub block_trade: i32,
    pub block_duel: i32,
    pub camera_auto: bool,
    pub one_mouse: bool,
    pub sound_off: bool,
    pub hair_colour: i32,
    pub top_colour: i32,
    pub trouser_colour: i32,
    pub skin_colour: i32,
    pub head_sprite: i32,
    pub body_sprite: i32,
    pub male: bool,
    pub creation_date: i64,
    pub creation_ip: String,
    pub login_date: i64,
    pub login_ip: String,
    pub banned: String,
    pub muted: String,
    pub offences: i32,
    pub kills: i32,
    pub deaths: i32,
    pub npc_kills: i32,
    pub quest_points: i32,
    pub skills: Vec<(String, SkillColumns)>,
    pub inventory: Vec<Item>,
    pub equipped: Vec<Item>,
    pub bank: Vec<Item>,
    pub cache: Vec<Cache>,
    pub quests: Vec<(i32, i32)>,
    /// By npc id, in its order (`TreeMap`).
    pub npc_kill_counts: Vec<(i32, i32)>,
    pub friends: Vec<Friend>,
    pub ignores: Vec<Ignore>,
    pub iron_man: Option<IronMan>,
    pub former_names: Vec<FormerName>,
    pub auctions: Vec<Row>,
    pub expired_auctions: Vec<Row>,
    pub bank_presets: Vec<Row>,
    pub leftovers: Tables,
    pub security: Security,
}

impl UpstreamAccount {
    /// The skill's columns, none for a skill no table names.
    pub fn skill(&self, name: &str) -> Option<&SkillColumns> {
        self.skills.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }
}

/// An item: its `itemstatuses` row, in the container's slot order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub catalog_id: i32,
    pub amount: i32,
    pub noted: bool,
    pub wielded: bool,
    pub durability: i32,
}

/// A `player_cache` row: type 0 Integer, 1 String, 2 Boolean, 3 Long.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cache {
    pub type_: i32,
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Friend {
    pub hash: i64,
    pub name: String,
    pub former_name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ignore {
    pub hash: i64,
    pub former_hash: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IronMan {
    pub mode: i32,
    pub restriction: i32,
    pub hc_death: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormerName {
    pub name: String,
    pub change_type: i32,
    pub time: i64,
    pub who_changed: String,
    pub reason: String,
}

/// The account's security rows: `player_recovery` and `player_change_recovery`, each none when absent
/// (core.sql:352-372, :316-334, each keyed by `playerID`); its `player_contact_details`, none when absent
/// (core.sql:337-349); its `recovery_attempts` in `dbid` order (core.sql:443-452); and its `player_security_changes`
/// in `id` order (core.sql:375-385).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Security {
    pub recovery: Option<Recovery>,
    pub pending_recovery: Option<Recovery>,
    pub contact_details: Option<ContactDetails>,
    pub attempts: Vec<RecoveryAttempt>,
    pub changes: Vec<SecurityChange>,
}

impl Security {
    pub const NONE: Security = Security {
        recovery: None,
        pending_recovery: None,
        contact_details: None,
        attempts: Vec::new(),
        changes: Vec::new(),
    };

    pub fn is_empty(&self) -> bool {
        self.recovery.is_none()
            && self.pending_recovery.is_none()
            && self.contact_details.is_none()
            && self.attempts.is_empty()
            && self.changes.is_empty()
    }
}

/// Five questions and their five answers as stored, hashed as passwords with the account's salt
/// (RecoveryChangeRequest.java:115-119), when (seconds) and where set; the two passwords before the current one as
/// stored, none when unset or in a pending change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recovery {
    pub questions: Vec<String>,
    pub answers: Vec<String>,
    pub date_set: i64,
    pub ip_set: String,
    pub previous_pass: Option<String>,
    pub earlier_pass: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContactDetails {
    pub full_name: String,
    pub zip_code: String,
    pub country: String,
    pub email: Option<String>,
    pub date_modified: i64,
    pub ip: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryAttempt {
    pub username: String,
    pub time: i64,
    pub ip: String,
}

/// `eventAlias`, `date` in seconds (Query.java:15), `ip` and `message` as stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecurityChange {
    pub event: String,
    pub date: i64,
    pub ip: String,
    pub message: String,
}
