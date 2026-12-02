package fastrsc.backbone.engine;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Path;
import java.time.Duration;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * What a world's death leaves stored after an item has passed between two players, a case per path
 * (docs/item-integrity.md §4), each on a world in a JVM of its own that is killed: the item is stored once, whenever
 * the kill comes. A trade's and a duel's saves are joint, and the two sides of any other hand-over are saved together:
 * deliberate deviations (design §2, D-joint-saves, D-handovers-saved-together).
 */
class WorldDeathTest {

    private static final int TRADE_REQUEST = 142;
    private static final int TRADE_OFFER = 46;
    private static final int TRADE_ACCEPT = 55;
    private static final int TRADE_CONFIRM = 104;
    private static final int DUEL_REQUEST = 103;
    private static final int DUEL_OFFER = 33;
    private static final int DUEL_FIRST_ACCEPT = 176;
    private static final int DUEL_SECOND_ACCEPT = 77;
    private static final int PLAYER_ATTACK = 171;
    private static final int X = 120;
    private static final int Y = 648;

    /**
     * Row 2: the loser's stake goes to the ground as the winner's and both are saved at the death; the winner takes it
     * and leaves; the kill finds the loser stored without it.
     */
    @Test
    void a_duels_stake_is_stored_once(@TempDir Path dir) throws Exception {
        try (KilledWorld w = KilledWorld.with(dir, "loser", "winner")) {
            w.give("loser", KilledWorld.BRONZE_PICKAXE, 1).at("winner", X + 1, Y)
                    .skill("winner", KilledWorld.ATTACK, 99, 99).skill("winner", KilledWorld.STRENGTH, 99, 99)
                    .skill("loser", KilledWorld.HITS, 1, 10).boot();
            Client loser = w.logIn("loser");
            Client winner = w.logIn("winner");
            w.pass(Duration.ofSeconds(2));
            loser.send(DUEL_REQUEST, KilledWorld.shorts(w.index(winner)));
            w.pass(Duration.ofSeconds(1));
            winner.send(DUEL_REQUEST, KilledWorld.shorts(w.index(loser)));
            w.pass(Duration.ofSeconds(2));
            loser.send(DUEL_OFFER, KilledWorld.offer(KilledWorld.BRONZE_PICKAXE, 1));
            w.pass(Duration.ofSeconds(2));
            loser.send(DUEL_FIRST_ACCEPT);
            winner.send(DUEL_FIRST_ACCEPT);
            w.pass(Duration.ofSeconds(2));
            loser.send(DUEL_SECOND_ACCEPT);
            winner.send(DUEL_SECOND_ACCEPT);
            w.until(() -> w.stored("loser", KilledWorld.BRONZE_PICKAXE) == 0, "the death's saves: the loser stored without its stake");
            assertEquals(w.writer("loser"), w.writer("winner"), "one transaction wrote both");
            w.fetch(winner, KilledWorld.BRONZE_PICKAXE);
            w.logOut(winner, "winner");
            w.kill();
            assertEquals(1, w.stored("winner", KilledWorld.BRONZE_PICKAXE), "the winner left with the stake");
            assertEquals(1, w.stored(KilledWorld.BRONZE_PICKAXE), "stored once");
        }
    }

    /**
     * Row 6: a player killed in the wilderness leaves its coins to the killer, who takes them and leaves.
     */
    @Test
    void a_kills_loot_is_stored_once(@TempDir Path dir) throws Exception {
        // Level 2 of the wilderness, 19 tiles from any NPC's spawn (the soak's spot).
        int x = 180;
        int y = 420;
        try (KilledWorld w = KilledWorld.with(dir, "victim", "killer")) {
            w.give("victim", KilledWorld.COINS, 1000).at("victim", x, y).at("killer", x + 1, y);
            for (String name : new String[] {"victim", "killer"}) {
                w.skill(name, KilledWorld.ATTACK, 99, 99).skill(name, KilledWorld.STRENGTH, 99, 99);
            }
            // Equal levels, so the wilderness lets the killer attack; the victim, at 1 of 99 hits, hits back, and the killer's
            // 99 keep it alive.
            w.skill("victim", KilledWorld.HITS, 1, 99).skill("killer", KilledWorld.HITS, 99, 99).boot();
            Client victim = w.logIn("victim");
            Client killer = w.logIn("killer");
            w.pass(Duration.ofSeconds(2));
            for (int i = 0; i < 10 && w.stored("killer", KilledWorld.COINS) == 0; i++) {
                killer.send(PLAYER_ATTACK, KilledWorld.shorts(w.index(victim)));
                w.pass(Duration.ofSeconds(3));
                w.take(killer, x, y, KilledWorld.COINS);
                w.pass(Duration.ofSeconds(2));
                if (i >= 2 && victim.seen.died()) {
                    // The killer's own save is its logout's: tried once the fight is over.
                    if (killer.logOut(Duration.ofSeconds(3))) {
                        break;
                    }
                }
            }
            w.until(() -> w.stored("killer", KilledWorld.COINS) == 1000, "the killer's final save holds the coins");
            assertTrue(victim != null);
            w.kill();
            assertEquals(0, w.stored("victim", KilledWorld.COINS), "the dead player was saved without its coins with the killer");
            assertEquals(1000, w.stored(KilledWorld.COINS), "stored once");
        }
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class Trade {
        /** Rows 1: the kill comes a moment after the trade's end, earlier each round; the pickaxe is stored once. */
        @Test
        void a_trade_is_stored_whole_or_not_at_all(@TempDir Path dir) throws Exception {
            for (int delay : new int[] {0, 150, 600}) {
                try (KilledWorld w = KilledWorld.with(dir.resolve("d" + delay), "giver", "taker")) {
                    w.give("giver", KilledWorld.BRONZE_PICKAXE, 1).at("taker", X + 1, Y).boot();
                    Client giver = w.logIn("giver");
                    Client taker = w.logIn("taker");
                    w.pass(Duration.ofSeconds(2));
                    giver.send(TRADE_REQUEST, KilledWorld.shorts(w.index(taker)));
                    w.pass(Duration.ofSeconds(1));
                    taker.send(TRADE_REQUEST, KilledWorld.shorts(w.index(giver)));
                    w.pass(Duration.ofSeconds(2));
                    giver.send(TRADE_OFFER, KilledWorld.offer(KilledWorld.BRONZE_PICKAXE, 1));
                    w.pass(Duration.ofSeconds(2));
                    giver.send(TRADE_ACCEPT);
                    taker.send(TRADE_ACCEPT);
                    w.pass(Duration.ofSeconds(2));
                    giver.send(TRADE_CONFIRM);
                    taker.send(TRADE_CONFIRM);
                    Thread.sleep(delay);
                    if (delay == 600) {
                        w.until(() -> w.stored("taker", KilledWorld.BRONZE_PICKAXE) == 1, "the trade's saves");
                        assertEquals(w.writer("giver"), w.writer("taker"), "one transaction wrote both");
                    }
                    w.kill();
                    assertEquals(1, w.stored(KilledWorld.BRONZE_PICKAXE), "killed " + delay + " ms after the confirms: stored once");
                }
            }
        }
    }

    /** A class of its own, so a test JVM runs it beside the rest of this file's. */
    static final class DropTaken {
        /** Row 3: a drop taken by another once it is public, who then leaves; the dropper's own autosave is minutes away. */
        @Test
        void a_drop_taken_by_another_is_stored_once(@TempDir Path dir) throws Exception {
            try (KilledWorld w = KilledWorld.with(dir, "giver", "taker")) {
                w.give("giver", KilledWorld.BRONZE_PICKAXE, 1).boot();
                Client giver = w.logIn("giver");
                Client taker = w.logIn("taker");
                w.pass(Duration.ofSeconds(4));
                w.drop(giver, 0);
                // A player's drop is its own for 64 s of game time (GroundItem.java:129, :165); then anyone's.
                w.pass(Duration.ofSeconds(70));
                w.takeUntilTaken(taker, X, Y, KilledWorld.BRONZE_PICKAXE);
                w.logOut(taker, "taker");
                assertEquals(1, w.stored("taker", KilledWorld.BRONZE_PICKAXE), "the taker's final save holds the pickaxe");
                w.kill();
                assertEquals(0, w.stored("giver", KilledWorld.BRONZE_PICKAXE), "the dropper was saved without it with the taker");
                assertEquals(1, w.stored(KilledWorld.BRONZE_PICKAXE), "stored once");
            }
        }
    }
}
