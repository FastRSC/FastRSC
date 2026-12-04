package fastrsc.backbone.store;

import fastrsc.server.persist.LoginHistory;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.SQLException;
import java.sql.Types;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Where a world's login history goes (V6__login_history.sql): its sessions' opens into {@code game_session_log}, their
 * closes onto those rows, and its refused logins into {@code login_refusals}, a batch in one transaction on a connection
 * that commits without waiting for the flush. A session opened and closed in the same batch is one insert. No row is
 * refused for what it holds (docs/schema.md §2.1, rule 5): text loses its NUL characters, and an address that is not a
 * literal keeps its text with no {@code net}.
 */
public final class LoginHistoryRows {

    private LoginHistoryRows() {}

    private static final String SESSION_COLUMNS = "login_ms, instance, seq, world, realm, account_id, character_id, username, ip, net,"
            + " port, websocket, tls, user_agent, origin, forwarded_for, client_family, client_version, android, client_uid, client_hash,"
            + " reconnect, response, login_x, login_y, login_combat, login_total, login_coins, login_wealth, login_played_ms,"
            + " logout_ms, logout_reason, logout_detail, logout_x, logout_y, logout_combat, logout_total, logout_coins, logout_wealth,"
            + " logout_played_ms";
    /**
     * The insert's values: the character's account taken from its row, so a character no row has (deleted since) leaves
     * no session. A session written already (a batch asked again after its commit's answer was lost) is left as it is.
     */
    private static final String INSERT_SESSION = "INSERT INTO game_session_log (" + SESSION_COLUMNS + ", user_id) SELECT ?, ?, ?, ?, ?,"
            + " ch.account_id, ch.id, ?, ?, ?::inet, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?::session_end, ?, ?,"
            + " ?, ?, ?, ?, ?, ?, a.user_id FROM characters ch JOIN accounts a ON a.id = ch.account_id WHERE ch.id = ?"
            + " ON CONFLICT (instance, seq, login_ms) DO NOTHING";
    private static final String CLOSE_SESSION = "UPDATE game_session_log SET logout_ms = greatest(login_ms, ?),"
            + " logout_reason = ?::session_end, logout_detail = ?, logout_estimated = false, logout_x = ?, logout_y = ?,"
            + " logout_combat = ?, logout_total = ?, logout_coins = ?, logout_wealth = ?, logout_played_ms = ?"
            + " WHERE instance = ? AND seq = ? AND login_ms = ?";
    private static final String INSERT_REFUSAL = "INSERT INTO login_refusals (at_ms, world, realm, name, account_id, character_id,"
            + " refusal, response, reconnect, ip, net, port, websocket, tls, user_agent, origin, forwarded_for, client_family,"
            + " client_version, android, client_uid, client_hash) VALUES (?, ?, ?, ?, (SELECT id FROM accounts WHERE lower(username) ="
            + " lower(?)), ?, ?::login_refusal, ?, ?, ?, ?::inet, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";

    /** {@code rows} of {@code world} (of {@code realm}, its boot {@code instance}) written in {@code c}'s transaction. */
    public static void write(Connection c, int world, short realm, long instance, List<LoginHistory.Row> rows) throws SQLException {
        Map<LoginHistory.Session, LoginHistory.OpenRow> opens = new LinkedHashMap<>();
        Map<LoginHistory.Session, LoginHistory.CloseRow> closedWith = new LinkedHashMap<>();
        List<LoginHistory.CloseRow> closes = new ArrayList<>();
        List<LoginHistory.RefusedRow> refusals = new ArrayList<>();
        for (LoginHistory.Row r : rows) {
            switch (r) {
                case LoginHistory.OpenRow o -> opens.put(o.session(), o);
                case LoginHistory.CloseRow k -> {
                    if (opens.containsKey(k.session())) {
                        closedWith.put(k.session(), k);
                    } else {
                        closes.add(k);
                    }
                }
                case LoginHistory.RefusedRow f -> refusals.add(f);
            }
        }
        if (!opens.isEmpty()) {
            try (PreparedStatement p = c.prepareStatement(INSERT_SESSION)) {
                for (LoginHistory.OpenRow o : opens.values()) {
                    LoginHistory.CloseRow k = closedWith.get(o.session());
                    LoginHistory.Client cl = o.client();
                    int i = 0;
                    p.setLong(++i, o.session().loginMs());
                    p.setLong(++i, instance);
                    p.setInt(++i, o.session().seq());
                    p.setInt(++i, world);
                    p.setShort(++i, realm);
                    p.setString(++i, text(o.username()));
                    i = client(p, i, cl);
                    p.setBoolean(++i, o.reconnect());
                    p.setInt(++i, o.response());
                    i = snapshot(p, i, o.at());
                    if (k == null) {
                        p.setNull(++i, Types.BIGINT);
                        p.setNull(++i, Types.VARCHAR);
                        p.setNull(++i, Types.VARCHAR);
                        i = snapshot(p, i, null);
                    } else {
                        p.setLong(++i, Math.max(k.logoutMs(), o.session().loginMs()));
                        p.setString(++i, k.end().db);
                        p.setString(++i, text(k.detail()));
                        i = snapshot(p, i, k.at());
                    }
                    p.setLong(++i, o.characterId());
                    p.addBatch();
                }
                p.executeBatch();
            }
        }
        if (!closes.isEmpty()) {
            try (PreparedStatement p = c.prepareStatement(CLOSE_SESSION)) {
                for (LoginHistory.CloseRow k : closes) {
                    int i = 0;
                    p.setLong(++i, k.logoutMs());
                    p.setString(++i, k.end().db);
                    p.setString(++i, text(k.detail()));
                    i = snapshot(p, i, k.at());
                    p.setLong(++i, instance);
                    p.setInt(++i, k.session().seq());
                    p.setLong(++i, k.session().loginMs());
                    p.addBatch();
                }
                p.executeBatch();
            }
        }
        if (!refusals.isEmpty()) {
            try (PreparedStatement p = c.prepareStatement(INSERT_REFUSAL)) {
                for (LoginHistory.RefusedRow f : refusals) {
                    int i = 0;
                    p.setLong(++i, f.atMs());
                    p.setInt(++i, world);
                    p.setShort(++i, realm);
                    p.setString(++i, text(f.name()));
                    p.setString(++i, text(f.name()));
                    if (f.characterId() == 0) {
                        p.setNull(++i, Types.BIGINT);
                    } else {
                        p.setLong(++i, f.characterId());
                    }
                    p.setString(++i, refusal(f.response()));
                    p.setInt(++i, f.response());
                    p.setBoolean(++i, f.reconnect());
                    client(p, i, f.client());
                    p.addBatch();
                }
                p.executeBatch();
            }
        }
    }

    /** The client's columns from {@code ip} to {@code client_hash}, after parameter {@code i}; the last one set. */
    private static int client(PreparedStatement p, int i, LoginHistory.Client cl) throws SQLException {
        p.setString(++i, text(cl.ip()));
        p.setString(++i, net(cl.ip()));
        p.setInt(++i, cl.port());
        p.setBoolean(++i, cl.webSocket());
        p.setObject(++i, cl.tls(), Types.BOOLEAN);
        p.setString(++i, text(cl.userAgent()));
        p.setString(++i, text(cl.origin()));
        p.setString(++i, text(cl.forwardedFor()));
        p.setString(++i, cl.family());
        p.setInt(++i, cl.version());
        p.setBoolean(++i, cl.android());
        p.setObject(++i, cl.uid(), Types.BIGINT);
        p.setString(++i, text(cl.hash()));
        return i;
    }

    /** A snapshot's seven columns after parameter {@code i}, null for none; the last one set. */
    private static int snapshot(PreparedStatement p, int i, LoginHistory.Snapshot s) throws SQLException {
        p.setObject(++i, s == null ? null : s.x(), Types.INTEGER);
        p.setObject(++i, s == null ? null : s.y(), Types.INTEGER);
        p.setObject(++i, s == null ? null : s.combat(), Types.INTEGER);
        p.setObject(++i, s == null ? null : s.total(), Types.INTEGER);
        p.setObject(++i, s == null ? null : s.coins(), Types.BIGINT);
        p.setObject(++i, s == null ? null : s.wealth(), Types.BIGINT);
        p.setObject(++i, s == null ? null : s.playedMs(), Types.BIGINT);
        return i;
    }

    /** {@code login_refusal}'s label of a login's answer (V6__login_history.sql). */
    static String refusal(int response) {
        return switch (response) {
            case 0 -> "database_error";
            case 3 -> "invalid_credentials";
            case 4 -> "already_logged_in";
            case 5 -> "client_outdated";
            case 6 -> "ip_in_use";
            case 7 -> "attempts_exceeded";
            case 11 -> "banned";
            case 12 -> "banned_permanently";
            case 14 -> "world_full";
            case 15 -> "members_only";
            case 24 -> "not_accepting";
            default -> "other";
        };
    }

    /**
     * {@code ip} as {@code inet} takes it, or null when it is not an IPv4 or IPv6 literal: an IPv4-mapped IPv6 address as
     * its IPv4 one, an IPv6 scope left off. Parsed as a literal alone, never looked up.
     */
    public static String net(String ip) {
        if (ip == null || ip.isEmpty()) {
            return null;
        }
        String literal = ip.startsWith("[") && ip.endsWith("]") ? ip.substring(1, ip.length() - 1) : ip;
        int scope = literal.indexOf('%');
        if (scope >= 0) {
            literal = literal.substring(0, scope);
        }
        try {
            return java.net.InetAddress.ofLiteral(literal).getHostAddress();
        } catch (IllegalArgumentException e) {
            return null;
        }
    }

    /**
     * Whether {@code e} is the database refusing what a row holds (SQL state class 22, data, or 23, a constraint),
     * which asking again never changes.
     */
    public static boolean refusedRow(Throwable e) {
        for (Throwable t = e; t != null; t = t.getCause()) {
            String state = t instanceof SQLException s ? s.getSQLState() : null;
            if (state != null && (state.startsWith("22") || state.startsWith("23"))) {
                return true;
            }
        }
        return false;
    }

    /** {@code s} with its NUL characters as U+FFFD, which Postgres's text cannot hold; null stays null. */
    private static String text(String s) {
        return s == null || s.indexOf('\0') < 0 ? s : s.replace('\0', '�');
    }
}
