//! `fastrsc.backbone.store.SessionTokenRows`: what a login's read, its claim, its logout and the world's beat do with
//! the session tokens' rows (`session_tokens`), and the website's and the operator's minting and revoking.

use crate::sql::{Conn, P, SqlError, get};
use fastrsc_server::login::session_tokens;
use fastrsc_server::persist::character_store::TokenKind;

/// The database's clock in ms.
pub const NOW_MS: &str = "(extract(epoch FROM clock_timestamp()) * 1000)::bigint";

/// A scalar subquery, true where the token whose SHA-256 is its first parameter opens the account `a` in the realm
/// of the character `c` now, null otherwise: of the account or of none (a launcher's or a runner's, every account),
/// still its user's, of that realm or every realm, not expired, and a hosted bot's token where its second parameter is
/// true, a hosted seat's login, and any other kind where it is false,
/// a deliberate deviation (design §2, D-hosted-engine).
pub fn opens() -> String {
    format!(
        "(SELECT true FROM session_tokens t WHERE t.token_hash = ? AND (t.account_id = a.id OR t.account_id IS NULL) AND t.user_id = a.user_id AND (t.realm IS NULL OR t.realm = c.realm) AND t.expires_ms > {NOW_MS} AND (t.kind = 'hosted') = ?)"
    )
}

/// True where the token `t` logged in a character a world holds now: a token in use, which never lapses while it
/// is.
pub const IN_USE: &str =
    "EXISTS (SELECT 1 FROM game_sessions s WHERE s.token_hash = t.token_hash AND s.world IS NOT NULL)";

/// The claim of a login token `hash` opened for account `account`, whose session in realm `realm` is now of epoch
/// `epoch`, in one transaction: used now, open for its idle time from now, and recorded as that epoch's opener on
/// that game session, so its revocation kicks it. False, with nothing written, when the token no longer opens the
/// account: revoked or lapsed since the login's read.
pub fn claimed(c: &mut Conn, hash: &[u8], account: i64, realm: i16, epoch: i64) -> Result<bool, SqlError> {
    let used = c.update(
        &format!(
            "UPDATE session_tokens t SET last_used_ms = {NOW_MS}, expires_ms = {NOW_MS} + idle_ms WHERE t.token_hash = ? AND t.expires_ms > {NOW_MS} AND (t.account_id IS NULL OR t.account_id = ?) AND t.user_id = (SELECT user_id FROM accounts WHERE id = ?)"
        ),
        &[P::Bytes(Some(hash.to_vec())), P::Long(account), P::Long(account)],
    )?;
    if used == 0 {
        return Ok(false);
    }
    c.update(
        "UPDATE game_sessions SET token_hash = ? WHERE account_id = ? AND realm = ? AND epoch = ?",
        &[P::Bytes(Some(hash.to_vec())), P::Long(account), P::Short(realm), P::Long(epoch)],
    )?;
    Ok(true)
}

/// The tokens that logged in the characters world `world`'s instance `instance` holds, used now and open for their
/// idle time from now, where half of it has passed: a session in use never lapses, however long it plays. How
/// many.
pub fn keep_open(c: &mut Conn, world: i32, instance: i64) -> Result<u64, SqlError> {
    c.update(
        &format!(
            "WITH k AS (SELECT t.token_hash FROM session_tokens t WHERE t.expires_ms < {NOW_MS} + t.idle_ms / 2 AND t.token_hash IN (SELECT s.token_hash FROM game_sessions s WHERE s.world = ? AND s.instance = ?) ORDER BY t.token_hash FOR UPDATE OF t) UPDATE session_tokens t SET last_used_ms = {NOW_MS}, expires_ms = {NOW_MS} + t.idle_ms FROM k WHERE t.token_hash = k.token_hash"
        ),
        &[P::Int(world), P::Long(instance)],
    )
}

/// What the token whose SHA-256 is `hash` opens now: nothing once revoked, or lapsed and in use nowhere; the
/// website's browser client's for a browser token minted for one of its sessions; else a sign-in's. With its user's
/// number, 0 for nothing.
pub fn kind(c: &mut Conn, hash: &[u8]) -> Result<(TokenKind, i64), SqlError> {
    let rows = c.query(
        &format!(
            "SELECT t.kind = 'browser' AND t.website_session IS NOT NULL, coalesce(t.user_id, 0) FROM session_tokens t WHERE t.token_hash = ? AND t.kind <> 'hosted' AND (t.expires_ms > {NOW_MS} OR {IN_USE})"
        ),
        &[P::Bytes(Some(hash.to_vec()))],
    )?;
    Ok(match rows.first() {
        None => (TokenKind::None, 0),
        Some(row) if get::bool(row, 1)? => (TokenKind::Browser, get::long(row, 2)?),
        Some(row) => (TokenKind::Session, get::long(row, 2)?),
    })
}

/// Keeps `token` as a hosted bot's (docs/hosted-engine.md): it opens the character of the account named `username` on
/// `realm` to a seat of the hosted engine's link alone, for `unused_ms` unused and `idle_ms` past each use. False for
/// no such account. A deliberate deviation (design §2, D-hosted-engine).
pub fn keep_hosted(
    c: &mut Conn,
    username: &str,
    realm: i16,
    token: &str,
    unused_ms: i64,
    idle_ms: i64,
) -> Result<bool, SqlError> {
    let n = c.update(
        &format!(
            "INSERT INTO session_tokens (token_hash, kind, account_id, user_id, realm, created_ms, expires_ms, idle_ms) SELECT ?, 'hosted', a.id, a.user_id, ?, n.ms, n.ms + ?, ? FROM accounts a, (SELECT {NOW_MS} AS ms) n WHERE lower(a.username) = lower(?)"
        ),
        &[
            P::Bytes(Some(session_tokens::digest(token).to_vec())),
            P::Short(realm),
            P::Long(unused_ms),
            P::Long(idle_ms),
            P::str(username),
        ],
    )?;
    Ok(n == 1)
}

/// `SessionTokenRows.keepLink`: keeps `token` as a session token of `username`'s user, for every realm and bound to no
/// website session, opening a link and a login for `unused_ms` from now and `idle_ms` after each use: a host's, under
/// the test capability. False for no such account.
pub fn keep_link(c: &mut Conn, username: &str, token: &str, unused_ms: i64, idle_ms: i64) -> Result<bool, SqlError> {
    let n = c.update(
        &format!(
            "INSERT INTO session_tokens (token_hash, kind, account_id, user_id, created_ms, expires_ms, idle_ms) SELECT ?, 'browser', a.id, a.user_id, n.ms, n.ms + ?, ? FROM accounts a, {ONE_NOW} WHERE lower(a.username) = lower(?)"
        ),
        &[
            P::Bytes(Some(session_tokens::digest(token).to_vec())),
            P::Long(unused_ms),
            P::Long(idle_ms),
            P::str(username),
        ],
    )?;
    Ok(n == 1)
}

/// The logout of a login token `hash` opened: open for its idle time from now.
pub fn logged_out(c: &mut Conn, hash: &[u8]) -> Result<(), SqlError> {
    c.update(
        &format!("UPDATE session_tokens SET expires_ms = {NOW_MS} + idle_ms WHERE token_hash = ?"),
        &[P::Bytes(Some(hash.to_vec()))],
    )?;
    Ok(())
}

// ---- the website's and the operator's: minting, revoking and what a revocation logs out ----

/// `SessionTokenRows.ONE_NOW`: [`NOW_MS`] read once, as `n.ms`: a row's times made from it agree to the ms, which two
/// reads of the clock in one statement need not.
const ONE_NOW: &str = "(SELECT (extract(epoch FROM clock_timestamp()) * 1000)::bigint AS ms) n";

/// `SessionTokens.mint(RANDOM)` of the operating system's random bytes.
fn minted() -> String {
    (crate::hosted_desired::secure_mint())()
}

/// `SessionTokenRows.mintBrowser` (SessionTokenRows.java:50-70): a new browser token of account `account` of user
/// `user` in realm `realm`, bound to website session `session`, opening a login for `unused_ms` from now, `idle_ms`
/// after each use; its text, which only the caller ever holds. Expired tokens of the user that no world holds a login
/// of are deleted first.
pub fn mint_browser(
    c: &mut Conn,
    user: i64,
    account: i64,
    realm: i16,
    session: &str,
    unused_ms: i64,
    idle_ms: i64,
) -> Result<String, SqlError> {
    c.update(
        &format!("DELETE FROM session_tokens t WHERE t.user_id = ? AND t.expires_ms <= {NOW_MS} AND NOT {IN_USE}"),
        &[P::Long(user)],
    )?;
    let token = minted();
    c.update(
        &format!(
            "INSERT INTO session_tokens (token_hash, kind, account_id, user_id, realm, website_session, created_ms, expires_ms, idle_ms) SELECT ?, 'browser', ?, ?, ?, ?, n.ms, n.ms + ?, ? FROM {ONE_NOW}"
        ),
        &[
            P::Bytes(Some(session_tokens::digest(&token).to_vec())),
            P::Long(account),
            P::Long(user),
            P::Short(realm),
            P::str(session),
            P::Long(unused_ms),
            P::Long(idle_ms),
        ],
    )?;
    Ok(token)
}

/// `SessionTokenRows.mintFor` (SessionTokenRows.java:97-109): a new login token of account `account` of user `user`,
/// for every realm and bound to no website session, opening a login for `unused_ms` from now and `idle_ms` after each
/// use; its text. The operator's, for bots that open their channels with a token (docs/bot-transport.md §4).
pub fn mint_for(c: &mut Conn, user: i64, account: i64, unused_ms: i64, idle_ms: i64) -> Result<String, SqlError> {
    let token = minted();
    c.update(
        &format!(
            "INSERT INTO session_tokens (token_hash, kind, account_id, user_id, created_ms, expires_ms, idle_ms) SELECT ?, 'browser', ?, ?, n.ms, n.ms + ?, ? FROM {ONE_NOW}"
        ),
        &[
            P::Bytes(Some(session_tokens::digest(&token).to_vec())),
            P::Long(account),
            P::Long(user),
            P::Long(unused_ms),
            P::Long(idle_ms),
        ],
    )?;
    Ok(token)
}

/// `SessionTokenRows.revokeAll` (SessionTokenRows.java:112-117): every token of user `user` deleted; how many.
pub fn revoke_all(c: &mut Conn, user: i64) -> Result<u64, SqlError> {
    c.update("DELETE FROM session_tokens WHERE user_id = ?", &[P::Long(user)])
}

/// `SessionTokenRows.Minted`: a token minted: its handle, and its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Minted {
    pub handle: String,
    pub token: String,
}

/// `SessionTokenRows.mintSession` (SessionTokenRows.java:152-169): a new session token of user `user`, of kind `kind`
/// (`launcher` or `runner`), called `label`, first used from `ip`: it opens every account of the user in every realm,
/// and the launcher's API, until it goes unused for `idle_ms`. Its handle and its text.
pub fn mint_session(
    c: &mut Conn,
    user: i64,
    kind: &str,
    label: &str,
    ip: Option<&str>,
    idle_ms: i64,
) -> Result<Minted, SqlError> {
    let token = minted();
    let rows = c.query(
        &format!(
            "INSERT INTO session_tokens (token_hash, kind, user_id, created_ms, last_used_ms, expires_ms, idle_ms, label, last_ip) SELECT ?, ?, ?, n.ms, n.ms, n.ms + ?, ?, ?, ? FROM {ONE_NOW} RETURNING handle"
        ),
        &[
            P::Bytes(Some(session_tokens::digest(&token).to_vec())),
            P::str(kind),
            P::Long(user),
            P::Long(idle_ms),
            P::Long(idle_ms),
            P::str(label),
            P::str(ip.unwrap_or("")),
        ],
    )?;
    let row = rows.first().ok_or_else(|| SqlError::new(None, "an insert returned no row"))?;
    Ok(Minted { handle: get::string(row, 1)?, token })
}

/// `openedBy` (SessionTokenRows.java:186-203): the names of the accounts whose game session, held by a world now, a
/// token `condition` selects logged in (a condition on `session_tokens t` with its `params`), in name order; the
/// tokens' rows locked first, to the end of the caller's transaction.
pub fn opened_by(c: &mut Conn, condition: &str, params: &[P]) -> Result<Vec<String>, SqlError> {
    c.query(&format!("SELECT 1 FROM session_tokens t WHERE {condition} ORDER BY t.token_hash FOR UPDATE"), params)?;
    let found = c.query(
        &format!(
            "SELECT DISTINCT a.username FROM game_sessions s JOIN accounts a ON a.id = s.account_id WHERE s.world IS NOT NULL AND s.token_hash IN (SELECT t.token_hash FROM session_tokens t WHERE {condition}) ORDER BY a.username"
        ),
        params,
    )?;
    found.iter().map(|rs| get::string(rs, 1)).collect()
}

/// `SessionTokenRows.sweep` (SessionTokenRows.java:232-237): the launcher's and runners' tokens lapsed and in use
/// nowhere deleted, every user's; how many.
pub fn sweep(c: &mut Conn) -> Result<u64, SqlError> {
    c.update(
        &format!(
            "DELETE FROM session_tokens t WHERE t.kind IN ('launcher', 'runner') AND t.expires_ms <= {NOW_MS} AND NOT {IN_USE}"
        ),
        &[],
    )
}
