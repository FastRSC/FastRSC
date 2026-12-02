package fastrsc.server.persist;

import fastrsc.server.CheckResult;
import fastrsc.server.social.ClanState;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;

/**
 * A world's own record of its clans: upstream's {@code clan} and {@code clan_players} tables (add_clans.sqlite) as
 * {@code ClanManager} reads and writes them (ClanManager.java:106-254, the queries MySqlQueries.java:190-197). Each
 * call is upstream's statements for one of its methods, in its order. Rows go in as copies taken when the call is
 * made, so the clan may change before the write runs.
 */
public interface ClanTables {

    /** A member as {@code clan_players} holds it. */
    record MemberRow(String username, int rank, int kills, int deaths) {}

    /** A clan as {@code clan} holds it, with its members in their order. */
    record ClanRow(int id, String name, String tag, String leader, int kickSetting, int inviteSetting, int allowSearchJoin,
            int clanPoints, List<MemberRow> members) {

        /** {@code c} as it stands. */
        public static ClanRow of(ClanState.Clan c) {
            List<MemberRow> members = new ArrayList<>(c.members.size());
            for (ClanState.Member m : c.members) {
                members.add(new MemberRow(m.username, m.rank, m.kills, m.deaths));
            }
            return new ClanRow(c.id, c.name, c.tag, c.leader == null ? null : c.leader.username, c.settings[0], c.settings[1],
                    c.settings[2], c.points, List.copyOf(members));
        }
    }

    /** Every clan in the table's order, and the id the next clan made gets: one past every id the table has given. */
    record Loaded(List<ClanRow> clans, int nextId) {}

    /** {@code getClans} then each clan's {@code getClanMembers} (ClanManager.java:121-157). */
    @CheckResult
    CompletableFuture<Loaded> loadClans();

    /**
     * {@code databaseCreateClan} (ClanManager.java:159-182): the clan row with the name, tag and leader alone, so its
     * settings are the table's defaults (kick 1, invite 1, search 2, add_clans.sqlite:9-11), then its members with no
     * kills or deaths.
     */
    @CheckResult
    CompletableFuture<Void> createClan(ClanRow c);

    /** {@code saveClanChanges} (ClanManager.java:112-119): the clan row, then its members deleted and written again. */
    @CheckResult
    CompletableFuture<Void> saveClan(ClanRow c);

    /** {@code deleteClan}: the clan row, then its members (GameDatabase.java:623-626). */
    @CheckResult
    CompletableFuture<Void> deleteClan(int id);

    /**
     * {@code updateClanRankPlayer} (ClanManager.java:243-254): the rank of every member row whose name is {@code LIKE}
     * the name with its {@code _} and {@code %} escaped, though no escape character is declared (SQLUtils.java:4-6).
     */
    @CheckResult
    CompletableFuture<Void> updateRank(String username, int rank);
}
