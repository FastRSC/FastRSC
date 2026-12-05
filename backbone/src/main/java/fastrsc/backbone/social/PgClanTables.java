package fastrsc.backbone.social;

import fastrsc.backbone.Database;
import fastrsc.server.persist.ClanTables;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Supplier;

/**
 * A world on its own's record of its clans, in the schema's clan tables ({@code V5__clans}, {@code V7__clan_keys}),
 * written by upstream's statements at upstream's moments ({@link ClanTables}). Every call runs on one thread of its own,
 * in the order asked for. Where upstream deletes a clan the record keeps it as deleted, so its id is never given again,
 * as upstream's AUTOINCREMENT never gives it (add_clans.sqlite). Each write counts one more change in the clan's
 * {@code version}.
 */
public final class PgClanTables implements ClanTables, AutoCloseable {

    /** The {@code clan} table's defaults a made clan takes (add_clans.sqlite:8-10, :13): kick 1, invite 1, search 2, no points. */
    private static final int[] MADE_SETTINGS = {1, 1, 2};

    private final Database db;
    private final ExecutorService lane;

    public PgClanTables(Database db, String name) {
        this.db = db;
        this.lane = Executors.newSingleThreadExecutor(Thread.ofVirtual().name(name + " clans").factory());
    }

    private <T> CompletableFuture<T> run(Supplier<T> work) {
        return CompletableFuture.supplyAsync(work, lane);
    }

    /** Upstream's queries have no order; its SQLite reads them in id order, each clan's members as last written. */
    @Override
    public CompletableFuture<Loaded> loadClans() {
        return run(() -> db.snapshot(c -> {
            List<ClanRow> heads = new ArrayList<>();
            try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT id, name, tag, leader, kick_setting,"
                    + " invite_setting, allow_search_join, clan_points FROM clans WHERE NOT deleted ORDER BY id")) {
                while (rs.next()) {
                    heads.add(new ClanRow(rs.getInt(1), rs.getString(2), rs.getString(3), rs.getString(4), rs.getInt(5), rs.getInt(6),
                            rs.getInt(7), rs.getInt(8), List.of()));
                }
            }
            List<ClanRow> clans = new ArrayList<>(heads.size());
            try (PreparedStatement p = c.prepareStatement(
                    "SELECT username, rank, kills, deaths FROM clan_members WHERE clan_id = ? ORDER BY ord")) {
                for (ClanRow h : heads) {
                    List<MemberRow> members = new ArrayList<>();
                    p.setInt(1, h.id());
                    try (ResultSet rs = p.executeQuery()) {
                        while (rs.next()) {
                            members.add(new MemberRow(rs.getString(1), rs.getInt(2), rs.getInt(3), rs.getInt(4)));
                        }
                    }
                    clans.add(new ClanRow(h.id(), h.name(), h.tag(), h.leader(), h.kickSetting(), h.inviteSetting(), h.allowSearchJoin(),
                            h.clanPoints(), List.copyOf(members)));
                }
            }
            int next;
            try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery("SELECT next_id FROM clan_book")) {
                rs.next();
                next = rs.getInt(1);
            }
            return new Loaded(List.copyOf(clans), next);
        }));
    }

    /** The clan takes the id the world gave it, the next the record would give: this world alone writes the record. */
    @Override
    public CompletableFuture<Void> createClan(ClanRow r) {
        return run(() -> db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE clan_book SET next_id = greatest(next_id, ?)")) {
                p.setInt(1, r.id() + 1);
                p.executeUpdate();
            }
            try (PreparedStatement p = c.prepareStatement("INSERT INTO clans (id, name, tag, leader, kick_setting, invite_setting,"
                    + " allow_search_join, clan_points, version, name_key, tag_key) VALUES (?, ?, ?, ?, ?, ?, ?, 0, 1, ?, ?)")) {
                p.setInt(1, r.id());
                p.setString(2, r.name());
                p.setString(3, r.tag());
                p.setString(4, r.leader());
                p.setInt(5, MADE_SETTINGS[0]);
                p.setInt(6, MADE_SETTINGS[1]);
                p.setInt(7, MADE_SETTINGS[2]);
                p.setString(8, ClanStore.key(r.name()));
                p.setString(9, ClanStore.key(r.tag()));
                p.executeUpdate();
            }
            List<MemberRow> members = new ArrayList<>(r.members().size());
            for (MemberRow m : r.members()) {
                members.add(new MemberRow(m.username(), m.rank(), 0, 0));
            }
            insertMembers(c, r.id(), members);
            return null;
        }));
    }

    @Override
    public CompletableFuture<Void> saveClan(ClanRow r) {
        return run(() -> db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE clans SET name = ?, tag = ?, leader = ?, kick_setting = ?,"
                    + " invite_setting = ?, allow_search_join = ?, clan_points = ?, version = version + 1, name_key = ?, tag_key = ?"
                    + " WHERE id = ? AND NOT deleted")) {
                p.setString(1, r.name());
                p.setString(2, r.tag());
                p.setString(3, r.leader());
                p.setInt(4, r.kickSetting());
                p.setInt(5, r.inviteSetting());
                p.setInt(6, r.allowSearchJoin());
                p.setInt(7, r.clanPoints());
                p.setString(8, ClanStore.key(r.name()));
                p.setString(9, ClanStore.key(r.tag()));
                p.setInt(10, r.id());
                p.executeUpdate();
            }
            deleteMembers(c, r.id());
            insertMembers(c, r.id(), r.members());
            return null;
        }));
    }

    @Override
    public CompletableFuture<Void> deleteClan(int id) {
        return run(() -> db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE clans SET deleted = true, version = version + 1 WHERE id = ?")) {
                p.setInt(1, id);
                p.executeUpdate();
            }
            deleteMembers(c, id);
            return null;
        }));
    }

    /**
     * As SQLite runs upstream's {@code LIKE} (SQLUtils.java:4-6): letters matched ignoring case in ASCII only, {@code _}
     * and {@code %} wild, and no escape character, so the backslash upstream puts before each is a character to match.
     */
    @Override
    public CompletableFuture<Void> updateRank(String username, int rank) {
        return run(() -> db.tx(c -> {
            try (PreparedStatement p = c.prepareStatement("UPDATE clan_members SET rank = ? WHERE " + ASCII_LOWER.formatted("username")
                    + " LIKE " + ASCII_LOWER.formatted("?") + " ESCAPE ''")) {
                p.setInt(1, rank);
                p.setString(2, username.replaceAll("_", "\\\\_").replaceAll("%", "\\\\%"));
                p.executeUpdate();
            }
            return null;
        }));
    }

    private static final String ASCII_LOWER = "translate(%s, 'ABCDEFGHIJKLMNOPQRSTUVWXYZ', 'abcdefghijklmnopqrstuvwxyz')";

    private static void deleteMembers(Connection c, int clan) throws SQLException {
        try (PreparedStatement p = c.prepareStatement("DELETE FROM clan_members WHERE clan_id = ?")) {
            p.setInt(1, clan);
            p.executeUpdate();
        }
    }

    /** The members in order, each as the identity of its name; a name no identity holds fails the write. */
    private static void insertMembers(Connection c, int clan, List<MemberRow> members) throws SQLException {
        if (members.isEmpty()) {
            return;
        }
        try (PreparedStatement p = c.prepareStatement("INSERT INTO clan_members (clan_id, ord, account_id, username, rank, kills, deaths,"
                + " username_key) SELECT ?, ?, a.id, ?, ?, ?, ?, ? FROM accounts a WHERE lower(a.username) = lower(?)")) {
            int ord = 0;
            for (MemberRow m : members) {
                p.setInt(1, clan);
                p.setInt(2, ord++);
                p.setString(3, m.username());
                p.setInt(4, m.rank());
                p.setInt(5, m.kills());
                p.setInt(6, m.deaths());
                p.setString(7, ClanStore.key(m.username()));
                p.setString(8, m.username());
                p.addBatch();
            }
            p.executeBatch();
        }
        try (PreparedStatement p = c.prepareStatement("SELECT count(*) FROM clan_members WHERE clan_id = ?")) {
            p.setInt(1, clan);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                if (rs.getInt(1) != members.size()) {
                    throw new IllegalStateException("a member of clan " + clan + " is no identity of this world");
                }
            }
        }
    }

    /** Waits for every write asked for, then lets the thread go. */
    @Override
    public void close() {
        lane.close();
    }
}
