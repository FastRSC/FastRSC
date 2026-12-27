package fastrsc.backbone.store;

import fastrsc.server.login.SessionTokens;
import java.security.SecureRandom;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.SQLException;

/**
 * The session tokens' rows ({@code session_tokens}, {@link SessionTokens}): one a token, its SHA-256 the key, of one user. A
 * browser token is bound to one account, to a realm, and to the website session that minted it; a launcher's or a
 * runner's (docs/launcher.md §4) is its sign-in itself, opening every account of its user in every realm. Every time is
 * the database's clock, so the website that mints a token and the worlds that take it read one clock.
 *
 * <p>A token opens a login while {@code expires_ms} is ahead. Each claim of a login it opened, and that login's
 * logout, move {@code expires_ms} to {@code idle_ms} from then: a client that holds it logs in again after a lost
 * connection with the credentials it holds, as the client's reconnect does (mudclient.java:15054-15068).
 */
public final class SessionTokenRows {

    private SessionTokenRows() {}

    /** The database's clock in ms. */
    public static final String NOW_MS = "(extract(epoch FROM clock_timestamp()) * 1000)::bigint";

    /**
     * {@link #NOW_MS} read once, as {@code n.ms}: a row's times made from it agree to the ms, which two reads of the clock
     * in one statement need not.
     */
    private static final String ONE_NOW = "(SELECT " + NOW_MS + " AS ms) n";

    /**
     * A scalar subquery, true where the token whose SHA-256 is its first parameter opens the account {@code a} (of {@link
     * CharacterRows#ACCOUNTS}) in the realm of the character {@code c} now, null otherwise: of the account or of none (a
     * launcher's or a runner's, every account), still its user's, of that realm or every realm, not expired, and a hosted
     * bot's token where its second parameter is true, a hosted seat's login, and any other kind where it is false
     * (D-hosted-engine).
     */
    static final String OPENS = "(SELECT true FROM session_tokens t WHERE t.token_hash = ? AND (t.account_id = a.id OR t.account_id IS NULL)"
            + " AND t.user_id = a.user_id AND (t.realm IS NULL OR t.realm = c.realm) AND t.expires_ms > " + NOW_MS
            + " AND (t.kind = 'hosted') = ?)";

    private static final SecureRandom RANDOM = new SecureRandom();

    /**
     * A new browser token of account {@code account} of user {@code user} in realm {@code realm}, bound to website session
     * {@code session}, opening a login for {@code unusedMs} from now, {@code idleMs} after each use; its text, which only
     * the caller ever holds. Expired tokens of the user that no world holds a login of are deleted first.
     */
    public static String mintBrowser(Connection c, long user, long account, short realm, String session, long unusedMs, long idleMs)
            throws SQLException {
        try (PreparedStatement p = c.prepareStatement("DELETE FROM session_tokens t WHERE t.user_id = ? AND t.expires_ms <= " + NOW_MS
                + " AND NOT " + IN_USE)) {
            p.setLong(1, user);
            p.executeUpdate();
        }
        String token = SessionTokens.mint(RANDOM);
        try (PreparedStatement p = c.prepareStatement("INSERT INTO session_tokens (token_hash, kind, account_id, user_id, realm,"
                + " website_session, created_ms, expires_ms, idle_ms) SELECT ?, 'browser', ?, ?, ?, ?, n.ms, n.ms + ?, ? FROM " + ONE_NOW)) {
            p.setBytes(1, SessionTokens.digest(token));
            p.setLong(2, account);
            p.setLong(3, user);
            p.setShort(4, realm);
            p.setString(5, session);
            p.setLong(6, unusedMs);
            p.setLong(7, idleMs);
            p.executeUpdate();
        }
        return token;
    }

    /**
     * Keeps {@code token} as a hosted bot's (docs/hosted-engine.md): it opens the character of the account named
     * {@code username} on {@code realm} to a seat of the hosted engine's link alone, for {@code unusedMs} unused and
     * {@code idleMs} past each use. False for no such account. A deliberate deviation (design §2, D-hosted-engine).
     */
    public static boolean keepHosted(Connection c, String username, short realm, String token, long unusedMs, long idleMs)
            throws SQLException {
        try (PreparedStatement p = c.prepareStatement("INSERT INTO session_tokens (token_hash, kind, account_id, user_id, realm,"
                + " created_ms, expires_ms, idle_ms) SELECT ?, 'hosted', a.id, a.user_id, ?, n.ms, n.ms + ?, ? FROM accounts a, "
                + ONE_NOW + " WHERE lower(a.username) = lower(?)")) {
            p.setBytes(1, SessionTokens.digest(token));
            p.setShort(2, realm);
            p.setLong(3, unusedMs);
            p.setLong(4, idleMs);
            p.setString(5, username);
            return p.executeUpdate() == 1;
        }
    }

    /**
     * Keeps {@code token} as a session token of {@code username}'s user, for every realm and bound to no website session,
     * opening a link and a login for {@code unusedMs} from now and {@code idleMs} after each use: a host's, under the test
     * capability. False for no such account.
     */
    public static boolean keepLink(Connection c, String username, String token, long unusedMs, long idleMs) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("INSERT INTO session_tokens (token_hash, kind, account_id, user_id,"
                + " created_ms, expires_ms, idle_ms) SELECT ?, 'browser', a.id, a.user_id, n.ms, n.ms + ?, ? FROM accounts a, "
                + ONE_NOW + " WHERE lower(a.username) = lower(?)")) {
            p.setBytes(1, SessionTokens.digest(token));
            p.setLong(2, unusedMs);
            p.setLong(3, idleMs);
            p.setString(4, username);
            return p.executeUpdate() == 1;
        }
    }

    /**
     * A new login token of account {@code account} of user {@code user}, for every realm and bound to no website session,
     * opening a login for {@code unusedMs} from now and {@code idleMs} after each use; its text. The operator's, for bots
     * that open their channels with a token (docs/bot-transport.md §4) until the launcher's sign-in mints them: of the
     * browser kind, which a login takes in the password's place as any token.
     */
    public static String mintFor(Connection c, long user, long account, long unusedMs, long idleMs) throws SQLException {
        String token = SessionTokens.mint(RANDOM);
        try (PreparedStatement p = c.prepareStatement("INSERT INTO session_tokens (token_hash, kind, account_id, user_id, created_ms,"
                + " expires_ms, idle_ms) SELECT ?, 'browser', ?, ?, n.ms, n.ms + ?, ? FROM " + ONE_NOW)) {
            p.setBytes(1, SessionTokens.digest(token));
            p.setLong(2, account);
            p.setLong(3, user);
            p.setLong(4, unusedMs);
            p.setLong(5, idleMs);
            p.executeUpdate();
        }
        return token;
    }

    /** Every token of user {@code user} deleted; how many. */
    public static int revokeAll(Connection c, long user) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("DELETE FROM session_tokens WHERE user_id = ?")) {
            p.setLong(1, user);
            return p.executeUpdate();
        }
    }

    /**
     * The claim of a login token {@code hash} opened for account {@code account}, whose session in realm {@code realm} is
     * now of epoch {@code epoch}, in one transaction: used now, open for its idle time from now, and recorded as that
     * epoch's opener on that game session ({@code game_sessions.token_hash}), so its revocation kicks it. False, with nothing written,
     * when the token no longer opens the account: revoked or lapsed since the login's read. The token's row lock orders it against a revocation, which locks the rows first ({@link
     * #openedBy}): a claim that commits first is seen and kicked, one after finds no row.
     */
    static boolean claimed(Connection c, byte[] hash, long account, short realm, long epoch) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("UPDATE session_tokens t SET last_used_ms = " + NOW_MS + ", expires_ms = "
                + NOW_MS + " + idle_ms WHERE t.token_hash = ? AND t.expires_ms > " + NOW_MS + " AND (t.account_id IS NULL OR"
                + " t.account_id = ?) AND t.user_id = (SELECT user_id FROM accounts WHERE id = ?)")) {
            p.setBytes(1, hash);
            p.setLong(2, account);
            p.setLong(3, account);
            if (p.executeUpdate() == 0) {
                return false;
            }
        }
        try (PreparedStatement p = c.prepareStatement("UPDATE game_sessions SET token_hash = ? WHERE account_id = ? AND realm = ? AND epoch = ?")) {
            p.setBytes(1, hash);
            p.setLong(2, account);
            p.setShort(3, realm);
            p.setLong(4, epoch);
            p.executeUpdate();
        }
        return true;
    }

    /**
     * A new session token of user {@code user}, of kind {@code kind} ({@code launcher} or {@code runner}), called {@code
     * label}, first used from {@code ip}: it opens every account of the user in every realm, and the launcher's API, until
     * it goes unused for {@code idleMs}. Its id and its text, which only the caller ever holds.
     */
    public static Minted mintSession(Connection c, long user, String kind, String label, String ip, long idleMs) throws SQLException {
        String token = SessionTokens.mint(RANDOM);
        try (PreparedStatement p = c.prepareStatement("INSERT INTO session_tokens (token_hash, kind, user_id, created_ms, last_used_ms,"
                + " expires_ms, idle_ms, label, last_ip) SELECT ?, ?, ?, n.ms, n.ms, n.ms + ?, ?, ?, ? FROM " + ONE_NOW
                + " RETURNING handle")) {
            p.setBytes(1, SessionTokens.digest(token));
            p.setString(2, kind);
            p.setLong(3, user);
            p.setLong(4, idleMs);
            p.setLong(5, idleMs);
            p.setString(6, label);
            p.setString(7, ip == null ? "" : ip);
            try (java.sql.ResultSet rs = p.executeQuery()) {
                rs.next();
                return new Minted(rs.getString(1), token);
            }
        }
    }

    /** A token minted: its handle, and its text. */
    public record Minted(String handle, String token) {}

    /** A statement's parameters set. */
    @FunctionalInterface
    public interface Params {
        void set(PreparedStatement p) throws SQLException;
    }

    /**
     * The names of the accounts whose game session, held by a world now, was logged in by a token {@code where} selects
     * (a condition on {@code session_tokens t}, its parameters set by {@code params}): what revoking those tokens logs out. The
     * tokens' rows are locked first, to the end of the caller's transaction, which then deletes them: a claim naming one
     * of them the opener ({@link #claimed}) has committed and is read here, or waits and then finds no row.
     */
    public static java.util.List<String> openedBy(Connection c, String where, Params params) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT 1 FROM session_tokens t WHERE " + where + " ORDER BY t.token_hash FOR UPDATE")) {
            params.set(p);
            p.executeQuery().close();
        }
        java.util.List<String> out = new java.util.ArrayList<>();
        try (PreparedStatement p = c.prepareStatement("SELECT DISTINCT a.username FROM game_sessions s JOIN accounts a ON a.id = s.account_id"
                + " WHERE s.world IS NOT NULL AND s.token_hash IN"
                + " (SELECT t.token_hash FROM session_tokens t WHERE " + where + ") ORDER BY a.username")) {
            params.set(p);
            try (java.sql.ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    out.add(rs.getString(1));
                }
            }
        }
        return out;
    }

    /**
     * True where the token {@code t} logged in a character a world holds now: a token in use, which never lapses while it is
     * ({@link #keepOpen}).
     */
    public static final String IN_USE = "EXISTS (SELECT 1 FROM game_sessions s WHERE s.token_hash = t.token_hash AND s.world IS NOT NULL)";

    /**
     * The tokens that logged in the characters world {@code world}'s instance {@code instance} holds, used now and open for
     * their idle time from now, where half of it has passed: a session in use never lapses, however long it plays. How many.
     * The rows are locked in the order a revocation locks them ({@link #openedBy}).
     */
    public static int keepOpen(Connection c, int world, long instance) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("WITH k AS (SELECT t.token_hash FROM session_tokens t WHERE t.expires_ms < " + NOW_MS
                + " + t.idle_ms / 2 AND t.token_hash IN (SELECT s.token_hash FROM game_sessions s"
                + " WHERE s.world = ? AND s.instance = ?) ORDER BY t.token_hash FOR UPDATE OF t)"
                + " UPDATE session_tokens t SET last_used_ms = " + NOW_MS + ", expires_ms = " + NOW_MS + " + t.idle_ms FROM k"
                + " WHERE t.token_hash = k.token_hash")) {
            p.setInt(1, world);
            p.setLong(2, instance);
            return p.executeUpdate();
        }
    }

    /**
     * The launcher's and runners' tokens lapsed and in use nowhere deleted, every user's; how many. A browser token's are
     * its user's next mint's ({@link #mintBrowser}).
     */
    public static int sweep(Connection c) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("DELETE FROM session_tokens t WHERE t.kind IN ('launcher', 'runner') AND t.expires_ms <= "
                + NOW_MS + " AND NOT " + IN_USE)) {
            return p.executeUpdate();
        }
    }

    /**
     * What the token whose SHA-256 is {@code hash} opens now: {@code NONE} once revoked, or lapsed and in use nowhere (a
     * session in use never lapses, {@link #IN_USE}, even where a world out of reach of {@link #keepOpen} for a while left
     * its expiry past, so its links' players are not logged out for it); {@code BROWSER} for a browser token the website
     * minted for one of its sessions ({@link #mintBrowser}); else {@code SESSION}, a launcher's or a runner's sign-in, or a
     * token the operator minted ({@link #mintFor}). With its user's number, 0 for nothing.
     */
    public static SessionTokens.Opens kind(Connection c, byte[] hash) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT t.kind = 'browser' AND t.website_session IS NOT NULL, coalesce(t.user_id, 0)"
                + " FROM session_tokens t WHERE t.token_hash = ? AND t.kind <> 'hosted' AND (t.expires_ms > " + NOW_MS + " OR " + IN_USE
                + ")")) {
            p.setBytes(1, hash);
            try (java.sql.ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return SessionTokens.Opens.of(SessionTokens.Kind.NONE);
                }
                return new SessionTokens.Opens(rs.getBoolean(1) ? SessionTokens.Kind.BROWSER : SessionTokens.Kind.SESSION, rs.getLong(2));
            }
        }
    }

    /** The logout of a login token {@code hash} opened: open for its idle time from now. */
    static void loggedOut(Connection c, byte[] hash) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("UPDATE session_tokens SET expires_ms = " + NOW_MS + " + idle_ms WHERE token_hash = ?")) {
            p.setBytes(1, hash);
            p.executeUpdate();
        }
    }
}
