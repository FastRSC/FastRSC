//! `fastrsc.server.persist.Handover`.

/// An item passed from one character to another, for the store to keep with the save of the one that took it
/// (docs/item-integrity.md §14.6): `pass` the save pass it happened before, `pair` the number its two sides share in
/// the world's audit log, `giver` and `taker` character ids, `amount` above zero, `cause` as the audit log names
/// it, `time_ms` the wall clock then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handover {
    pub pass: i64,
    pub pair: i64,
    pub giver: i64,
    pub taker: i64,
    pub item: i32,
    pub noted: bool,
    pub amount: i64,
    pub cause: String,
    pub time_ms: i64,
}
