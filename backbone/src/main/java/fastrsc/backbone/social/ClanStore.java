package fastrsc.backbone.social;

import fastrsc.backbone.Database;
import fastrsc.server.social.ClanOp;
import fastrsc.server.social.ClanState;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeSet;

/**
 * The deployment's record of its clans ({@code V5__clans}), which decides between worlds: each op is checked against the
 * clans as they stand and applied in one transaction, under {@code clan_book}'s lock, and goes on the bus in that same
 * transaction, so the record is always the clans at the bus's head. Every world applies the ops in the bus's order and so
 * holds the same clans.
 *
 * <p>An op reads only the clans it is decided by ({@link #candidates}): the clan it names, and those whose name, tag or
 * member could match its names ignoring case, found by keys folded as {@code String.equalsIgnoreCase} compares
 * ({@code V7__clan_keys}). The checks themselves are {@link ClanState}'s, on those clans, as on every clan.
 */
final class ClanStore {

    private ClanStore() {}

    /** What the record made of an op: whether it took it, the clan's id (a made clan's new one) and its version after. */
    record Verdict(boolean accepted, int clan, int version, String refusal) {}

    /**
     * {@code s} folded as {@code String.equalsIgnoreCase} compares, code point by code point: each one's upper case, then
     * that one's lower (StringUTF16.compareCodePointCI, StringLatin1.regionMatchesCI_UTF16). Two strings it finds equal
     * fold the same; two that fold the same it may still tell apart, which the checks on the clans read then do. An
     * ASCII string folds to its lower case, which is how {@code V7__clan_keys} keys the rows before it.
     */
    static String key(String s) {
        StringBuilder b = new StringBuilder(s.length());
        s.codePoints().forEach(cp -> b.appendCodePoint(Character.toLowerCase(Character.toUpperCase(cp))));
        return b.toString();
    }

    /** Every clan as the record holds it, members in order, and the next id. */
    static ClanState load(Database db) {
        return db.tx(ClanStore::load);
    }

    static ClanState load(Connection c) throws SQLException {
        ClanState s = read(c, null);
        try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery("SELECT next_id FROM clan_book")) {
            rs.next();
            s.nextId(Math.max(s.nextId(), rs.getInt(1)));
        }
        return s;
    }

    /** The live clans with these ids, every one for null, in id order, each with its members in order. */
    private static ClanState read(Connection c, java.util.Collection<Integer> ids) throws SQLException {
        ClanState s = new ClanState();
        if (ids != null && ids.isEmpty()) {
            return s;
        }
        String which = ids == null ? "" : " AND id = ANY (?)";
        Map<Integer, ClanState.Clan> byId = new HashMap<>();
        try (PreparedStatement p = c.prepareStatement("SELECT id, name, tag, kick_setting, invite_setting, allow_search_join,"
                + " clan_points, version FROM clans WHERE NOT deleted" + which + " ORDER BY id")) {
            if (ids != null) {
                p.setArray(1, c.createArrayOf("integer", ids.toArray()));
            }
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    ClanState.Clan clan = new ClanState.Clan(rs.getInt(1), rs.getString(2), rs.getString(3));
                    clan.settings[0] = rs.getInt(4);
                    clan.settings[1] = rs.getInt(5);
                    clan.settings[2] = rs.getInt(6);
                    clan.points = rs.getInt(7);
                    clan.version = rs.getInt(8);
                    byId.put(clan.id, clan);
                    s.load(clan);
                }
            }
        }
        Map<Integer, ClanState.Member> leaders = new HashMap<>();
        try (PreparedStatement p = c.prepareStatement("SELECT clan_id, username, rank, kills, deaths FROM clan_members"
                + (ids == null ? "" : " WHERE clan_id = ANY (?)") + " ORDER BY clan_id, ord")) {
            if (ids != null) {
                p.setArray(1, c.createArrayOf("integer", ids.toArray()));
            }
            try (ResultSet rs = p.executeQuery()) {
                while (rs.next()) {
                    ClanState.Clan clan = byId.get(rs.getInt(1));
                    if (clan == null) {
                        continue;
                    }
                    ClanState.Member m = new ClanState.Member(rs.getString(2), rs.getInt(3), rs.getInt(4), rs.getInt(5));
                    clan.members.add(m);
                    // loadClans takes the last member ranked leader (ClanManager.java:144-146).
                    if (m.rank == ClanState.LEADER) {
                        leaders.put(clan.id, m);
                    }
                }
            }
        }
        for (ClanState.Clan clan : s.clans()) {
            clan.leader = leaders.get(clan.id);
        }
        return s;
    }

    /**
     * The ids of every live clan {@code op} can be decided by, as {@link ClanState#refusal} and {@link ClanState#apply}
     * read the clans: the clan it names, and for a create every clan named or tagged as its name or tag and the one its
     * leader is in, for a join the one its joiner is in. A row keyed before {@code V7__clan_keys} that it could not key
     * is always among them.
     */
    private static TreeSet<Integer> candidates(Connection c, ClanOp op) throws SQLException {
        TreeSet<Integer> ids = new TreeSet<>();
        ids.add(op.clan());
        String member = switch (op) {
            case ClanOp.Create cr -> cr.leader();
            case ClanOp.Join j -> j.username();
            default -> null;
        };
        if (op instanceof ClanOp.Create cr) {
            try (PreparedStatement p = c.prepareStatement("SELECT id FROM clans WHERE NOT deleted AND (name_key = ANY (?)"
                    + " OR tag_key = ANY (?) OR name_key IS NULL OR tag_key IS NULL)")) {
                java.sql.Array keys = c.createArrayOf("text", new Object[] {key(cr.name()), key(cr.tag())});
                p.setArray(1, keys);
                p.setArray(2, keys);
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        ids.add(rs.getInt(1));
                    }
                }
            }
        }
        if (member != null) {
            try (PreparedStatement p = c.prepareStatement("SELECT clan_id FROM clan_members WHERE username_key = ? OR username_key IS NULL")) {
                p.setString(1, key(member));
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        ids.add(rs.getInt(1));
                    }
                }
            }
        }
        return ids;
    }

    /**
     * Checks {@code op} against the record and applies it, in {@code c}'s transaction: the record locked, the clans the op
     * is decided by read, the op checked and applied by the same rules every world applies it by, and the clan it
     * touched written back. A settings change is written here as every op is, a deliberate deviation (design §2, U22):
     * upstream writes one only in its shutdown's save of every clan (World.java:439-443).
     */
    static Verdict apply(Connection c, ClanOp op) throws SQLException {
        int nextId;
        try (Statement st = c.createStatement(); ResultSet rs = st.executeQuery("SELECT next_id FROM clan_book FOR UPDATE")) {
            rs.next();
            nextId = rs.getInt(1);
        }
        ClanState s = read(c, candidates(c, op));
        s.nextId(Math.max(s.nextId(), nextId));
        if (op instanceof ClanOp.Chat) {
            return s.clan(op.clan()) == null ? new Verdict(false, op.clan(), 0, "no such clan") : new Verdict(true, op.clan(), 0, null);
        }
        String refusal = s.refusal(op);
        if (refusal != null) {
            return new Verdict(false, op.clan(), 0, refusal);
        }
        int id = op instanceof ClanOp.Create ? nextId : op.clan();
        ClanState.Effect e = s.apply(op, id);
        ClanState.Clan clan = e.clan();
        if (op instanceof ClanOp.Create) {
            try (PreparedStatement p = c.prepareStatement("UPDATE clan_book SET next_id = ?")) {
                p.setInt(1, id + 1);
                p.executeUpdate();
            }
            try (PreparedStatement p = c.prepareStatement("INSERT INTO clans (id, name, tag, leader, kick_setting, invite_setting,"
                    + " allow_search_join, clan_points, version, name_key, tag_key) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")) {
                p.setInt(1, id);
                p.setString(2, clan.name);
                p.setString(3, clan.tag);
                p.setString(4, clan.leader.username);
                p.setInt(5, clan.settings[0]);
                p.setInt(6, clan.settings[1]);
                p.setInt(7, clan.settings[2]);
                p.setInt(8, clan.points);
                p.setInt(9, clan.version);
                p.setString(10, key(clan.name));
                p.setString(11, key(clan.tag));
                p.executeUpdate();
            }
        } else {
            try (PreparedStatement p = c.prepareStatement("UPDATE clans SET leader = ?, kick_setting = ?, invite_setting = ?,"
                    + " allow_search_join = ?, clan_points = ?, version = ?, deleted = ?, name_key = ?, tag_key = ? WHERE id = ?")) {
                p.setString(1, e.deleted() ? e.removed().username : clan.leader.username);
                p.setInt(2, clan.settings[0]);
                p.setInt(3, clan.settings[1]);
                p.setInt(4, clan.settings[2]);
                p.setInt(5, clan.points);
                p.setInt(6, clan.version);
                p.setBoolean(7, e.deleted());
                p.setString(8, key(clan.name));
                p.setString(9, key(clan.tag));
                p.setInt(10, id);
                p.executeUpdate();
            }
            try (PreparedStatement p = c.prepareStatement("DELETE FROM clan_members WHERE clan_id = ?")) {
                p.setInt(1, id);
                p.executeUpdate();
            }
        }
        try (PreparedStatement p = c.prepareStatement("INSERT INTO clan_members (clan_id, ord, account_id, username, rank, kills, deaths,"
                + " username_key) SELECT ?, ?, a.id, ?, ?, ?, ?, ? FROM accounts a WHERE lower(a.username) = lower(?)")) {
            int ord = 0;
            for (ClanState.Member m : e.deleted() ? List.<ClanState.Member>of() : clan.members) {
                p.setInt(1, id);
                p.setInt(2, ord++);
                p.setString(3, m.username);
                p.setInt(4, m.rank);
                p.setInt(5, m.kills);
                p.setInt(6, m.deaths);
                p.setString(7, key(m.username));
                p.setString(8, m.username);
                p.addBatch();
            }
            if (ord > 0) {
                p.executeBatch();
            }
        }
        try (PreparedStatement p = c.prepareStatement("SELECT count(*) FROM clan_members WHERE clan_id = ?")) {
            p.setInt(1, id);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                if (rs.getInt(1) != (e.deleted() ? 0 : clan.members.size())) {
                    throw new IllegalStateException("a member of clan " + id + " is no identity of the deployment");
                }
            }
        }
        return new Verdict(true, id, clan.version, null);
    }
}
