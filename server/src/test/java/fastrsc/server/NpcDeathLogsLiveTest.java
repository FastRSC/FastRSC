package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.login.Logins;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.npc.NpcDeath;
import fastrsc.server.persist.GameLogRow;
import fastrsc.server.persist.GameLogWriter;
import java.lang.reflect.Field;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.function.Predicate;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * What an NPC's death writes and whom it tells, on a live world through its own death handler, its game logs in its
 * Postgres: each rolled drop's {@code droplogs} row (Npc.java:600-607, :619-626, GameDatabase.java:784-791); the live
 * feed's row for a valuable drop naming a loot owner who is not in the world, as {@code new Player(world, hash)} names
 * one (Player.java:462-466, Npc.java:344-350); and an NPC with no drop table, whose listeners are cleared with its
 * removal (Npc.java:420-426), so an NPC loot event's prize on it is not given (Npc.java:371-373). Uranium, every rolled
 * drop valuable (its ratio is 0, DropTable.java:266-292). NPCs are killed until one's roll drops an item. Runs only with
 * {@code -Dfastrsc.dataRoot}.
 */
class NpcDeathLogsLiveTest {

    /** The NPCs whose removal a plugin makes, which a death leaves at once (Npc.java:48-59, :323-330). */
    private static final Set<Integer> PLUGIN_REMOVED = Set.of(473, 35, 96, 315, 276, 364, 401, 822, 827, 828);

    @Test
    void a_death_logs_its_drops_names_an_offline_owner_and_tells_no_listener_of_an_npc_without_drops(@TempDir Path dir)
            throws Exception {
        try (LiveWorld live = LiveWorld.boot(dir, "uranium.conf", Map.of("valuable_drop_messages", "true"),
                new LiveWorld.Character("killer", 10, 120, 648), new LiveWorld.Character("gone owner", 10, 120, 648));
                LiveWorld.Client client = live.logIn("killer")) {
            Field field = GameServer.class.getDeclaredField("npcDeath");
            field.setAccessible(true);
            NpcDeath death = (NpcDeath) field.get(live.server);
            long gone = Logins.usernameToHash("gone owner");
            List<String> told = new ArrayList<>();
            List<GameLogRow> online = new ArrayList<>();
            List<GameLogRow> offline = new ArrayList<>();
            long killerId = live.call(() -> {
                GameWorld w = live.server.world();
                Player killer = w.onlinePlayer.apply(Logins.usernameToHash("killer"));
                GameLogWriter kept = w.gameLogs;
                List<GameLogRow> seen = new ArrayList<>();
                w.gameLogs = new GameLogWriter(rows -> {
                    synchronized (seen) {
                        seen.addAll(rows);
                    }
                }, java.util.EnumSet.allOf(GameLogRow.Table.class), line -> {});
                try {
                    online.addAll(killUntilALiveFeedRow(w, death, killer, 0, seen));
                    offline.addAll(killUntilALiveFeedRow(w, death, killer, gone, seen));
                    Npc bare = npc(w, n -> w.image.drops().table(n.id) == null && !PLUGIN_REMOVED.contains(n.id));
                    bare.deathListeners.add((p, n) -> told.add(p.username + " killed " + n.def.name()));
                    death.killedBy(bare, killer);
                } finally {
                    w.gameLogs.close();
                    w.gameLogs = kept;
                }
                for (GameLogRow r : online) {
                    kept.add(r);
                }
                for (GameLogRow r : offline) {
                    kept.add(r);
                }
                return killer.databaseId;
            });
            live.server.world().gameLogs.flush();
            assertTrue(!client.closed(), "the killer stays in");
            List<String> drops = rows(live, "drop");
            List<String> feeds = rows(live, "live_feed");
            org.junit.jupiter.api.Assertions.assertAll(
                    () -> assertEquals(List.of(), told, "no listener of an NPC without a drop table is told"),
                    () -> {
                        assertEquals(count(online, "droplogs") + count(offline, "droplogs"), drops.size(), drops.toString());
                        assertTrue(count(online, "droplogs") > 0, "a droplogs row a rolled drop: " + online);
                        assertTrue(count(offline, "droplogs") > 0, "an offline owner's too: " + offline);
                        assertTrue(drops.getFirst().startsWith(killerId + " {"), "the online owner's: " + drops);
                        assertTrue(drops.getFirst().contains("\"npc\": "), drops.toString());
                        assertTrue(drops.getLast().startsWith("null {"), "an offline owner has no character here: " + drops);
                    },
                    () -> {
                        assertTrue(feeds.getFirst().startsWith(killerId + " has obtained "), feeds.toString());
                        assertTrue(feeds.getLast().startsWith("null has obtained "), feeds.toString());
                        assertTrue(feeds.getLast().endsWith("{\"username\": \"" + Logins.hashToUsername(gone) + "\"}"),
                                "the offline owner named: " + feeds);
                    });
        }
    }

    /**
     * NPCs with a drop table killed by {@code killer}, the loot owner {@code owner}'s most damage where it is not 0, until a
     * kill writes a live feed row: that kill's rows.
     */
    private static List<GameLogRow> killUntilALiveFeedRow(GameWorld w, NpcDeath death, Player killer, long owner, List<GameLogRow> seen) {
        for (int tries = 0; tries < 200; tries++) {
            Npc n = npc(w, x -> w.image.drops().table(x.id) != null && w.image.drops().table(x.id).totalWeight() > 0
                    && !PLUGIN_REMOVED.contains(x.id));
            if (owner != 0) {
                n.addCombatDamage(owner, 1);
            }
            synchronized (seen) {
                seen.clear();
            }
            death.killedBy(n, killer);
            w.gameLogs.flush();
            synchronized (seen) {
                if (count(seen, "live_feeds") > 0) {
                    return new ArrayList<>(seen);
                }
            }
        }
        throw new AssertionError("no kill of 200 rolled an item");
    }

    private static long count(List<GameLogRow> rows, String table) {
        return rows.stream().filter(r -> r.table().name.equals(table)).count();
    }

    private static Npc npc(GameWorld w, Predicate<Npc> which) {
        for (int i = 0; i < w.npcCount; i++) {
            Npc n = w.npcs[i];
            if (n != null && !n.killed && which.test(n)) {
                return n;
            }
        }
        throw new AssertionError("no such NPC in the world");
    }

    /** The game log's rows of {@code kind} in their order: the actor, the message and the detail. */
    private static List<String> rows(LiveWorld live, String kind) throws Exception {
        List<String> out = new ArrayList<>();
        try (var c = live.sql(); var p = c.prepareStatement("SELECT actor, message, detail::text FROM game_log WHERE kind::text = ?"
                + " ORDER BY chunk, line")) {
            p.setString(1, kind);
            try (var rs = p.executeQuery()) {
                while (rs.next()) {
                    out.add(rs.getObject(1) + " " + (rs.getString(2) == null ? "" : rs.getString(2) + " ") + rs.getString(3));
                }
            }
        }
        return out;
    }
}
