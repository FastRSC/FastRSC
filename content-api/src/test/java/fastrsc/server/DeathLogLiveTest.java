package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.model.player.Item;
import fastrsc.server.persist.GameLogRow;
import fastrsc.server.persist.GameLogWriter;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CopyOnWriteArrayList;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The death log's {@code generic_logs} row on a live Uranium world. Runs only with {@code -Dfastrsc.dataRoot}. */
class DeathLogLiveTest {

    private static final int ADMIN = 1;
    private static final int USER = 10;
    private static final int COINS = 10;

    /**
     * A player an admin's {@code ::kill} kills (Admins.java:1422-1447) drops its coins, and the row names the dead, the
     * killer, the tile and the coins (Inventory.java:491-538, DeathLog.java:42-58).
     */
    @Test
    void aDeathWritesTheGenericLogRowOfWhatWasDropped(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("staffer", ADMIN, 120, 648),
                        new ContentLiveWorld.Character("victim", USER, 121, 648));
                ContentLiveWorld.Client staff = live.logIn("staffer");
                ContentLiveWorld.Client victim = live.logIn("victim")) {
            List<GameLogRow> rows = new CopyOnWriteArrayList<>();
            live.call(world -> world.gameLogs = new GameLogWriter(rows::addAll, Set.of(GameLogRow.Table.GENERIC_LOGS), line -> {}));
            live.of("victim", p -> {
                p.inventory.clear();
                p.inventory.add(new Item(COINS, 1500, false, false));
                return true;
            });
            live.ticks(2);
            String killer = live.of("staffer", p -> "[Player:" + p.index + ":" + p.username + " @ (" + p.x + ", " + p.y + ")]");
            String dead = live.of("victim", p -> p.username + " was killed (duel:false) by " + killer + " on (" + p.x + ", " + p.y + ")");
            staff.command("kill victim");
            ContentLiveWorld.waitFor(() -> staff.text().contains("Killed "), "the kill");
            live.call(world -> {
                world.gameLogs.flush();
                return null;
            });
            ContentLiveWorld.waitFor(() -> !rows.isEmpty(), "the death log");
            assertEquals(List.of(dead + " and dropped ([id:10] Coins x 1,500),"), rows.stream().map(r -> r.values().getLast()).toList());
        }
    }

    /**
     * A player who dies in a duel drops its stake to the opponent, and the row names the opponent and the stake
     * (Duel.java:170-196). The duel's state is set in the engine, not dealt over packets; the death is an admin's
     * {@code ::kill}.
     */
    @Test
    void aDeathInADuelWritesTheRowOfTheStake(@TempDir Path dir) throws Exception {
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", Map.of(), new ContentLiveWorld.Character("staffer", ADMIN, 120, 648),
                        new ContentLiveWorld.Character("loser", USER, 121, 648), new ContentLiveWorld.Character("winner", USER, 122, 648));
                ContentLiveWorld.Client staff = live.logIn("staffer");
                ContentLiveWorld.Client loser = live.logIn("loser");
                ContentLiveWorld.Client winner = live.logIn("winner")) {
            List<GameLogRow> rows = new CopyOnWriteArrayList<>();
            live.call(world -> world.gameLogs = new GameLogWriter(rows::addAll, Set.of(GameLogRow.Table.GENERIC_LOGS), line -> {}));
            fastrsc.server.model.player.Player opponent = live.of("winner", p -> p);
            live.of("loser", p -> {
                p.inventory.clear();
                p.inventory.add(new Item(COINS, 1500, false, false));
                p.duel.recipient = opponent;
                p.duel.offer.add(new Item(COINS, 500, false, false));
                p.duel.active = true;
                return true;
            });
            live.ticks(2);
            String killer = live.of("winner", p -> "[Player:" + p.index + ":" + p.username + " @ (" + p.x + ", " + p.y + ")]");
            String dead = live.of("loser", p -> p.username + " was killed (duel:true) by " + killer + " on (" + p.x + ", " + p.y + ")");
            staff.command("kill loser");
            ContentLiveWorld.waitFor(() -> staff.text().contains("Killed "), "the kill:\n" + live.log());
            live.call(world -> {
                world.gameLogs.flush();
                return null;
            });
            ContentLiveWorld.waitFor(() -> !rows.isEmpty(), "the death log");
            assertEquals(List.of(dead + " and dropped ([id:10] Coins x 500),"), rows.stream().map(r -> r.values().getLast()).toList());
            assertEquals(List.of(1000), live.of("loser", p -> p.inventory.stream().map(i -> i.amount).toList()), "the rest of the coins kept");
        }
    }
}
