//! `fastrsc.backbone.store.StaffEditRows`: the `staff_edits` rows' answers (docs/staff-edits.md), each written only
//! while the edit is still open, so an answer comes once whatever repeats it. An edit made writes its staff row in
//! the same statement.

use crate::sql::{Conn, P, SqlError};

/// The edit `request_id` made by world `world` (0 the website), with what it read and left and its line, and its
/// staff row; false, and nothing written, when it is no longer open. Called in the transaction that stores the
/// edit: a world's save of the character, which commits only while the world holds its session. So whatever attempt
/// the world was posted, an edit it made is marked when the save storing it commits: the attempt is not tested, as
/// a later attempt posted to the same session finds the edit made there and makes nothing.
pub fn made(
    c: &mut Conn,
    world: i32,
    request_id: &str,
    before: &str,
    after: &str,
    line: &str,
) -> Result<bool, SqlError> {
    let n = c.update(
        "WITH u AS (UPDATE staff_edits SET status = 'applied', before = ?::jsonb, after = ?::jsonb, result = ?, retry_at = NULL, updated_at = now() WHERE request_id = ?::uuid AND status IN ('pending', 'missed') RETURNING request_id, account_id, character_id, issuer_name, issuer_user, op, before, after, result) INSERT INTO staff_actions (world, account_id, issuer, issuer_user_id, action, detail) SELECT ?, u.account_id, u.issuer_name, u.issuer_user, 'staff_edit', jsonb_build_object('request', u.request_id, 'realm', (SELECT r.name FROM characters ch JOIN realms r ON r.id = ch.realm WHERE ch.id = u.character_id), 'op', u.op, 'before', u.before, 'after', u.after, 'result', u.result) FROM u",
        &[P::str(before), P::str(after), P::str(line), P::str(request_id), P::Int(world)],
    )?;
    Ok(n == 1)
}

/// The edit `request_id` not made at `attempt`: refused with `line`, or missed where there is none; false when it
/// is no longer pending at that attempt.
pub fn not_made(c: &mut Conn, request_id: &str, attempt: i32, line: Option<&str>) -> Result<bool, SqlError> {
    let n = c.update(
        "UPDATE staff_edits SET status = ?, result = coalesce(?, result), updated_at = now() WHERE request_id = ?::uuid AND status = 'pending' AND attempt = ?",
        &[
            P::str(if line.is_some() { "refused" } else { "missed" }),
            P::Str(line.map(str::to_string)),
            P::str(request_id),
            P::Int(attempt),
        ],
    )?;
    Ok(n == 1)
}
