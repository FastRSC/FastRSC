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

    private static final String READ = "SELECT a.user_id, m.base, m.log, w.base, w.log, u.version, u.memory FROM characters c"
            + " JOIN accounts a ON a.id = c.account_id LEFT JOIN hosted_memory m ON m.character_id = c.id"
            + " LEFT JOIN hosted_world_memory w ON w.user_id = a.user_id AND w.world = ?"
            + " LEFT JOIN hosted_user_memory u ON u.user_id = a.user_id WHERE c.id = ?";

    /** The memory of the hosted bot of character {@code id}, with its user's on {@code world}; null for no such character. */
    static HostedMemory.Loaded read(Connection c, long id, int world) throws SQLException {
        try (PreparedStatement p = c.prepareStatement(READ)) {
            p.setInt(1, world);
            p.setLong(2, id);
            try (ResultSet rs = p.executeQuery()) {
                if (!rs.next()) {
                    return null;
                }
                byte[] user = rs.getBytes(7);
                return new HostedMemory.Loaded(rs.getLong(1), kept(rs, 2), kept(rs, 4),
                        user == null ? HostedMemory.User.NONE : new HostedMemory.User(rs.getLong(6), user));
            }
        }
    }

    private static HostedMemory.Kept kept(ResultSet rs, int at) throws SQLException {
        byte[] base = rs.getBytes(at);
        return base == null ? HostedMemory.Kept.EMPTY : new HostedMemory.Kept(base, rs.getBytes(at + 1));
    }

    /**
     * {@code s}, which a save of character {@code id} carries: each store it changed written over what was kept, the
     * user's only over an earlier version.
     */
    static void write(Connection c, long id, HostedMemory.Saved s) throws SQLException {
        if (s.bot() != null) {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO hosted_memory (character_id, base, log) VALUES (?, ?, ?)"
                    + " ON CONFLICT (character_id) DO UPDATE SET base = excluded.base, log = excluded.log, saved_at = now()")) {
                p.setLong(1, id);
                p.setBytes(2, s.bot().base());
                p.setBytes(3, s.bot().log());
                p.executeUpdate();
            }
        }
        if (s.worldMemory() != null) {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO hosted_world_memory (user_id, world, base, log)"
                    + " VALUES (?, ?, ?, ?) ON CONFLICT (user_id, world) DO UPDATE SET base = excluded.base, log = excluded.log,"
                    + " saved_at = now()")) {
                p.setLong(1, s.userId());
                p.setInt(2, s.world());
                p.setBytes(3, s.worldMemory().base());
                p.setBytes(4, s.worldMemory().log());
                p.executeUpdate();
            }
        }
        if (s.user() != null) {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO hosted_user_memory (user_id, version, memory) VALUES (?, ?, ?)"
                    + " ON CONFLICT (user_id) DO UPDATE SET version = excluded.version, memory = excluded.memory, saved_at = now()"
                    + " WHERE hosted_user_memory.version < excluded.version")) {
                p.setLong(1, s.userId());
                p.setLong(2, s.user().version());
                p.setBytes(3, s.user().bytes());
                p.executeUpdate();
            }
        }
    }
}
