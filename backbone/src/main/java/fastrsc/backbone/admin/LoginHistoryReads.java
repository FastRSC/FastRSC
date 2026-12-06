package fastrsc.backbone.admin;

import fastrsc.backbone.Database;
import java.math.BigInteger;
import java.net.InetAddress;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * The login history's reads for staff (V6__login_history.sql), newest first, a page at a time: a character's, an
 * account's or an address's sessions, who was online at a time, the refused logins, an account's addresses and an
 * address's accounts. Only {@link StaffReads} calls them, which decides by the deployment's staff rules who may read
 * them and what of them ({@link StaffView}): {@code admin} false leaves out every field that names an address or a
 * device ({@link #ADMIN_FIELDS}: the IP, the port, the X-Forwarded-For, the client's uid).
 */
public final class LoginHistoryReads {

    /** The fields a reader below the admin rank never gets, of a session's and a refusal's. */
    public static final List<String> ADMIN_FIELDS = List.of("ip", "port", "forwardedFor", "clientUid");
    public static final int DEFAULT_LIMIT = 50;
    public static final int MAX_LIMIT = 500;
    /** The shortest prefixes a read by address takes: a /8 of IPv4, a /16 of IPv6. */
    static final int MIN_V4_PREFIX = 8;
    static final int MIN_V6_PREFIX = 16;

    private final Database db;

    public LoginHistoryReads(Database db) {
        this.db = db;
    }

    /** A page: its items, newest first, and the cursor of the next page, null after the last. */
    public record Page(List<Map<String, Object>> items, String next) {}

    /** What a read of sessions is filtered by; each null for none. */
    public record Filter(Long character, String account, Range ip, Integer world, Long from, Long to, Long user) {}

    /**
     * An address range as {@code inet} compares host addresses: an address alone (lo = hi), or a prefix's first and last
     * address, the text of each.
     */
    public record Range(String lo, String hi) {

        /**
         * {@code text}: an IPv4 or IPv6 literal, or one with {@code /n}, its prefix of n bits, at least
         * {@link #MIN_V4_PREFIX} or {@link #MIN_V6_PREFIX}. Throws {@link IllegalArgumentException} for anything else.
         */
        public static Range of(String text) {
            String t = text.strip();
            int slash = t.indexOf('/');
            String literal = slash < 0 ? t : t.substring(0, slash);
            if (literal.isEmpty() || literal.indexOf('%') >= 0) {
                throw new IllegalArgumentException("ip is an IPv4 or IPv6 address, or one with /prefix: " + text);
            }
            InetAddress a;
            try {
                a = InetAddress.ofLiteral(literal);
            } catch (IllegalArgumentException e) {
                throw new IllegalArgumentException("ip is an IPv4 or IPv6 address, or one with /prefix: " + text);
            }
            byte[] b = a.getAddress();
            int bits = b.length * 8;
            int prefix = bits;
            if (slash >= 0) {
                try {
                    prefix = Integer.parseInt(t.substring(slash + 1));
                } catch (NumberFormatException e) {
                    throw new IllegalArgumentException("ip's prefix is a number of bits: " + text);
                }
                int least = b.length == 4 ? MIN_V4_PREFIX : MIN_V6_PREFIX;
                if (prefix < least || prefix > bits) {
                    throw new IllegalArgumentException("ip's prefix is " + least + " to " + bits + " bits: " + text);
                }
            }
            BigInteger value = new BigInteger(1, b);
            BigInteger host = BigInteger.ONE.shiftLeft(bits - prefix).subtract(BigInteger.ONE);
            BigInteger lo = value.andNot(host);
            BigInteger hi = lo.or(host);
            return new Range(address(lo, b.length), address(hi, b.length));
        }

        private static String address(BigInteger v, int length) {
            byte[] raw = v.toByteArray();
            byte[] out = new byte[length];
            int n = Math.min(raw.length, length);
            System.arraycopy(raw, raw.length - n, out, length - n, n);
            try {
                return InetAddress.getByAddress(out).getHostAddress();
            } catch (java.net.UnknownHostException e) {
                throw new IllegalStateException(e);
            }
        }
    }

    /** A cursor that does not read. */
    public static final class BadCursor extends IllegalArgumentException {
        BadCursor(String cursor) {
            super("before is a cursor a page gave as its next: " + cursor);
        }
    }

    private static final String SESSION = "SELECT s.instance, s.seq, s.login_ms, s.world, r.name, s.account_id, a.username,"
            + " s.character_id, s.username, s.ip, s.port, s.websocket, s.tls, s.user_agent, s.origin, s.forwarded_for,"
            + " s.client_family, s.client_version, s.android, s.client_uid, s.client_hash, s.reconnect, s.response, s.login_x,"
            + " s.login_y, s.login_combat, s.login_total, s.login_coins, s.login_wealth, s.login_played_ms, s.logout_ms,"
            + " s.logout_reason, s.logout_detail, s.logout_estimated, s.logout_x, s.logout_y, s.logout_combat, s.logout_total,"
            + " s.logout_coins, s.logout_wealth, s.logout_played_ms, s.user_id";
    private static final String SESSION_FROM = " FROM game_session_log s LEFT JOIN accounts a ON a.id = s.account_id"
            + " LEFT JOIN realms r ON r.id = s.realm";
    private static final String ORDER = " ORDER BY s.login_ms DESC, s.instance DESC, s.seq DESC LIMIT ?";

    /** Sessions as {@code f} filters them, a page of {@code limit} from {@code before}. */
    Page sessions(Filter f, String before, int limit, boolean admin) {
        long[] cursor = cursor(before, 3);
        return db.snapshot(c -> {
            StringBuilder where = new StringBuilder();
            List<Object> args = new ArrayList<>();
            if (f.character() != null) {
                and(where, "s.character_id = ?", args, f.character());
            }
            if (f.account() != null) {
                and(where, "s.account_id = (SELECT id FROM accounts WHERE lower(username) = lower(?))", args, f.account());
            }
            if (f.user() != null) {
                and(where, "s.user_id = ?", args, f.user());
            }
            if (f.ip() != null) {
                and(where, "s.net BETWEEN ?::inet AND ?::inet", args, f.ip().lo(), f.ip().hi());
            }
            if (f.world() != null) {
                and(where, "s.world = ?", args, f.world());
            }
            if (f.from() != null) {
                and(where, "s.login_ms >= ?", args, f.from());
            }
            if (f.to() != null) {
                and(where, "s.login_ms < ?", args, f.to());
            }
            sessionCursor(where, args, cursor);
            return sessionPage(c, SESSION + SESSION_FROM + where + ORDER, args, limit, admin);
        });
    }

    /**
     * The staff page's orders of a user's sessions: by login, newest first, until another is asked for; by how long each
     * lasted, the open ones the longest, the earliest login first among them; by its end as the page names it, an open
     * one's {@code online}; by address (for those who see addresses alone) as {@code inet} orders them.
     */
    public static final Order.Columns USER_SESSIONS = Order.Columns.of("login",
            List.of(Order.key("s.login_ms", Order.Type.LONG), Order.key("s.instance", Order.Type.LONG), Order.key("s.seq", Order.Type.LONG)),
            Order.column("login", true, Order.key("s.login_ms", Order.Type.LONG)),
            Order.column("account", false, Order.key("lower(coalesce(a.username, s.username))", Order.Type.TEXT)),
            Order.column("world", false, Order.key("s.world", Order.Type.LONG)),
            Order.column("lasted", true, Order.key("s.logout_ms IS NULL", Order.Type.BOOL),
                    Order.key("CASE WHEN s.logout_ms IS NULL THEN -s.login_ms ELSE s.logout_ms - s.login_ms END", Order.Type.LONG)),
            Order.column("end", false,
                    Order.orEmpty("CASE WHEN s.logout_ms IS NULL THEN 'online' ELSE s.logout_reason::text END", Order.Type.TEXT)),
            Order.column("client", false, Order.orEmpty("lower(s.client_family)", Order.Type.TEXT),
                    Order.key("s.client_version", Order.Type.LONG)),
            Order.column("ip", false, Order.orEmpty("s.net", Order.Type.INET)));

    /** The user's sessions in {@code sort}'s order, a page after {@code cursor} (the last page's, of the same order). */
    Page userSessions(long user, Order.Sorted sort, String cursor, int limit, boolean admin) {
        return sorted("s.user_id", user, sort, cursor, limit, admin);
    }

    /** The character's sessions in {@code sort}'s order, as {@link #userSessions}. */
    Page characterSessions(long character, Order.Sorted sort, String cursor, int limit, boolean admin) {
        return sorted("s.character_id", character, sort, cursor, limit, admin);
    }

    private Page sorted(String column, long id, Order.Sorted sort, String cursor, int limit, boolean admin) {
        Object[] after = cursor == null ? null : sort.open(cursor);
        return db.snapshot(c -> {
            List<Map<String, Object>> items = new ArrayList<>();
            String next = null;
            try (PreparedStatement p = c.prepareStatement(SESSION + sort.select() + SESSION_FROM + " WHERE " + column + " = ?"
                    + (after == null ? "" : " AND " + sort.after()) + sort.orderBy() + " LIMIT ?")) {
                p.setLong(1, id);
                int k = after == null ? 2 : sort.bind(p, 2, after);
                p.setInt(k, limit + 1);
                Object[] last = null;
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        if (items.size() == limit) {
                            next = sort.cursor(last);
                            break;
                        }
                        last = sort.read(rs, SESSION_COLUMNS + 1);
                        items.add(session(rs, admin));
                    }
                }
            }
            return new Page(items, next);
        });
    }

    /** How many columns {@link #SESSION} selects. */
    private static final int SESSION_COLUMNS = 42;

    /** The sessions open at wall ms {@code at}, on {@code world} or every world, a page from {@code before}. */
    Page online(long at, Integer world, String before, int limit, boolean admin) {
        long[] cursor = cursor(before, 3);
        return db.snapshot(c -> {
            StringBuilder where = new StringBuilder();
            List<Object> args = new ArrayList<>();
            // The span's own expression, so the GiST serves it; the login's bound prunes the months after.
            and(where, "int8range(s.login_ms, s.logout_ms) @> ?::bigint", args, at);
            and(where, "s.login_ms <= ?", args, at);
            if (world != null) {
                and(where, "s.world = ?", args, world);
            }
            sessionCursor(where, args, cursor);
            return sessionPage(c, SESSION + SESSION_FROM + where + ORDER, args, limit, admin);
        });
    }

    private static final String REFUSAL = "SELECT f.id, f.at_ms, f.world, r.name, f.name, f.account_id, f.character_id, f.refusal,"
            + " f.response, f.reconnect, f.ip, f.port, f.websocket, f.tls, f.user_agent, f.origin, f.forwarded_for, f.client_family,"
            + " f.client_version, f.android, f.client_uid, f.client_hash FROM login_refusals f LEFT JOIN realms r ON r.id = f.realm";

    /** Refused logins of the name {@code name} (as typed, any case), from {@code ip}, in a time range, a page from {@code before}. */
    Page refusals(String name, Range ip, Long from, Long to, String before, int limit, boolean admin) {
        long[] cursor = cursor(before, 2);
        return db.snapshot(c -> {
            StringBuilder where = new StringBuilder();
            List<Object> args = new ArrayList<>();
            if (name != null) {
                and(where, "lower(f.name) = lower(?)", args, name);
            }
            if (ip != null) {
                and(where, "f.net BETWEEN ?::inet AND ?::inet", args, ip.lo(), ip.hi());
            }
            if (from != null) {
                and(where, "f.at_ms >= ?", args, from);
            }
            if (to != null) {
                and(where, "f.at_ms < ?", args, to);
            }
            if (cursor != null) {
                and(where, "(f.at_ms, f.id) < (?, ?)", args, cursor[0], cursor[1]);
            }
            args.add(limit + 1);
            List<Map<String, Object>> items = new ArrayList<>();
            String next = null;
            try (PreparedStatement p = c.prepareStatement(REFUSAL + where + " ORDER BY f.at_ms DESC, f.id DESC LIMIT ?")) {
                bind(p, args);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        if (items.size() == limit) {
                            Map<String, Object> last = items.getLast();
                            next = last.get("at") + ":" + last.get("id");
                            break;
                        }
                        items.add(refusal(rs, admin));
                    }
                }
            }
            return new Page(items, next);
        });
    }

    /**
     * The addresses the account {@code account}'s sessions came from, the latest first: each with its sessions, its first
     * and its last login. For the admin rank alone.
     */
    List<Map<String, Object>> addressesOf(String account, Long from, Long to, int limit) {
        return db.snapshot(c -> {
            StringBuilder where = new StringBuilder(" WHERE s.account_id = (SELECT id FROM accounts WHERE lower(username) = lower(?))");
            List<Object> args = new ArrayList<>(List.of(account));
            bounds(where, args, from, to);
            args.add(limit);
            List<Map<String, Object>> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT s.ip, count(*), min(s.login_ms), max(s.login_ms) FROM game_session_log s"
                    + where + " GROUP BY s.ip ORDER BY max(s.login_ms) DESC, s.ip LIMIT ?")) {
                bind(p, args);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        Map<String, Object> o = new LinkedHashMap<>();
                        o.put("ip", rs.getString(1));
                        o.put("sessions", rs.getLong(2));
                        o.put("firstLogin", rs.getLong(3));
                        o.put("lastLogin", rs.getLong(4));
                        out.add(o);
                    }
                }
            }
            return out;
        });
    }

    /**
     * The accounts whose sessions came from {@code ip} (an address or a prefix), the latest first: each with its
     * sessions, its first and its last login, and the addresses of the range it used. For the admin rank alone.
     */
    List<Map<String, Object>> accountsOn(Range ip, Long from, Long to, int limit) {
        return db.snapshot(c -> {
            StringBuilder where = new StringBuilder(" WHERE s.net BETWEEN ?::inet AND ?::inet");
            List<Object> args = new ArrayList<>(List.of(ip.lo(), ip.hi()));
            bounds(where, args, from, to);
            args.add(limit);
            List<Map<String, Object>> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement("SELECT s.account_id, a.username, count(*), min(s.login_ms), max(s.login_ms),"
                    + " array_agg(DISTINCT s.ip ORDER BY s.ip) FROM game_session_log s LEFT JOIN accounts a ON a.id = s.account_id" + where
                    + " GROUP BY s.account_id, a.username ORDER BY max(s.login_ms) DESC, s.account_id LIMIT ?")) {
                bind(p, args);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        Map<String, Object> o = new LinkedHashMap<>();
                        o.put("accountId", rs.getLong(1));
                        o.put("account", rs.getString(2));
                        o.put("sessions", rs.getLong(3));
                        o.put("firstLogin", rs.getLong(4));
                        o.put("lastLogin", rs.getLong(5));
                        o.put("ips", List.of((String[]) rs.getArray(6).getArray()));
                        out.add(o);
                    }
                }
            }
            return out;
        });
    }

    private static void bounds(StringBuilder where, List<Object> args, Long from, Long to) {
        if (from != null) {
            and(where, "s.login_ms >= ?", args, from);
        }
        if (to != null) {
            and(where, "s.login_ms < ?", args, to);
        }
    }

    private static void sessionCursor(StringBuilder where, List<Object> args, long[] cursor) {
        if (cursor != null) {
            and(where, "(s.login_ms, s.instance, s.seq) < (?, ?, ?)", args, cursor[0], cursor[1], cursor[2]);
        }
    }

    private static Page sessionPage(Connection c, String sql, List<Object> args, int limit, boolean admin) throws SQLException {
        args.add(limit + 1);
        List<Map<String, Object>> items = new ArrayList<>();
        String next = null;
        long[] last = null;
        try (PreparedStatement p = c.prepareStatement(sql)) {
            bind(p, args);
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    if (items.size() == limit) {
                        next = last[0] + ":" + last[1] + ":" + last[2];
                        break;
                    }
                    last = new long[] {rs.getLong("login_ms"), rs.getLong("instance"), rs.getInt("seq")};
                    items.add(session(rs, admin));
                }
            }
        }
        return new Page(items, next);
    }

    private static Map<String, Object> session(ResultSet rs, boolean admin) throws SQLException {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("id", rs.getLong(1) + "-" + rs.getInt(2));
        long login = rs.getLong(3);
        o.put("world", rs.getInt(4));
        o.put("realm", rs.getString(5));
        o.put("accountId", rs.getLong(6));
        o.put("account", rs.getString(7));
        o.put("characterId", rs.getLong(8));
        o.put("username", rs.getString(9));
        Object user = rs.getObject(42);
        o.put("userId", user);
        o.put("loginAt", login);
        Long logout = (Long) rs.getObject(31);
        o.put("logoutAt", logout);
        o.put("durationMs", logout == null ? null : logout - login);
        o.put("end", rs.getString(32));
        o.put("endDetail", rs.getString(33));
        o.put("endEstimated", rs.getBoolean(34));
        o.put("reconnect", rs.getBoolean(22));
        o.put("response", rs.getInt(23));
        if (admin) {
            o.put("ip", rs.getString(10));
            o.put("port", rs.getInt(11));
            o.put("forwardedFor", rs.getString(16));
        }
        o.put("client", client(rs, 12, 17, admin));
        o.put("atLogin", figures(rs, 24));
        o.put("atLogout", logout == null ? null : figures(rs, 35));
        return o;
    }

    /** The client's fields: the transport at {@code transport} (websocket, tls, user agent, origin), the client's at {@code family}. */
    private static Map<String, Object> client(ResultSet rs, int transport, int family, boolean admin) throws SQLException {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("webSocket", rs.getBoolean(transport));
        o.put("tls", rs.getObject(transport + 1));
        o.put("userAgent", rs.getString(transport + 2));
        o.put("origin", rs.getString(transport + 3));
        o.put("family", rs.getString(family));
        o.put("version", rs.getInt(family + 1));
        o.put("android", rs.getBoolean(family + 2));
        if (admin) {
            o.put("clientUid", rs.getObject(family + 3));
        }
        o.put("hash", rs.getString(family + 4));
        return o;
    }

    /** The seven figures from column {@code at}: tile, combat, total, coins, wealth, play time; null where none was kept. */
    private static Map<String, Object> figures(ResultSet rs, int at) throws SQLException {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("x", rs.getObject(at));
        o.put("y", rs.getObject(at + 1));
        o.put("combat", rs.getObject(at + 2));
        o.put("totalLevel", rs.getObject(at + 3));
        o.put("coins", rs.getObject(at + 4));
        o.put("wealth", rs.getObject(at + 5));
        o.put("playedMs", rs.getObject(at + 6));
        return o;
    }

    private static Map<String, Object> refusal(ResultSet rs, boolean admin) throws SQLException {
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("id", rs.getLong(1));
        o.put("at", rs.getLong(2));
        o.put("world", rs.getInt(3));
        o.put("realm", rs.getString(4));
        o.put("name", rs.getString(5));
        o.put("accountId", rs.getObject(6));
        o.put("characterId", rs.getObject(7));
        o.put("refusal", rs.getString(8));
        o.put("response", rs.getInt(9));
        o.put("reconnect", rs.getBoolean(10));
        if (admin) {
            o.put("ip", rs.getString(11));
            o.put("port", rs.getInt(12));
            o.put("forwardedFor", rs.getString(17));
        }
        o.put("client", client(rs, 13, 18, admin));
        return o;
    }

    private static void and(StringBuilder where, String condition, List<Object> args, Object... values) {
        where.append(where.isEmpty() ? " WHERE " : " AND ").append(condition);
        args.addAll(List.of(values));
    }

    private static void bind(PreparedStatement p, List<Object> args) throws SQLException {
        for (int i = 0; i < args.size(); i++) {
            p.setObject(i + 1, args.get(i));
        }
    }

    /** A cursor's {@code parts} numbers, null for none. */
    private static long[] cursor(String before, int parts) {
        if (before == null || before.isEmpty()) {
            return null;
        }
        String[] s = before.split(":");
        if (s.length != parts) {
            throw new BadCursor(before);
        }
        long[] out = new long[parts];
        try {
            for (int i = 0; i < parts; i++) {
                out[i] = Long.parseLong(s[i]);
            }
        } catch (NumberFormatException e) {
            throw new BadCursor(before);
        }
        return out;
    }
}
