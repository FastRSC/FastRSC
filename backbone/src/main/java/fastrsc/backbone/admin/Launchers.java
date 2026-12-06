package fastrsc.backbone.admin;

import fastrsc.backbone.Database;
import fastrsc.backbone.store.SessionTokenRows;
import fastrsc.server.login.SessionTokens;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.security.SecureRandom;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.Base64;
import java.util.List;
import java.util.function.LongSupplier;
import java.util.regex.Pattern;

/**
 * The launcher's and runners' sessions (docs/launcher.md §4): one session token per sign-in, of the {@code launcher} or
 * the {@code runner} kind, each signed in by a device code (RFC 8628) whose user code its user types on the website: no
 * approval is a click alone. The token opens every character of its user in every realm, as a login's password, and the
 * launcher's API; it lasts until it goes unused for its idle time. A sign-in waiting is a {@code launcher_grants} row, its
 * device code kept as its SHA-256. Revoking a session logs out the characters it logged in ({@code
 * game_sessions.token_hash}). Every time is the database's clock.
 */
public final class Launchers {

    /** A device code: 43 characters of base64url. */
    private static final Pattern CODE = Pattern.compile("[A-Za-z0-9_-]{43}");
    /** How many times a user code may be looked up, its approval among them, before it is spent. */
    static final int CODE_LOOKS = 5;
    /** How many codes a user may type that no sign-in waits with, in {@link #MISS_WINDOW_MS}. */
    static final int MISSES = 10;
    static final long MISS_WINDOW_MS = 10 * 60_000L;
    /** The most characters of a session's label. */
    public static final int LABEL_MAX = 64;
    /** A device code's user code: 8 letters with no look-alikes, typed as {@code ABCD-EFGH} (RFC 8628 §6.1). */
    static final String USER_CODE_LETTERS = "BCDFGHJKLMNPQRSTVWXZ";

    private static final SecureRandom RANDOM = new SecureRandom();

    private final Accounts accounts;
    private final Database db;
    private final LongSupplier clock;
    /** Each user's codes typed that no sign-in waits with, in the window that started at {@code start}. */
    private final java.util.Map<Long, Misses> misses = new java.util.concurrent.ConcurrentHashMap<>();

    private static final class Misses {
        long start;
        int count;
    }

    Launchers(Accounts accounts, Database db, LongSupplier clock) {
        this.accounts = accounts;
        this.db = db;
        this.clock = clock;
    }

    /**
     * A session of a user's, as their list shows it: its handle ({@code id}, the column's), kind, label, when it was made
     * and last used, and from where.
     */
    public record Session(String id, String kind, String label, long createdMs, long lastUsedMs, String lastIp) {}

    /** A session signed in: its handle, label and token, which only this answer carries. */
    public record SignedIn(String handle, String label, String token) {}

    /** The session a token names: its handle, its user, its kind and its label. */
    public record Resolved(String handle, long user, String kind, String label) {}

    /** A device code issued: the code the launcher or runner polls with, and the code its user types. */
    public record Device(String deviceCode, String userCode) {}

    /** A sign-in waiting for its user's approval: its label, the address it asked from, and how long ago it asked. */
    public record Pending(String label, String ip, long ageMs) {}

    /** Too many codes typed that no sign-in waits with: try again once the window is over. */
    public static final class TooManyTries extends Accounts.Refused {
        TooManyTries() {
            super(Accounts.Refusal.FORBIDDEN, "too many codes tried: try again in a few minutes");
        }
    }

    /** A device code's poll. */
    public sealed interface Poll {
        /** Not approved yet. */
        record Pending() implements Poll {}

        /** Polled again before its interval. */
        record SlowDown() implements Poll {}

        /** Unknown, lapsed, or taken before. */
        record Expired() implements Poll {}

        /** Refused by the user it was shown to. */
        record Denied() implements Poll {}

        /** Approved: the session. */
        record Approved(SignedIn session) implements Poll {}
    }

    /**
     * A device code for a sign-in of kind {@code kind} ({@code launcher} or {@code runner}) called {@code label}, asking
     * from {@code ip}, open for {@code ttlMs}: the code it polls {@link #poll} with, and the code its user types on the
     * website ({@link #link}). Refused for a kind or label out of shape ({@link Accounts.Refusal#RULES}).
     */
    public Device device(String kind, String label, String ip, long ttlMs) {
        if (!"launcher".equals(kind) && !"runner".equals(kind)) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a sign-in is a launcher's or a runner's");
        }
        String l = label(label);
        return db.tx(c -> {
            lapse(c);
            for (int attempt = 0; ; attempt++) {
                String code = secret();
                String user = userCode();
                try (PreparedStatement p = c.prepareStatement("INSERT INTO launcher_grants (code_hash, kind, user_code, label, ip,"
                        + " created_ms, expires_ms) VALUES (?, ?, ?, ?, ?, " + SessionTokenRows.NOW_MS + ", " + SessionTokenRows.NOW_MS
                        + " + ?) ON CONFLICT (user_code) DO NOTHING")) {
                    p.setBytes(1, sha256(code));
                    p.setString(2, kind);
                    p.setString(3, user);
                    p.setString(4, l);
                    p.setString(5, ip == null ? "" : ip);
                    p.setLong(6, ttlMs);
                    if (p.executeUpdate() == 1) {
                        return new Device(code, user.substring(0, 4) + "-" + user.substring(4));
                    }
                }
                if (attempt > 8) {
                    throw new IllegalStateException("no free user code");
                }
            }
        });
    }

    /**
     * The sign-in waiting with user code {@code userCode} (any case, spaces and dashes ignored): its label, the address it
     * asked from and how long ago, and, with {@code approve}, approved by user {@code user}. Refused alike, with no word of
     * why, for a code unknown, lapsed, approved before or looked up more than {@link #CODE_LOOKS} times, which spends it
     * ({@link Accounts.Refusal#NOT_FOUND}); to a banned user ({@link Accounts.Refusal#FORBIDDEN}); and to a user who has
     * typed {@link #MISSES} codes that matched none within {@link #MISS_WINDOW_MS} ({@link TooManyTries}).
     */
    public Pending link(long user, String userCode, boolean approve) {
        String code = typed(userCode);
        long now = clock.getAsLong();
        Misses m = miss(user, now);
        Pending found = db.tx(c -> {
            if (banned(c, user, now)) {
                throw new Accounts.Refused(Accounts.Refusal.FORBIDDEN, "a banned user signs in nothing");
            }
            Pending pending;
            int looks;
            try (PreparedStatement p = c.prepareStatement("UPDATE launcher_grants SET looks = looks + 1 WHERE user_code = ? AND user_id IS NULL"
                    + " AND expires_ms > " + SessionTokenRows.NOW_MS + " RETURNING label, ip, " + SessionTokenRows.NOW_MS + " - created_ms, looks")) {
                p.setString(1, code);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        return null;
                    }
                    pending = new Pending(rs.getString(1), rs.getString(2), Math.max(0, rs.getLong(3)));
                    looks = rs.getInt(4);
                }
            }
            if (looks > CODE_LOOKS) {
                try (PreparedStatement p = c.prepareStatement("DELETE FROM launcher_grants WHERE user_code = ?")) {
                    p.setString(1, code);
                    p.executeUpdate();
                }
                return null;
            }
            if (approve) {
                try (PreparedStatement p = c.prepareStatement("UPDATE launcher_grants SET user_id = ? WHERE user_code = ?")) {
                    p.setLong(1, user);
                    p.setString(2, code);
                    p.executeUpdate();
                }
            }
            return pending;
        });
        if (found == null) {
            throw notWaiting();
        }
        hit(m);
        return found;
    }

    /**
     * The sign-in waiting with user code {@code userCode} refused by user {@code user}, which spends the code: its poll
     * answers {@link Poll.Denied}. Refused as {@link #link} refuses.
     */
    public void deny(long user, String userCode) {
        String code = typed(userCode);
        Misses m = miss(user, clock.getAsLong());
        int denied = db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE launcher_grants SET denied = true, user_id = ? WHERE user_code = ?"
                    + " AND user_id IS NULL AND expires_ms > " + SessionTokenRows.NOW_MS)) {
                p.setLong(1, user);
                p.setString(2, code);
                return p.executeUpdate();
            }
        });
        if (denied == 0) {
            throw notWaiting();
        }
        hit(m);
    }

    private static String typed(String userCode) {
        return userCode == null ? "" : userCode.replaceAll("[\\s-]", "").toUpperCase(java.util.Locale.ROOT);
    }

    private static Accounts.Refused notWaiting() {
        return new Accounts.Refused(Accounts.Refusal.NOT_FOUND, "that code is not one waiting: check it and try again");
    }

    /**
     * A miss of user {@code user}'s counted before the lookup it may be, so lookups at once never pass {@link #MISSES};
     * {@link #hit} takes it back. Refused once the window holds {@link #MISSES}.
     */
    private Misses miss(long user, long now) {
        Misses m = misses.computeIfAbsent(user, k -> new Misses());
        synchronized (m) {
            if (now - m.start >= MISS_WINDOW_MS) {
                m.start = now;
                m.count = 0;
            }
            if (m.count >= MISSES) {
                throw new TooManyTries();
            }
            m.count++;
        }
        return m;
    }

    private static void hit(Misses m) {
        synchronized (m) {
            m.count = Math.max(0, m.count - 1);
        }
    }

    /**
     * A launcher's or runner's poll with device code {@code deviceCode}, at most once each {@code intervalMs}: pending, too
     * soon, lapsed, or, once approved, its session (used from {@code ip}, open until unused for {@code idleMs}), which spends the code.
     */
    public Poll poll(String deviceCode, String ip, long intervalMs, long idleMs) {
        if (deviceCode == null || !CODE.matcher(deviceCode).matches()) {
            return new Poll.Expired();
        }
        long now = clock.getAsLong();
        byte[] hash = sha256(deviceCode);
        return db.tx(c -> {
            Long user;
            String label;
            boolean early;
            String kind;
            boolean denied;
            try (PreparedStatement p = c.prepareStatement("SELECT user_id, label, polled_ms > " + SessionTokenRows.NOW_MS + " - ?, kind,"
                    + " denied FROM launcher_grants WHERE code_hash = ? AND expires_ms > " + SessionTokenRows.NOW_MS + " FOR UPDATE")) {
                p.setLong(1, intervalMs);
                p.setBytes(2, hash);
                try (ResultSet rs = p.executeQuery()) {
                    if (!rs.next()) {
                        return new Poll.Expired();
                    }
                    user = rs.getObject(1) == null ? null : rs.getLong(1);
                    label = rs.getString(2);
                    early = rs.getBoolean(3);
                    kind = rs.getString(4);
                    denied = rs.getBoolean(5);
                }
            }
            try (PreparedStatement p = c.prepareStatement("UPDATE launcher_grants SET polled_ms = " + SessionTokenRows.NOW_MS
                    + " WHERE code_hash = ?")) {
                p.setBytes(1, hash);
                p.executeUpdate();
            }
            if (user == null) {
                return early ? new Poll.SlowDown() : new Poll.Pending();
            }
            try (PreparedStatement p = c.prepareStatement("DELETE FROM launcher_grants WHERE code_hash = ?")) {
                p.setBytes(1, hash);
                p.executeUpdate();
            }
            if (denied) {
                return new Poll.Denied();
            }
            if (banned(c, user, now)) {
                return new Poll.Expired();
            }
            SessionTokenRows.Minted m = SessionTokenRows.mintSession(c, user, kind, label, ip, idleMs);
            return new Poll.Approved(new SignedIn(m.handle(), label, m.token()));
        });
    }

    /**
     * The session whose token is {@code token}, used now from {@code ip}: kept open for its idle time from now. Null for a
     * token of no launcher's or runner's session, and for one lapsed.
     */
    public Resolved resolve(String token, String ip) {
        if (token == null || !SessionTokens.shaped(token)) {
            return null;
        }
        byte[] hash = SessionTokens.digest(token);
        return db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE session_tokens SET last_used_ms = " + SessionTokenRows.NOW_MS
                    + ", last_ip = ?, expires_ms = " + SessionTokenRows.NOW_MS + " + idle_ms WHERE token_hash = ? AND kind IN ('launcher',"
                    + " 'runner') AND expires_ms > " + SessionTokenRows.NOW_MS + " RETURNING handle, user_id, kind, label")) {
                p.setString(1, ip == null ? "" : ip);
                p.setBytes(2, hash);
                try (ResultSet rs = p.executeQuery()) {
                    return rs.next() ? new Resolved(rs.getString(1), rs.getLong(2), rs.getString(3), rs.getString(4)) : null;
                }
            }
        });
    }

    /**
     * The session of handle {@code handle} of user {@code user} called {@code label} from now, as kept ({@link #label}):
     * the label kept; null for none of theirs. Refused for a label out of shape ({@link Accounts.Refusal#RULES}).
     */
    public String relabel(long user, String handle, String label) {
        String l = label(label);
        return db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE session_tokens SET label = ? WHERE handle = ? AND user_id = ? AND kind IN"
                    + " ('launcher', 'runner') RETURNING label")) {
                p.setString(1, l);
                p.setString(2, handle);
                p.setLong(3, user);
                try (ResultSet rs = p.executeQuery()) {
                    return rs.next() ? rs.getString(1) : null;
                }
            }
        });
    }

    /** User {@code user}'s launcher and runner sessions, the one used last first. */
    public List<Session> sessions(long user) {
        return db.snapshot(c -> {
            List<Session> out = new ArrayList<>();
            // A lapsed one still in use is listed, so it can be revoked: keepOpen leaves none, but a world out of reach may.
            try (PreparedStatement p = c.prepareStatement("SELECT handle, kind, label, created_ms, last_used_ms, last_ip FROM session_tokens t"
                    + " WHERE user_id = ? AND kind IN ('launcher', 'runner') AND (expires_ms > " + SessionTokenRows.NOW_MS + " OR "
                    + SessionTokenRows.IN_USE + ") ORDER BY last_used_ms DESC, id DESC")) {
                p.setLong(1, user);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        out.add(new Session(rs.getString(1), rs.getString(2), rs.getString(3), rs.getLong(4), rs.getLong(5), rs.getString(6)));
                    }
                }
            }
            return out;
        });
    }

    /**
     * The session of handle {@code handle} of user {@code user} revoked, and the characters it logged in logged out where
     * they play ({@link Accounts#logOut}); false for none of theirs.
     */
    public boolean revoke(long user, String handle) {
        List<String> kicked = db.tx(c -> {
            List<String> opened = SessionTokenRows.openedBy(c, "t.handle = ? AND t.user_id = ? AND t.kind IN ('launcher', 'runner')", p -> {
                p.setString(1, handle);
                p.setLong(2, user);
            });
            try (PreparedStatement p = c.prepareStatement("DELETE FROM session_tokens WHERE handle = ? AND user_id = ? AND kind IN"
                    + " ('launcher', 'runner')")) {
                p.setString(1, handle);
                p.setLong(2, user);
                return p.executeUpdate() > 0 ? opened : null;
            }
        });
        if (kicked == null) {
            return false;
        }
        logOut(kicked, "session revoked");
        return true;
    }

    /**
     * The characters {@code names} logged out where they play, each by {@code why} ({@link Accounts#logOut}); a name gone
     * meanwhile is passed.
     */
    void logOut(List<String> names, String why) {
        for (String name : names) {
            try {
                accounts.logOut(name, why);
            } catch (Accounts.Refused e) {
                // renamed or deleted since: nothing of it plays under that name
            }
        }
    }

    /**
     * A session's label as kept: stripped, 1 to {@link #LABEL_MAX} characters, none a control character, an invisible
     * formatting one (Unicode's Cf, the bidirectional controls among them, which could make a page show another name than
     * the label's), or a line or paragraph separator; refused ({@link Accounts.Refusal#RULES}) otherwise.
     */
    static String label(String label) {
        String l = label == null ? "" : label.strip();
        if (l.isEmpty() || l.length() > LABEL_MAX || l.codePoints().anyMatch(Launchers::hidden)) {
            throw new Accounts.Refused(Accounts.Refusal.RULES, "a machine's name is 1 to " + LABEL_MAX
                    + " characters, with no control or invisible formatting character");
        }
        return l;
    }

    private static boolean hidden(int cp) {
        int type = Character.getType(cp);
        return Character.isISOControl(cp) || type == Character.FORMAT || type == Character.LINE_SEPARATOR
                || type == Character.PARAGRAPH_SEPARATOR;
    }

    /** The approvals lapsed deleted, and the launcher's and runners' sessions lapsed and in use nowhere. */
    private static void lapse(Connection c) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("DELETE FROM launcher_grants WHERE expires_ms <= " + SessionTokenRows.NOW_MS)) {
            p.executeUpdate();
        }
        SessionTokenRows.sweep(c);
    }

    private static boolean banned(Connection c, long user, long now) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT banned_until_ms FROM users WHERE id = ?")) {
            p.setLong(1, user);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return true;
                }
                long banned = rs.getLong(1);
                return banned == -1 || banned > now;
            }
        }
    }

    private static String userCode() {
        char[] out = new char[8];
        for (int i = 0; i < out.length; i++) {
            out[i] = USER_CODE_LETTERS.charAt(RANDOM.nextInt(USER_CODE_LETTERS.length()));
        }
        return new String(out);
    }

    /** 256 random bits, base64url without padding: 43 characters. */
    private static String secret() {
        byte[] b = new byte[32];
        RANDOM.nextBytes(b);
        return Base64.getUrlEncoder().withoutPadding().encodeToString(b);
    }

    private static byte[] sha256(String s) {
        try {
            return MessageDigest.getInstance("SHA-256").digest(s.getBytes(StandardCharsets.US_ASCII));
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }
}
