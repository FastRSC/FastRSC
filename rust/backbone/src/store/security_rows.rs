//! An account's security rows, as `PgCharacterStore`'s security calls write and read them
//! (PgCharacterStore.java:1516-1720): the game password with the two before it, the recovery questions and a pending
//! change of them, the contact details, the security changes and the recovery attempts.

use crate::sql::{Conn, Failure, P, SqlError, get};
use crate::store::character_rows as rows;
use crate::store::session_token_rows as tokens;
use fastrsc_server::persist::character_store::{ContactDetails, ForRecovery, LoginData, Recovery, SecurityChange};
use fastrsc_server::persist::errors::StoreError;

/// `accountId` (PgCharacterStore.java:879-889): the account's id by its name, any case; none is an `SQLException`.
pub fn account_id(c: &mut Conn, username: &str) -> Result<i64, Failure> {
    let found = c.query("SELECT id FROM accounts WHERE lower(username) = lower(?)", &[P::str(username)])?;
    match found.first() {
        Some(rs) => Ok(get::long(rs, 1)?),
        None => Err(Failure::Sql(SqlError::new(None, format!("no account {username}")))),
    }
}

/// `changePassword` (PgCharacterStore.java:1516-1553): the user's game password, every account of theirs, a
/// deliberate deviation (design §2, D-user-state); with `previous`, the password before kept on every account of
/// the user that has recovery questions, the one before that as the earlier (PasswordChangeRequest.java:95-103).
/// The logins its session tokens opened, the account changing it kept, are logged out first
/// (`AccountRows.logOutTokenLogins`): such a logout is an account change that kicks, which the account rows have
/// not built.
pub fn change_password(c: &mut Conn, username: &str, hash: &str, previous: Option<&str>) -> Result<(), Failure> {
    let id = account_id(c, username)?;
    let found = c.query("SELECT user_id FROM accounts WHERE id = ?", &[P::Long(id)])?;
    let user = get::long(found.first().ok_or_else(|| SqlError::new(None, "ResultSet is empty"))?, 1)?;
    let names = tokens::opened_by(c, "t.user_id = ?", &[P::Long(user)])?;
    if names.iter().any(|n| !n.eq_ignore_ascii_case(username)) {
        return Err(Failure::Thrown(StoreError::Unreachable(
            "not built: a password change that logs out the logins its user's session tokens opened".to_string(),
        )));
    }
    c.update("UPDATE users SET password = ? WHERE id = ?", &[P::str(hash), P::Long(user)])?;
    if let Some(previous) = previous {
        c.update(
            "UPDATE account_recovery SET earlier_pass = previous_pass, previous_pass = ? WHERE NOT pending AND account_id IN (SELECT id FROM accounts WHERE user_id = ?)",
            &[P::str(previous), P::Long(user)],
        )?;
    }
    Ok(())
}

/// `contactDetails` (PgCharacterStore.java:1555-1568).
pub fn contact_details(c: &mut Conn, username: &str) -> Result<Option<ContactDetails>, Failure> {
    let id = account_id(c, username)?;
    let found = c.query(
        "SELECT full_name, zip_code, country, email, modified_ws, ip FROM account_contact_details WHERE account_id = ?",
        &[P::Long(id)],
    )?;
    let Some(rs) = found.first() else { return Ok(None) };
    Ok(Some(ContactDetails {
        full_name: get::string(rs, 1)?,
        zip_code: get::string(rs, 2)?,
        country: get::string(rs, 3)?,
        email: get::string(rs, 4)?,
        date_modified: get::long(rs, 5)?,
        ip: get::string(rs, 6)?,
    }))
}

/// `putContactDetails` (PgCharacterStore.java:1570-1590): the row inserted, else updated.
pub fn put_contact_details(c: &mut Conn, username: &str, d: &ContactDetails, insert: bool) -> Result<(), Failure> {
    let id = account_id(c, username)?;
    let sql = if insert {
        "INSERT INTO account_contact_details (full_name, zip_code, country, email, modified_ws, ip, account_id) VALUES (?, ?, ?, ?, ?, ?, ?)"
    } else {
        "UPDATE account_contact_details SET full_name = ?, zip_code = ?, country = ?, email = ?, modified_ws = ?, ip = ? WHERE account_id = ?"
    };
    c.update(
        sql,
        &[
            P::str(&d.full_name),
            P::str(&d.zip_code),
            P::str(&d.country),
            P::str(&d.email),
            P::Long(d.date_modified),
            P::str(&d.ip),
            P::Long(id),
        ],
    )?;
    Ok(())
}

/// The questions' text, each element present, as `List.of` takes them.
fn texts(rs: &tokio_postgres::Row, column: usize) -> Result<Vec<String>, Failure> {
    get::strings(rs, column)?
        .into_iter()
        .map(|s| s.ok_or_else(|| Failure::Thrown(StoreError::IllegalState("a null in a recovery array".to_string()))))
        .collect()
}

/// `recovery(rs, at, pending)` (PgCharacterStore.java:1592-1596): questions, answers, set_ws, set_ip, previous_pass,
/// earlier_pass from `at`; a pending change keeps no passwords.
fn recovery_at(rs: &tokio_postgres::Row, at: usize, pending: bool) -> Result<Recovery, Failure> {
    Ok(Recovery {
        questions: texts(rs, at)?,
        answers: texts(rs, at + 1)?,
        date_set: get::long(rs, at + 2)?,
        ip_set: get::string(rs, at + 3)?,
        previous: if pending { None } else { get::opt_string(rs, at + 4)? },
        earlier: if pending { None } else { get::opt_string(rs, at + 5)? },
    })
}

/// `recovery` (PgCharacterStore.java:1598-1611): the questions set, or the pending change of them.
pub fn recovery(c: &mut Conn, username: &str, pending: bool) -> Result<Option<Recovery>, Failure> {
    let found = c.query(
        "SELECT r.questions, r.answers, r.set_ws, r.set_ip, r.previous_pass, r.earlier_pass FROM accounts a JOIN account_recovery r ON r.account_id = a.id AND r.pending = ? WHERE lower(a.username) = lower(?)",
        &[P::Bool(pending), P::str(username)],
    )?;
    found.first().map(|rs| recovery_at(rs, 1, pending)).transpose()
}

/// `addRecovery` (PgCharacterStore.java:1613-1629).
pub fn add_recovery(c: &mut Conn, username: &str, r: &Recovery, pending: bool) -> Result<(), Failure> {
    let id = account_id(c, username)?;
    c.update(
        "INSERT INTO account_recovery (account_id, pending, questions, answers, set_ws, set_ip) VALUES (?, ?, ?, ?, ?, ?)",
        &[
            P::Long(id),
            P::Bool(pending),
            P::Texts(r.questions.clone()),
            P::Texts(r.answers.clone()),
            P::Long(r.date_set),
            P::str(&r.ip_set),
        ],
    )?;
    Ok(())
}

/// `cancelRecoveryChange` (PgCharacterStore.java:1631-1641).
pub fn cancel_recovery_change(c: &mut Conn, username: &str) -> Result<(), Failure> {
    let id = account_id(c, username)?;
    c.update("DELETE FROM account_recovery WHERE account_id = ? AND pending", &[P::Long(id)])?;
    Ok(())
}

/// `addSecurityChange` (PgCharacterStore.java:1643-1659): the row, with the world that wrote it.
pub fn add_security_change(c: &mut Conn, username: &str, world: i32, change: &SecurityChange) -> Result<(), Failure> {
    let id = account_id(c, username)?;
    c.update(
        "INSERT INTO account_security_changes (account_id, world, event, at_ws, ip, message) VALUES (?, ?, ?, ?, ?, ?)",
        &[
            P::Long(id),
            P::Int(world),
            P::str(&change.event),
            P::Long(change.time_sec),
            P::str(&change.ip),
            P::str(&change.message),
        ],
    )?;
    Ok(())
}

/// `securityChanges` (PgCharacterStore.java:1661-1677): the account's rows in the order they were written.
pub fn security_changes(c: &mut Conn, username: &str) -> Result<Vec<SecurityChange>, Failure> {
    let id = account_id(c, username)?;
    let found = c.query(
        "SELECT event, at_ws, ip, message FROM account_security_changes WHERE account_id = ? ORDER BY id",
        &[P::Long(id)],
    )?;
    let mut out = Vec::with_capacity(found.len());
    for rs in &found {
        out.push(SecurityChange {
            event: get::string(rs, 1)?,
            time_sec: get::long(rs, 2)?,
            ip: get::string(rs, 3)?,
            message: get::string(rs, 4)?,
        });
    }
    Ok(out)
}

/// `forRecovery` (PgCharacterStore.java:1679-1704): the account's password, legacy salt and ban, its recovery
/// questions, and whether a world instance that is up and whose heartbeat is within `expiry` seconds holds its
/// session, in one statement.
pub fn for_recovery(c: &mut Conn, username: &str, expiry: f64) -> Result<Option<ForRecovery>, Failure> {
    let found = c.query(
        &format!(
            "SELECT u.password, u.password_salt, u.banned_until_ms, r.questions, r.answers, r.set_ws, r.set_ip, r.previous_pass, r.earlier_pass, EXISTS (SELECT 1 FROM game_sessions s JOIN worlds w ON w.number = s.world AND w.instance = s.instance AND w.up AND w.heartbeat > now() - make_interval(secs => ?) WHERE s.account_id = a.id) FROM {} LEFT JOIN account_recovery r ON r.account_id = a.id AND NOT r.pending WHERE lower(a.username) = lower(?)",
            rows::ACCOUNTS
        ),
        &[P::Double(expiry), P::str(username)],
    )?;
    let Some(rs) = found.first() else { return Ok(None) };
    let questions = if get::is_null(rs, 4)? { None } else { Some(recovery_at(rs, 4, false)?) };
    Ok(Some(ForRecovery {
        data: LoginData { password: get::string(rs, 1)?, salt: get::string(rs, 2)?, banned: get::long(rs, 3)? },
        recovery: questions,
        online: get::bool(rs, 10)?,
    }))
}

/// `addRecoveryAttempt` (PgCharacterStore.java:1706-1720).
pub fn add_recovery_attempt(c: &mut Conn, username: &str, time_sec: i64, ip: &str) -> Result<(), Failure> {
    let id = account_id(c, username)?;
    c.update(
        "INSERT INTO account_recovery_attempts (account_id, username, at_ws, ip) VALUES (?, ?, ?, ?)",
        &[P::Long(id), P::str(username), P::Long(time_sec), P::str(ip)],
    )?;
    Ok(())
}
