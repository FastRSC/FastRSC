package fastrsc.backbone.store;

import fastrsc.server.persist.HostedMemory;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;

/**
 * A hosted bot's memory's rows (docs/hosted-engine.md §10, docs/schema.md): {@code hosted_memory} by character,
 * {@code hosted_world_memory} by user and world, {@code hosted_user_memory} by user.
 * A deliberate deviation (design §2, D-hosted-engine).
 */
final class HostedMemoryRows {

    private HostedMemoryRows() {}

    private static final String READ = "SELECT a.user_id, m.base, m.log, m.kept, w.base, w.log, w.kept, u.version, u.memory, u.kept"
            + " FROM characters c"
            + " JOIN accounts a ON a.id = c.account_id LEFT JOIN hosted_memory m ON m.character_id = c.id"
            + " LEFT JOIN hosted_world_memory w ON w.user_id = a.user_id AND w.world = ?"
            + " LEFT JOIN hosted_user_memory u ON u.user_id = a.user_id WHERE c.id = ?";

    private static final String BOT_ROW = "SELECT m.base, m.log, m.kept FROM hosted_memory m JOIN characters ch"
            + " ON ch.id = m.character_id JOIN accounts a ON a.id = ch.account_id WHERE m.character_id = ? AND a.user_id = ?";

    private static final String WORLD_ROW = "SELECT base, log, kept FROM hosted_world_memory WHERE world = ? AND user_id = ?";

    /** The memory of the hosted bot of character {@code id}, with its user's on {@code world}; null for no such character. */
    static HostedMemory.Loaded read(Connection c, long id, int world) throws SQLException {
        try (PreparedStatement p = c.prepareStatement(READ)) {
            p.setInt(1, world);
            p.setLong(2, id);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return null;
                }
                byte[] user = rs.getBytes(9);
                return new HostedMemory.Loaded(rs.getLong(1), kept(rs, 2), kept(rs, 5),
                        user == null ? HostedMemory.User.NONE : new HostedMemory.User(rs.getLong(8), user, rs.getLong(10)));
            }
        }
    }

    /** The store whose base, log and what it takes are columns {@code at} on; empty for none. */
    private static HostedMemory.Kept kept(ResultSet rs, int at) throws SQLException {
        byte[] base = rs.getBytes(at);
        return base == null ? HostedMemory.Kept.EMPTY : new HostedMemory.Kept(base, rs.getBytes(at + 1), rs.getLong(at + 2));
    }

    /**
     * {@code s}, which a save of character {@code id} carries: each store it changed written over what was kept, the
     * user's only over an earlier version.
     */
    static void write(Connection c, long id, HostedMemory.Saved s) throws SQLException {
        if (s.bot() != null) {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO hosted_memory (character_id, base, log, kept) VALUES (?, ?, ?, ?)"
                    + " ON CONFLICT (character_id) DO UPDATE SET base = excluded.base, log = excluded.log, kept = excluded.kept,"
                    + " saved_at = now()")) {
                p.setLong(1, id);
                p.setBytes(2, s.bot().base());
                p.setBytes(3, s.bot().log());
                p.setLong(4, s.bot().kept());
                p.executeUpdate();
            }
        }
        if (s.worldMemory() != null) {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO hosted_world_memory (user_id, world, base, log, kept)"
                    + " VALUES (?, ?, ?, ?, ?) ON CONFLICT (user_id, world) DO UPDATE SET base = excluded.base, log = excluded.log,"
                    + " kept = excluded.kept, saved_at = now()")) {
                p.setLong(1, s.userId());
                p.setInt(2, s.world());
                p.setBytes(3, s.worldMemory().base());
                p.setBytes(4, s.worldMemory().log());
                p.setLong(5, s.worldMemory().kept());
                p.executeUpdate();
            }
        }
        if (s.user() != null) {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO hosted_user_memory (user_id, version, memory, kept)"
                    + " VALUES (?, ?, ?, ?) ON CONFLICT (user_id) DO UPDATE SET version = excluded.version, memory = excluded.memory,"
                    + " kept = excluded.kept, saved_at = now() WHERE hosted_user_memory.version < excluded.version")) {
                p.setLong(1, s.userId());
                p.setLong(2, s.user().version());
                p.setBytes(3, s.user().bytes());
                p.setLong(4, s.user().kept());
                p.executeUpdate();
            }
        }
    }
    /** User {@code userId}'s rows as {@link fastrsc.server.persist.CharacterStore#hostedMemoryRows} reads them. */
    static HostedMemory.Loaded rows(Connection c, long userId, long characterId, int world) throws SQLException {
        HostedMemory.Kept bot = HostedMemory.Kept.EMPTY;
        HostedMemory.Kept mine = HostedMemory.Kept.EMPTY;
        HostedMemory.User user = HostedMemory.User.NONE;
        if (characterId != 0) {
            bot = keptRow(c, BOT_ROW, characterId, userId, false);
        }
        if (world != 0) {
            mine = keptRow(c, WORLD_ROW, world, userId, false);
        }
        bot = bot == null ? HostedMemory.Kept.EMPTY : bot;
        mine = mine == null ? HostedMemory.Kept.EMPTY : mine;
        try (PreparedStatement p = c.prepareStatement("SELECT version, memory, kept FROM hosted_user_memory WHERE user_id = ?")) {
            p.setLong(1, userId);
            try (ResultSet rs = p.executeQuery()) {
                if (rs.next()) {
                    user = new HostedMemory.User(rs.getLong(1), rs.getBytes(2), rs.getLong(3));
                }
            }
        }
        return new HostedMemory.Loaded(userId, bot, mine, user);
    }

    private static HostedMemory.Kept keptRow(Connection c, String sql, long a, long b, boolean lock) throws SQLException {
        try (PreparedStatement p = c.prepareStatement(lock ? sql + " FOR UPDATE" : sql)) {
            p.setLong(1, a);
            p.setLong(2, b);
            try (ResultSet rs = p.executeQuery()) {
                return rs.next() ? new HostedMemory.Kept(rs.getBytes(1), rs.getBytes(2), rs.getLong(3)) : null;
            }
        }
    }

    /**
     * One row replaced where it holds what {@code was} read ({@link fastrsc.server.persist.CharacterStore#hostedMemoryReplace});
     * false where it changed since.
     */
    static boolean replace(Connection c, long userId, long characterId, int world, HostedMemory.Loaded was,
            HostedMemory.Kept kept, HostedMemory.User user) throws SQLException {
        if (characterId != 0) {
            HostedMemory.Kept now = keptRow(c, BOT_ROW, characterId, userId, true);
            if (!same(now, was.bot())) {
                return false;
            }
            return upsert(c, now != null, "INSERT INTO hosted_memory (character_id, base, log, kept) VALUES (?, ?, ?, ?)",
                    "UPDATE hosted_memory SET base = ?, log = ?, kept = ?, saved_at = now() WHERE character_id = ?", characterId, 0,
                    kept);
        }
        if (world != 0) {
            HostedMemory.Kept now = keptRow(c, WORLD_ROW, world, userId, true);
            if (!same(now, was.world())) {
                return false;
            }
            return upsert(c, now != null, "INSERT INTO hosted_world_memory (user_id, world, base, log, kept) VALUES (?, ?, ?, ?, ?)",
                    "UPDATE hosted_world_memory SET base = ?, log = ?, kept = ?, saved_at = now() WHERE user_id = ? AND world = ?",
                    userId, world, kept);
        }
        if (was.user().version() == 0) {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO hosted_user_memory (user_id, version, memory, kept)"
                    + " VALUES (?, ?, ?, ?) ON CONFLICT (user_id) DO NOTHING")) {
                p.setLong(1, userId);
                p.setLong(2, user.version());
                p.setBytes(3, user.bytes());
                p.setLong(4, user.kept());
                return p.executeUpdate() == 1;
            }
        }
        try (PreparedStatement p = c.prepareStatement("UPDATE hosted_user_memory SET version = ?, memory = ?, kept = ?,"
                + " saved_at = now() WHERE user_id = ? AND version = ?")) {
            p.setLong(1, user.version());
            p.setBytes(2, user.bytes());
            p.setLong(3, user.kept());
            p.setLong(4, userId);
            p.setLong(5, was.user().version());
            return p.executeUpdate() == 1;
        }
    }

    /** Whether a row read now, null for none, holds what was read before, the empty for none. */
    private static boolean same(HostedMemory.Kept now, HostedMemory.Kept was) {
        if (now == null) {
            return was.base().length == 0 && was.log().length == 0;
        }
        return java.util.Arrays.equals(now.base(), was.base()) && java.util.Arrays.equals(now.log(), was.log());
    }

    /** {@code kept} written: inserted where no row was, a row that came since refusing it; else the row updated. */
    private static boolean upsert(Connection c, boolean present, String insert, String update, long key, int world,
            HostedMemory.Kept kept) throws SQLException {
        if (!present) {
            try (PreparedStatement p = c.prepareStatement(insert + " ON CONFLICT DO NOTHING")) {
                int at = 1;
                p.setLong(at++, key);
                if (world != 0) {
                    p.setInt(at++, world);
                }
                p.setBytes(at++, kept.base());
                p.setBytes(at++, kept.log());
                p.setLong(at, kept.kept());
                return p.executeUpdate() == 1;
            }
        }
        try (PreparedStatement p = c.prepareStatement(update)) {
            p.setBytes(1, kept.base());
            p.setBytes(2, kept.log());
            p.setLong(3, kept.kept());
            p.setLong(4, key);
            if (world != 0) {
                p.setInt(5, world);
            }
            return p.executeUpdate() == 1;
        }
    }
}
