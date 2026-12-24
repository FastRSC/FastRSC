//! `Order`: a staff list's orders, a page at a time: the columns it sorts by, each its SQL keys from the list's own
//! fixed set (no request text reaches the SQL), and its unique tiebreak. A page's cursor names its order and holds its
//! last row's keys, so the next page starts exactly after that row: no row repeated or skipped, ties included.
//! Reversed, every key turns round, the tiebreak too, so the whole order is the other way round.
//!
//! An empty value (SQL null) is last in its column's first way and first reversed: a key that may be null is taken as
//! whether it is, then its value.

use crate::accounts::{Refusal, Refused};
use crate::json::{self, Value};
use fastrsc_backbone::sql::{P, SqlError, get};
use tokio_postgres::Row;

/// A key's type: how its cursor value is read, written and bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Long,
    Text,
    Bool,
    /// A `timestamptz`, its cursor value the epoch microseconds.
    Time,
    /// An `inet`, its cursor value its text.
    Inet,
}

impl Type {
    fn zero(self) -> &'static str {
        match self {
            Type::Long => "0",
            Type::Text => "''",
            Type::Bool => "false",
            Type::Time => "timestamptz 'epoch'",
            Type::Inet => "'0.0.0.0'::inet",
        }
    }
}

/// One SQL expression a list sorts by; `nullable` where it may be null.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub sql: String,
    pub ty: Type,
    pub nullable: bool,
}

pub fn key(sql: &str, ty: Type) -> Key {
    Key { sql: sql.to_string(), ty, nullable: false }
}

pub fn or_empty(sql: &str, ty: Type) -> Key {
    Key { sql: sql.to_string(), ty, nullable: true }
}

/// A column of a list: its name as the pages ask for it, whether its first way is the most first (a count, a time)
/// rather than the lowest (a name, a number), and its keys, a nullable one taken as two that are not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    name: String,
    first_desc: bool,
    keys: Vec<Key>,
}

impl Column {
    pub fn new(name: &str, first_desc: bool, keys: Vec<Key>) -> Column {
        let mut out = Vec::new();
        for k in keys {
            if k.nullable {
                out.push(key(
                    &format!("({}{}", k.sql, if first_desc { ") IS NOT NULL" } else { ") IS NULL" }),
                    Type::Bool,
                ));
                out.push(key(&format!("coalesce({}, {})", k.sql, k.ty.zero()), k.ty));
            } else {
                out.push(k);
            }
        }
        Column { name: name.to_string(), first_desc, keys: out }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn first_desc(&self) -> bool {
        self.first_desc
    }

    pub fn keys(&self) -> &[Key] {
        &self.keys
    }
}

pub fn column(name: &str, first_desc: bool, keys: Vec<Key>) -> Column {
    Column::new(name, first_desc, keys)
}

/// A list's columns, its unique tiebreak and its order until one is asked for: `first`'s first way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Columns {
    columns: Vec<Column>,
    tiebreak: Vec<Key>,
    first: String,
}

impl Columns {
    /// A column named twice keeps the last of it, as a map's `put` does. Panics on a `first` no column has: the
    /// list's own definition is wrong.
    pub fn of(first: &str, tiebreak: Vec<Key>, columns: Vec<Column>) -> Columns {
        let mut m: Vec<Column> = Vec::new();
        for c in columns {
            match m.iter_mut().find(|x| x.name == c.name) {
                Some(slot) => *slot = c,
                None => m.push(c),
            }
        }
        assert!(m.iter().any(|c| c.name == first), "no column {first}");
        Columns { columns: m, tiebreak, first: first.to_string() }
    }

    /// The order asked for: `sort`'s column, `first` where none is named, its first way unless `desc` says.
    pub fn pick(&self, sort: Option<&str>, desc: Option<bool>) -> Result<Sorted, Refused> {
        self.pick_shown(sort, desc, |_| true)
    }

    /// `pick` among the columns `shown` allows; any other refused (`Refusal::Rules`), naming those it may be.
    pub fn pick_shown(
        &self,
        sort: Option<&str>,
        desc: Option<bool>,
        shown: impl Fn(&str) -> bool,
    ) -> Result<Sorted, Refused> {
        let wanted = sort.unwrap_or(&self.first);
        let c = self.columns.iter().find(|c| c.name == wanted);
        match c {
            Some(c) if shown(&c.name) => {
                Ok(Sorted { column: c.clone(), desc: desc.unwrap_or(c.first_desc), tiebreak: self.tiebreak.clone() })
            }
            _ => {
                let mut names: Vec<&str> = self.columns.iter().map(|c| c.name.as_str()).filter(|n| shown(n)).collect();
                names.sort_by(|a, b| fastrsc_java::string::compare_to(a, b).cmp(&0));
                Err(Refused::new(Refusal::Rules, format!("sort is one of {}", names.join(", "))))
            }
        }
    }

    /// The column names, for a check that each is served.
    pub fn names(&self) -> Vec<&str> {
        self.columns.iter().map(|c| c.name.as_str()).collect()
    }
}

/// An order: a column, which way, and the list's tiebreak after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sorted {
    column: Column,
    desc: bool,
    tiebreak: Vec<Key>,
}

impl Sorted {
    pub fn column(&self) -> &Column {
        &self.column
    }

    pub fn desc(&self) -> bool {
        self.desc
    }

    pub fn tiebreak(&self) -> &[Key] {
        &self.tiebreak
    }

    pub fn keys(&self) -> Vec<Key> {
        let mut out = self.column.keys.clone();
        out.extend(self.tiebreak.iter().cloned());
        out
    }

    /// The keys as select-list items, each led by a comma, to be read back by `read`.
    pub fn select(&self) -> String {
        let mut b = String::new();
        for k in self.keys() {
            b.push_str(", ");
            match k.ty {
                Type::Time => b.push_str(&format!("(extract(epoch FROM {}) * 1000000)::bigint", k.sql)),
                Type::Inet => b.push_str(&format!("host({})", k.sql)),
                _ => b.push_str(&k.sql),
            }
        }
        b
    }

    /// `ORDER BY` the keys, each this order's way, led by a space.
    pub fn order_by(&self) -> String {
        let parts: Vec<String> =
            self.keys().iter().map(|k| format!("{}{}", k.sql, if self.desc { " DESC" } else { "" })).collect();
        format!(" ORDER BY {}", parts.join(", "))
    }

    /// The condition of the rows after a cursor's: its values bound in order by `bind`.
    pub fn after(&self) -> String {
        let mut left = Vec::new();
        let mut right = Vec::new();
        for k in self.keys() {
            left.push(k.sql.clone());
            right.push(match k.ty {
                Type::Time => "timestamptz 'epoch' + ? * interval '1 microsecond'",
                Type::Inet => "?::inet",
                _ => "?",
            });
        }
        format!("({}) {} ({})", left.join(", "), if self.desc { "<" } else { ">" }, right.join(", "))
    }

    /// Binds a cursor's values (as `open` gives them) after the parameters already in `p`.
    pub fn bind(&self, p: &mut Vec<P>, values: &[Value]) {
        for (k, v) in self.keys().iter().zip(values) {
            p.push(match (k.ty, v) {
                (Type::Long | Type::Time, Value::Long(l)) => P::Long(*l),
                (Type::Bool, Value::Bool(b)) => P::Bool(*b),
                (Type::Text | Type::Inet, Value::Str(s)) => P::Str(Some(s.clone())),
                (Type::Text | Type::Inet, Value::Null) => P::Str(None),
                (ty, v) => panic!("a cursor value {v:?} bound as {ty:?}"),
            });
        }
    }

    /// A row's key values, selected by `select` from column `first` (1-based) on.
    pub fn read(&self, rs: &Row, first: usize) -> Result<Vec<Value>, SqlError> {
        let mut out = Vec::new();
        for (i, k) in self.keys().iter().enumerate() {
            out.push(match k.ty {
                Type::Long | Type::Time => Value::Long(get::opt_long(rs, first + i)?.unwrap_or(0)),
                Type::Bool => Value::Bool(get::opt_bool(rs, first + i)?.unwrap_or(false)),
                Type::Text | Type::Inet => get::opt_string(rs, first + i)?.map_or(Value::Null, Value::Str),
            });
        }
        Ok(out)
    }

    /// The cursor after the row whose key values are `values`.
    pub fn cursor(&self, values: &[Value]) -> String {
        json::write(
            &Value::map()
                .with("sort", self.column.name.as_str())
                .with("desc", self.desc)
                .with("after", Value::List(values.to_vec())),
        )
    }

    /// The key values a cursor holds; refused (`Refusal::Rules`) for one that does not read, or that a page of
    /// another order gave.
    pub fn open(&self, cursor: &str) -> Result<Vec<Value>, Refused> {
        let Ok(read) = json::read(cursor) else {
            return Err(not_a_cursor());
        };
        let fits_order = read.as_map().is_some()
            && read.get("sort").and_then(Value::as_str) == Some(self.column.name.as_str())
            && read.get("desc").and_then(Value::as_bool) == Some(self.desc);
        let after = match read.get("after") {
            Some(Value::List(after)) if fits_order => after,
            _ => return Err(not_a_cursor()),
        };
        let keys = self.keys();
        if after.len() != keys.len() {
            return Err(not_a_cursor());
        }
        let mut out = Vec::with_capacity(keys.len());
        for (k, v) in keys.iter().zip(after) {
            let fits = match k.ty {
                Type::Long | Type::Time => matches!(v, Value::Long(_)),
                Type::Bool => matches!(v, Value::Bool(_)),
                Type::Text | Type::Inet => matches!(v, Value::Str(_)),
            };
            if !fits {
                return Err(not_a_cursor());
            }
            out.push(v.clone());
        }
        Ok(out)
    }
}

fn not_a_cursor() -> Refused {
    Refused::new(Refusal::Rules, "not a cursor")
}
