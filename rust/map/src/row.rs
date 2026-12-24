//! `fastrsc.map.Row`: a row of [`COLUMNS`] held flat, its numbers in one array, which columns hold a value in one
//! bitmask, and its four string columns' strings apart. A string column holds a string, every other a whole number, as
//! the feed's rows do. Java freezes the world's rows; here a row shared is an `Arc<Row>`, which nobody changes.
//!
//! [`Cell`] is a value of Java's `List<@Nullable Object>` rows and patches before they are checked: a whole number, a
//! string or null.

use std::fmt;
use std::sync::Arc;

/// `WorldWire.COLUMNS`: live-map's `WorldPool` row, then the flags, a player's group or an item's amount, and noted.
pub const COLUMNS: [&str; 22] = [
    "key",
    "id",
    "x",
    "z",
    "name",
    "dir",
    "inCombat",
    "hp",
    "maxHp",
    "combatLvl",
    "appearance",
    "skulled",
    "dmg",
    "dmgTick",
    "msg",
    "msgTick",
    "bubble",
    "bubbleTick",
    "flags",
    "group|amount",
    "noted",
    "worn",
];

pub const KEY: usize = 0;
pub const ID: usize = 1;
pub const X: usize = 2;
pub const Z: usize = 3;
pub const NAME: usize = 4;
pub const DIR: usize = 5;
pub const IN_COMBAT: usize = 6;
pub const HP: usize = 7;
pub const MAX_HP: usize = 8;
pub const COMBAT: usize = 9;
pub const LOOK: usize = 10;
pub const SKULLED: usize = 11;
pub const DMG: usize = 12;
pub const DMG_TICK: usize = 13;
pub const MSG: usize = 14;
pub const MSG_TICK: usize = 15;
pub const BUBBLE: usize = 16;
pub const BUBBLE_TICK: usize = 17;
pub const FLAGS: usize = 18;
pub const AMOUNT: usize = 19;
pub const NOTED: usize = 20;
pub const WORN: usize = 21;

/// `WorldWire.WIDTH`.
pub const WIDTH: usize = COLUMNS.len();

/// Each column's place among the string columns; -1 for a number's (`Row.STRING_AT`).
const STRING_AT: [i8; WIDTH] = {
    let mut at = [-1i8; WIDTH];
    at[NAME] = 0;
    at[LOOK] = 1;
    at[MSG] = 2;
    at[WORN] = 3;
    at
};

const STRINGS: usize = 4;

/// A value of a row or a patch as Java's lists hold it: `Long`, `String` or null.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum Cell {
    #[default]
    Null,
    Long(i64),
    Str(Arc<str>),
}

impl Cell {
    pub fn str(s: &str) -> Cell {
        Cell::Str(Arc::from(s))
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Cell::Null)
    }

    pub fn as_long(&self) -> Option<i64> {
        match self {
            Cell::Long(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Cell::Str(s) => Some(s),
            _ => None,
        }
    }
}

/// `String.valueOf` of the boxed value: a list's element as `AbstractCollection.toString` writes it.
impl fmt::Display for Cell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cell::Null => f.write_str("null"),
            Cell::Long(n) => write!(f, "{n}"),
            Cell::Str(s) => f.write_str(s),
        }
    }
}

/// `AbstractCollection.toString` of a list of cells: `[a, b, null]`.
pub fn list_string(cells: &[Cell]) -> String {
    let mut out = String::from("[");
    for (i, c) in cells.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&c.to_string());
    }
    out.push(']');
    out
}

#[derive(Clone, Default)]
pub struct Row {
    v: [i64; WIDTH],
    s: [Option<Arc<str>>; STRINGS],
    /// Bit `col`: the column holds a value.
    present: u64,
    size: usize,
}

impl Row {
    /// A row of `size` columns, every one null.
    pub fn new(size: usize) -> Row {
        assert!(size <= WIDTH, "a row of {size} columns");
        Row { size, ..Row::default() }
    }

    /// `Row.of`: `row`'s values, each of its column's kind.
    pub fn of(row: &[Cell]) -> Row {
        let mut out = Row::new(row.len());
        for (col, c) in row.iter().enumerate() {
            out.set(col, c.clone());
        }
        out
    }

    /// Whether column `col` is a string's.
    pub fn string_column(col: usize) -> bool {
        STRING_AT[col] >= 0
    }

    /// Reads the row's first number and its mask: its memory asked for, ahead of its use.
    pub fn touch(&self) -> i64 {
        self.v[0].wrapping_add(self.present as i64)
    }

    pub fn len(&self) -> usize {
        self.size
    }

    pub fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// Whether column `col` holds a value; false past the row's end.
    pub fn has(&self, col: usize) -> bool {
        col < self.size && (self.present >> col & 1) != 0
    }

    /// The number in column `col`, which must hold one.
    pub fn num(&self, col: usize) -> i64 {
        assert!(self.has(col) && STRING_AT[col] < 0, "column {col} holds no number: {self}");
        self.v[col]
    }

    /// The number in column `col`; `absent` for none.
    pub fn num_or(&self, col: usize, absent: i64) -> i64 {
        if self.has(col) && STRING_AT[col] < 0 { self.v[col] } else { absent }
    }

    /// The number in column `col`; none for none, past the end too (`FeedWorld.at` and a `Long` pattern).
    pub fn long(&self, col: usize) -> Option<i64> {
        if self.has(col) && STRING_AT[col] < 0 { Some(self.v[col]) } else { None }
    }

    /// The string in column `col`; none for none.
    pub fn str(&self, col: usize) -> Option<&str> {
        let at = STRING_AT[col];
        if at >= 0 && self.has(col) { self.s[at as usize].as_deref() } else { None }
    }

    /// The string in column `col`, shared; none for none.
    pub fn arc_str(&self, col: usize) -> Option<&Arc<str>> {
        let at = STRING_AT[col];
        if at >= 0 && self.has(col) { self.s[at as usize].as_ref() } else { None }
    }

    /// Whether column `col` holds the same here as in `o`, null and past the end alike.
    pub fn same_at(&self, o: &Row, col: usize) -> bool {
        let a = self.has(col);
        if a != o.has(col) {
            return false;
        }
        if !a {
            return true;
        }
        let at = STRING_AT[col];
        if at >= 0 { self.s[at as usize] == o.s[at as usize] } else { self.v[col] == o.v[col] }
    }

    /// `get(col)`, which must be within the row; null for a column holding none.
    pub fn get(&self, col: usize) -> Cell {
        assert!(col < self.size, "Index {col} out of bounds for length {}", self.size);
        self.at(col)
    }

    /// `FeedWorld.at`: column `col`'s value, null past the row's end.
    pub fn at(&self, col: usize) -> Cell {
        if !self.has(col) {
            return Cell::Null;
        }
        let at = STRING_AT[col];
        if at >= 0 { self.s[at as usize].clone().map_or(Cell::Null, Cell::Str) } else { Cell::Long(self.v[col]) }
    }

    /// `set(col, value)`: a value of the column's kind, or null.
    pub fn set(&mut self, col: usize, value: Cell) {
        assert!(col < self.size, "Index {col} out of bounds for length {}", self.size);
        let at = STRING_AT[col];
        match value {
            Cell::Null => {
                self.present &= !(1u64 << col);
                if at >= 0 {
                    self.s[at as usize] = None;
                }
            }
            Cell::Str(s) => {
                assert!(at >= 0, "column {col} holds whole numbers, not {s}");
                self.s[at as usize] = Some(s);
                self.present |= 1u64 << col;
            }
            Cell::Long(n) => {
                assert!(at < 0, "column {col} holds strings, not {n}");
                self.v[col] = n;
                self.present |= 1u64 << col;
            }
        }
    }

    /// Sets number column `col` to `n`.
    pub fn set_num(&mut self, col: usize, n: i64) {
        assert!(col < self.size, "Index {col} out of bounds for length {}", self.size);
        assert!(STRING_AT[col] < 0, "column {col} holds strings");
        self.v[col] = n;
        self.present |= 1u64 << col;
    }

    /// Sets string column `col` to `s`.
    pub fn set_str(&mut self, col: usize, s: Arc<str>) {
        self.set(col, Cell::Str(s));
    }

    /// Clears column `col`.
    pub fn clear(&mut self, col: usize) {
        assert!(col < self.size, "Index {col} out of bounds for length {}", self.size);
        self.present &= !(1u64 << col);
        let at = STRING_AT[col];
        if at >= 0 {
            self.s[at as usize] = None;
        }
    }

    /// Copies column `col` of `from`, null past its end, into this row's.
    pub fn copy_at(&mut self, from: &Row, col: usize) {
        assert!(col < self.size, "Index {col} out of bounds for length {}", self.size);
        if !from.has(col) {
            self.clear(col);
            return;
        }
        let at = STRING_AT[col];
        if at >= 0 {
            self.s[at as usize] = from.s[at as usize].clone();
        } else {
            self.v[col] = from.v[col];
        }
        self.present |= 1u64 << col;
    }

    /// Makes the row `n` columns long, the new ones null.
    pub fn resize(&mut self, n: usize) {
        assert!(n <= WIDTH, "a row of {n} columns");
        if n < self.size {
            self.present &= if n == 64 { u64::MAX } else { (1u64 << n) - 1 };
            for &at in &STRING_AT[n..self.size] {
                if at >= 0 {
                    self.s[at as usize] = None;
                }
            }
        }
        self.size = n;
    }

    /// The row without its trailing nulls, cut in place.
    pub fn cut(&mut self) -> &mut Row {
        let mask = if self.size == 64 { u64::MAX } else { (1u64 << self.size) - 1 };
        let live = self.present & mask;
        let n = if live == 0 { 0 } else { 64 - live.leading_zeros() as usize };
        self.resize(n);
        self
    }

    /// The row as Java's boxed list.
    pub fn cells(&self) -> Vec<Cell> {
        (0..self.size).map(|c| self.at(c)).collect()
    }
}

/// `Row.equals`: the same size and the same value in each column.
impl PartialEq for Row {
    fn eq(&self, o: &Row) -> bool {
        o.size == self.size && o.present == self.present && (0..self.size).all(|c| self.same_at(o, c))
    }
}

impl Eq for Row {}

/// `AbstractCollection.toString`.
impl fmt::Display for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&list_string(&self.cells()))
    }
}

impl fmt::Debug for Row {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
