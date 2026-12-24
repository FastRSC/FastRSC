//! `fastrsc.server.persist.StaffEditDone`.

/// A staff edit a world made to its player (docs/staff-edits.md §4), which every save of the player carries until
/// one commits: a store that keeps staff edits marks the edit made in that save's transaction, only while the edit
/// is still the one posted (`attempt`) and not yet marked. `before` and `after` are JSON objects, `line` what its
/// outcome shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaffEditDone {
    pub request_id: String,
    pub attempt: i32,
    pub before: String,
    pub after: String,
    pub line: String,
}
