package fastrsc.backbone.admin;

import fastrsc.backbone.Database;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.time.Duration;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * A user's hosted bots as their owner wants them (docs/hosted-engine.md §12.2): a character of theirs assigned a script
 * compiled from their files, on a world of its realm, running or stopped. A start takes the user's row first and holds
 * them to their online limit in the bot's realm by the login's own count ({@code online_accounts}, V37): their other
 * characters logged in there however they logged in (a client, the launcher's link, a hosted seat), and their other
 * characters' bots wanted running there, which will log in; the world's login holds the limit again as the bot logs
 * in. The realm's JVMs read the rows ({@code HostedDesired}) and say what became of each.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
public final class HostedBots {

    /** A script compiled: its IR, the IR's SHA-256, what its bot cares about, and the version of each file it read. */
    public record Compiled(String ir, byte[] sha256, int interests, Map<String, Long> files) {
        public Compiled {
            if (sha256.length != 32) {
                throw new IllegalArgumentException("a SHA-256 of " + sha256.length + " bytes");
            }
            files = Map.copyOf(files);
        }
    }

    /**
     * A bot as its owner sees it: its character's realm and name, its world, its script's entry and the versions of the
     * files it was compiled from, whether it is wanted running, its generation, its state as its JVM last said it
     * ({@code starting}, {@code running}, {@code faulted}, {@code stopped}), why, and since when (epoch ms).
     */
    public record Bot(String realm, String character, int world, String entry, Map<String, Long> files, String program,
            boolean running, long generation, String state, String reason, long stateMs) {}

    private final Database db;
    /** The deployment's session expiry: a world whose heartbeat is older holds no live session. */
    private final Duration expiry;

    HostedBots(Database db, Duration expiry) {
        this.db = db;
        this.expiry = expiry;
    }

    /** How many of the user's bots are wanted running; {@link HostedRefused#NOT_FOUND} for no such user. */
    public long running(long user) {
        return db.snapshot(c -> {
            try (PreparedStatement p = c.prepareStatement("SELECT (SELECT count(*) FROM hosted_bots h WHERE h.user_id = u.id"
                    + " AND h.desired = 'running') FROM users u WHERE u.id = ?")) {
                p.setLong(1, user);
                try (ResultSet r = p.executeQuery()) {
                    if (!r.next()) {
                        throw HostedRefused.notFound("no such user");
                    }
                    return r.getLong(1);
                }
            }
        });
    }

    /** The user's bots, by realm and name. */
    public List<Bot> list(long user) {
        return db.snapshot(c -> {
            List<Bot> out = new ArrayList<>();
            try (PreparedStatement p = c.prepareStatement(SELECT + " WHERE h.user_id = ? ORDER BY r.name, lower(a.username)")) {
                p.setLong(1, user);
                try (ResultSet r = p.executeQuery()) {
                    while (r.next()) {
                        out.add(bot(r));
                    }
                }
            }
            return out;
        });
    }

    /** The user's bot of character {@code character} of realm {@code realm}; {@link HostedRefused#NOT_FOUND} for none. */
    public Bot get(long user, String realm, String character) {
        Bot b = db.snapshot(c -> find(c, user, realm, character));
        if (b == null) {
            throw HostedRefused.notFound("no bot of yours is " + character + " in " + realm);
        }
        return b;
    }

    private static final String SELECT = "SELECT r.name, a.username, h.world, h.entry,"
            + " ARRAY(SELECT f.key FROM jsonb_each_text(h.files) f ORDER BY f.key COLLATE \"C\"),"
            + " ARRAY(SELECT f.value::bigint FROM jsonb_each_text(h.files) f ORDER BY f.key COLLATE \"C\"), h.ir_sha256, h.desired, h.generation,"
            + " h.state, h.reason, (extract(epoch FROM h.state_at) * 1000)::bigint FROM hosted_bots h"
            + " JOIN characters ch ON ch.id = h.character_id JOIN accounts a ON a.id = ch.account_id JOIN realms r ON r.id = h.realm";

    private static Bot find(Connection c, long user, String realm, String character) throws SQLException {
        try (PreparedStatement p = c.prepareStatement(SELECT + " WHERE h.user_id = ? AND r.name = ? AND lower(a.username) = lower(?)")) {
            p.setLong(1, user);
            p.setString(2, realm);
            p.setString(3, character);
            try (ResultSet r = p.executeQuery()) {
                return r.next() ? bot(r) : null;
            }
        }
    }

    private static Bot bot(ResultSet r) throws SQLException {
        String[] paths = (String[]) r.getArray(5).getArray();
        Long[] versions = (Long[]) r.getArray(6).getArray();
        Map<String, Long> files = new LinkedHashMap<>();
        for (int i = 0; i < paths.length; i++) {
            files.put(paths[i], versions[i]);
        }
        return new Bot(r.getString(1), r.getString(2), r.getInt(3), r.getString(4), files, HexFormat.of().formatHex(r.getBytes(7)),
                r.getString(8).equals("running"), r.getLong(9), r.getString(10), r.getString(11), r.getLong(12));
    }

    /** The user's character {@code character} of realm {@code realm}: its id, and its realm's; null for none of theirs. */
    private static long[] character(Connection c, long user, String realm, String character) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT ch.id, ch.realm FROM characters ch JOIN accounts a ON a.id = ch.account_id"
                + " JOIN realms r ON r.id = ch.realm WHERE a.user_id = ? AND r.name = ? AND lower(a.username) = lower(?)")) {
            p.setLong(1, user);
            p.setString(2, realm);
            p.setString(3, character);
            try (ResultSet r = p.executeQuery()) {
                return r.next() ? new long[] {r.getLong(1), r.getLong(2)} : null;
            }
        }
    }

    /**
     * Assigns {@code compiled}, from the user's file {@code entry}, to their character {@code character} of realm {@code
     * realm}, to run on world {@code world} of that realm: a new bot stopped, or the bot's new program, which a bot
     * running runs from its next tick (a new generation).
     */
    public Bot assign(long user, String realm, String character, int world, String entry, Compiled compiled) {
        return db.tx(c -> {
            lockUser(c, user);
            long[] ch = assignable(c, user, realm, character, world);
            try (PreparedStatement p = c.prepareStatement("INSERT INTO hosted_bots (character_id, user_id, realm, world, entry, files, ir,"
                    + " ir_sha256, interests) VALUES (?, ?, ?, ?, ?, jsonb_object(?::text[], ?::text[]), ?, ?, ?) ON CONFLICT (character_id) DO UPDATE SET"
                    + " world = excluded.world, entry = excluded.entry, files = excluded.files, ir = excluded.ir, ir_sha256 = excluded.ir_sha256,"
                    + " interests = excluded.interests, updated_at = now(), generation = hosted_bots.generation"
                    + " + CASE WHEN hosted_bots.ir_sha256 = excluded.ir_sha256 AND hosted_bots.world = excluded.world THEN 0 ELSE 1 END")) {
                p.setLong(1, ch[0]);
                p.setLong(2, user);
                p.setShort(3, (short) ch[1]);
                p.setInt(4, world);
                p.setString(5, entry);
                List<String> paths = new ArrayList<>(compiled.files().keySet());
                List<String> versions = new ArrayList<>();
                for (String f : paths) {
                    versions.add(Long.toString(compiled.files().get(f)));
                }
                p.setArray(6, c.createArrayOf("text", paths.toArray()));
                p.setArray(7, c.createArrayOf("text", versions.toArray()));
                p.setString(8, compiled.ir());
                p.setBytes(9, compiled.sha256());
                p.setInt(10, compiled.interests());
                p.executeUpdate();
            }
            return find(c, user, realm, character);
        });
    }

    /**
     * Whether the user's character {@code character} of realm {@code realm} may be assigned a script on world {@code
     * world}: refused as {@link HostedRefused#NOT_FOUND} for no such character of theirs and {@link HostedRefused#RULES}
     * for a world not of its realm, before a compile is spent on it.
     */
    public void check(long user, String realm, String character, int world) {
        db.snapshot(c -> assignable(c, user, realm, character, world));
    }

    private static long[] assignable(Connection c, long user, String realm, String character, int world) throws SQLException {
        long[] ch = character(c, user, realm, character);
        if (ch == null) {
            throw HostedRefused.notFound("no character of yours is " + character + " in " + realm);
        }
        try (PreparedStatement p = c.prepareStatement("SELECT 1 FROM worlds WHERE number = ? AND realm = ?")) {
            p.setInt(1, world);
            p.setLong(2, ch[1]);
            try (ResultSet r = p.executeQuery()) {
                if (!r.next()) {
                    throw HostedRefused.rules("no world " + world + " in " + realm);
                }
            }
        }
        return ch;
    }

    /**
     * Starts the user's bot of {@code character}: wanted running from now on, a new generation, its state {@code
     * starting}. Refused as {@link HostedRefused#ONLINE_LIMIT} where the user has as many other characters in the realm
     * as their online limit, counted as the world's login counts them ({@code online_admits}), their other bots wanted
     * running there with them; a character logged in already is let attach, so it counts nothing more. A staff member's
     * rank is held to no online limit, as the world's login holds it to none.
     */
    public Bot start(long user, String realm, String character) {
        return db.tx(c -> {
            int[] limits = lockUser(c, user);
            Bot b = find(c, user, realm, character);
            if (b == null) {
                throw HostedRefused.notFound("no bot of yours is " + character + " in " + realm);
            }
            if (b.running()) {
                return b;
            }
            long[] ch = character(c, user, realm, character);
            if (limits[0] >= 8) {
                long others = others(c, user, ch[0], ch[1]);
                if (others >= limits[1]) {
                    throw new HostedRefused(409, HostedRefused.ONLINE_LIMIT, "you have at most " + limits[1] + " characters online in "
                            + realm + " at once, your running bots counted", Map.of("onlineLimit", limits[1], "online", others));
                }
            }
            try (PreparedStatement p = c.prepareStatement("UPDATE hosted_bots SET desired = 'running', generation = generation + 1,"
                    + " state = 'starting', reason = '', state_at = now(), updated_at = now() WHERE character_id = ?")) {
                p.setLong(1, ch[0]);
                p.executeUpdate();
            }
            return find(c, user, realm, character);
        });
    }

    /**
     * Stops the user's bot of {@code character}: wanted running no more; it logs out by the normal rules. One stopped
     * already takes a new generation, so that the engine lets go of its script where its world logged it out (parked,
     * {@code HostedDesired}).
     */
    public Bot stop(long user, String realm, String character) {
        return db.tx(c -> {
            long[] ch = character(c, user, realm, character);
            if (ch == null || find(c, user, realm, character) == null) {
                throw HostedRefused.notFound("no bot of yours is " + character + " in " + realm);
            }
            try (PreparedStatement p = c.prepareStatement("UPDATE hosted_bots SET generation = generation + 1, updated_at = now()"
                    + " WHERE character_id = ? AND desired = 'stopped' AND state = 'stopped'")) {
                p.setLong(1, ch[0]);
                p.executeUpdate();
            }
            try (PreparedStatement p = c.prepareStatement("UPDATE hosted_bots SET desired = 'stopped', updated_at = now(),"
                    + " state = CASE WHEN state = 'starting' THEN 'stopped' ELSE state END,"
                    + " state_at = CASE WHEN state = 'starting' THEN now() ELSE state_at END WHERE character_id = ? AND desired = 'running'")) {
                p.setLong(1, ch[0]);
                p.executeUpdate();
            }
            return find(c, user, realm, character);
        });
    }

    /** The user's bot of {@code character} gone, stopped first where it runs. */
    public void remove(long user, String realm, String character) {
        db.tx(c -> {
            long[] ch = character(c, user, realm, character);
            int n = 0;
            if (ch != null) {
                try (PreparedStatement p = c.prepareStatement("DELETE FROM hosted_bots WHERE character_id = ? AND user_id = ?")) {
                    p.setLong(1, ch[0]);
                    p.setLong(2, user);
                    n = p.executeUpdate();
                }
            }
            if (n == 0) {
                throw HostedRefused.notFound("no bot of yours is " + character + " in " + realm);
            }
            return null;
        });
    }

    /** The user's row taken: their rank and online limit. */
    private static int[] lockUser(Connection c, long user) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT u.rank, coalesce(u.online_limit, (SELECT s.default_online_limit"
                + " FROM signup_policy s), 300) FROM users u WHERE u.id = ? FOR UPDATE OF u")) {
            p.setLong(1, user);
            try (ResultSet r = p.executeQuery()) {
                if (!r.next()) {
                    throw HostedRefused.notFound("no such user");
                }
                return new int[] {r.getInt(1), r.getInt(2)};
            }
        }
    }

    /**
     * The user's characters in realm {@code realm} but {@code character} the online limit counts: those logged in, as a
     * login's claim counts them ({@code online_accounts}), and those whose bots are wanted running, each once.
     */
    private long others(Connection c, long user, long character, long realm) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("SELECT count(*) FROM (SELECT o FROM online_accounts(?, ?, ?) o UNION"
                + " SELECT ch.account_id FROM hosted_bots h JOIN characters ch ON ch.id = h.character_id"
                + " WHERE h.user_id = ? AND h.realm = ? AND h.desired = 'running') n(account)"
                + " WHERE n.account <> (SELECT account_id FROM characters WHERE id = ?)")) {
            p.setLong(1, user);
            p.setShort(2, (short) realm);
            p.setDouble(3, expiry.toMillis() / 1000.0);
            p.setLong(4, user);
            p.setShort(5, (short) realm);
            p.setLong(6, character);
            try (ResultSet r = p.executeQuery()) {
                r.next();
                return r.getLong(1);
            }
        }
    }
}
