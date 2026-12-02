package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Dragon breaths as the recordings show them, on a live Uranium world, each started on the game thread: the fight's
 * start (DragonFireBreath.java:18-102 and the prayer drains, ElvargPrayerDrain.java, KingBlackDragonPrayerDrain.java),
 * a deliberate deviation (design §2, U228), and the breath at a player who casts at Elvarg or the King Black Dragon
 * (RangeUtils.java:156-183, SpellHandler.java:1431-1458), a deliberate deviation (design §2, U229). The levels are put
 * at their maximum, so none restores during the call. Runs only with {@code -Dfastrsc.dataRoot}.
 */
@SuppressWarnings("try")
class DragonBreathRecordedLiveTest {

    private static final int ELVARG = 196;
    private static final int BLUE_DRAGON = 202;
    private static final int BABY_BLUE_DRAGON = 203;
    private static final int BLACK_DRAGON = 291;
    private static final int KING_BLACK_DRAGON = 477;
    private static final int ANTI_DRAGON_BREATH_SHIELD = 420;
    private static final int ATTACK = 0;
    private static final int DEFENSE = 1;
    private static final int STRENGTH = 2;
    private static final int HITS = 3;
    private static final int RANGED = 4;
    private static final int PRAYER = 5;
    /** SEND_STAT's opcode ({@code Outbound.Stat}). */
    private static final int SEND_STAT = 159;

    /** The player beside the first NPC of the id, its levels set, the shield worn or not. */
    private static Npc ready(LiveWorld live, int npcId, boolean shield, int[][] levels) {
        Player p = live.server.online("slayer");
        Npc n = DragonBreathLiveTest.besideNpc(live.server.world(), p, npcId);
        if (shield) {
            p.inventory.add(new Item(ANTI_DRAGON_BREATH_SHIELD, 1, false, true));
        }
        for (int[] l : levels) {
            p.level[l[0]] = l[1];
            p.maxLevel[l[0]] = l[1];
        }
        return n;
    }

    private static int[] levels(Player p, int... stats) {
        int[] out = new int[stats.length];
        for (int i = 0; i < stats.length; i++) {
            out[i] = p.level[stats[i]];
        }
        return out;
    }

    private static LiveWorld boot(Path dir) throws Exception {
        return LiveWorld.boot(dir, "uranium.conf", Map.of(), new LiveWorld.Character("slayer", 10, 120, 648));
    }

    /**
     * The King Black Dragon attacked behind the shield: 15% of the Hits (47 of 47 recorded fights' starts, R-025b3dbf at
     * 2:41:39.66), prayer to a twenty-fifth (R-dada3892 at 0:33:28.86, 60 to 3), no ranged levels; upstream takes 4% and
     * the ranged levels by its table.
     */
    @Test
    void theKingBlackDragonAttackedBehindTheShieldTakesFifteenPercent(@TempDir Path dir) throws Exception {
        try (LiveWorld live = boot(dir); LiveWorld.Client client = live.logIn("slayer")) {
            live.ticks(2);
            int[] after = live.call(() -> {
                Player p = live.server.online("slayer");
                Npc kbd = ready(live, KING_BLACK_DRAGON, true, new int[][] {{HITS, 80}, {PRAYER, 60}, {RANGED, 38}});
                live.server.combatForTest().startCombat(p, kbd);
                return levels(p, HITS, PRAYER, RANGED);
            });
            assertArrayEquals(new int[] {80 - 12, 3, 38}, after, "Hits, prayer and ranged");
        }
    }

    /** A blue dragon at a player without the shield: 15% of the Hits and 2% of each melee level (9 of 9, R-840fc721). */
    @Test
    void aBlueDragonWithoutTheShieldTakesFifteenPercentAndTwoOfEachMeleeLevel(@TempDir Path dir) throws Exception {
        try (LiveWorld live = boot(dir); LiveWorld.Client client = live.logIn("slayer")) {
            live.ticks(2);
            int[] after = live.call(() -> {
                Player p = live.server.online("slayer");
                Npc blue = ready(live, BLUE_DRAGON, false, new int[][] {{HITS, 70}, {ATTACK, 49}, {DEFENSE, 70}, {STRENGTH, 72}});
                live.server.combatForTest().startCombat(blue, p);
                return levels(p, HITS, ATTACK, DEFENSE, STRENGTH);
            });
            assertArrayEquals(new int[] {60, 49, 69, 71}, after, "Hits, attack, defence and strength");
        }
    }

    /** A black dragon at a player without the shield: 20% of the Hits and 5% of each melee level (13 of 13, R-b735a596). */
    @Test
    void aBlackDragonWithoutTheShieldTakesTwentyPercentAndFiveOfEachMeleeLevel(@TempDir Path dir) throws Exception {
        try (LiveWorld live = boot(dir); LiveWorld.Client client = live.logIn("slayer")) {
            live.ticks(2);
            int[] after = live.call(() -> {
                Player p = live.server.online("slayer");
                Npc black = ready(live, BLACK_DRAGON, false, new int[][] {{HITS, 52}, {ATTACK, 42}, {DEFENSE, 50}, {STRENGTH, 60}});
                live.server.combatForTest().startCombat(black, p);
                return levels(p, HITS, ATTACK, DEFENSE, STRENGTH);
            });
            assertArrayEquals(new int[] {42, 40, 48, 57}, after, "Hits, attack, defence and strength");
        }
    }

    /** Separate classes, so test JVMs run them beside the rest of this file's. */
    static final class Shielded {

        /** A baby blue dragon behind the shield: no damage and no hit shown (94 of 94, R-0494d0d8). */
        @Test
        void aBabyBlueDragonBehindTheShieldShowsNoHit(@TempDir Path dir) throws Exception {
            try (LiveWorld live = boot(dir); LiveWorld.Client client = live.logIn("slayer")) {
                live.ticks(2);
                int[] after = live.call(() -> {
                    Player p = live.server.online("slayer");
                    Npc baby = ready(live, BABY_BLUE_DRAGON, true, new int[][] {{HITS, 60}});
                    live.server.combatForTest().startCombat(baby, p);
                    return new int[] {p.level[HITS], p.damageUpdate};
                });
                assertArrayEquals(new int[] {60, Mob.NO_DAMAGE}, after, "Hits and the hit shown");
            }
        }

        /** Elvarg attacking behind the shield: prayer to a fifth at any level, 19 to 4 (R-c1306d32 at 1:23:05.92). */
        @Test
        void elvargBehindTheShieldLeavesAFifthOfThePrayer(@TempDir Path dir) throws Exception {
            try (LiveWorld live = boot(dir); LiveWorld.Client client = live.logIn("slayer")) {
                live.ticks(2);
                int[] after = live.call(() -> {
                    Player p = live.server.online("slayer");
                    Npc elvarg = ready(live, ELVARG, true, new int[][] {{HITS, 34}, {PRAYER, 19}});
                    live.server.combatForTest().startCombat(elvarg, p);
                    return levels(p, HITS, PRAYER);
                });
                assertArrayEquals(new int[] {31, 4}, after, "Hits and prayer");
            }
        }
    }

    /** The King Black Dragon's breath at a player who opened on it in melee without the shield. */
    static final class OpenedOnWithoutTheShield {

        /**
         * 20% of the Hits, 2% of each melee level and half the ranged level, as at a shooter or caster, sent defence,
         * attack, strength, prayer, ranged (2 of 2: R-025b3dbf at 2:31:42.32, server packet 37185, Hits 79 to 64 and
         * ranged 9 to 5 at a maximum of 77; R-a84319d1 at 0:02:28.74, server packet 772, ranged 32 to 16). Upstream draws
         * the damage of U[0, 65], lowers the ranged level by its table, to 8 here, and no melee level.
         */
        @Test
        void theKingBlackDragonTakesTwentyPercentAndHalvesTheRangedLevel(@TempDir Path dir) throws Exception {
            try (LiveWorld live = boot(dir); LiveWorld.Client client = live.logIn("slayer")) {
                live.ticks(2);
                Object[] after = live.call(() -> {
                    Player p = live.server.online("slayer");
                    Npc kbd = ready(live, KING_BLACK_DRAGON, false,
                        new int[][] {{HITS, 82}, {ATTACK, 82}, {DEFENSE, 82}, {STRENGTH, 84}, {PRAYER, 60}, {RANGED, 77}});
                    p.level[HITS] = 79;
                    p.level[ATTACK] = 89;
                    p.level[DEFENSE] = 89;
                    p.level[STRENGTH] = 91;
                    p.level[PRAYER] = 1;
                    p.level[RANGED] = 9;
                    List<Integer> stats = statsSent(live, p, () -> live.server.combatForTest().startCombat(p, kbd));
                    return new Object[] {levels(p, HITS, ATTACK, DEFENSE, STRENGTH, PRAYER, RANGED), stats};
                });
                assertArrayEquals(new int[] {64, 88, 88, 90, 1, 5}, (int[]) after[0], "Hits, attack, defence, strength, prayer and ranged");
                assertEquals(List.of(DEFENSE, ATTACK, STRENGTH, PRAYER, RANGED), after[1], "the levels sent, Hits aside");
            }
        }
    }

    /** The King Black Dragon's breath when it opens on a player without the shield. */
    static final class OpeningWithoutTheShield {

        /**
         * 35% of the Hits and 10% of each melee level, each rounded down, and no ranged level, sent defence, attack,
         * strength, prayer (2 of 2: R-025b3dbf at 2:41:39.66, server packet 39888, Hits 67 to 44 and the boosted melee
         * levels 97, 97, 99 to 88, 88, 90; R-dada3892 at 0:18:51.36, server packet 4929, Hits 28 to 19 and defence 95 to
         * 86, where rounding to nearest would take 10 of each). Upstream draws the damage of U[0, 65] and lowers no level.
         */
        @Test
        void theKingBlackDragonTakesThirtyFivePercentAndTenOfEachMeleeLevel(@TempDir Path dir) throws Exception {
            try (LiveWorld live = boot(dir); LiveWorld.Client client = live.logIn("slayer")) {
                live.ticks(2);
                Object[] after = live.call(() -> {
                    Player p = live.server.online("slayer");
                    Npc kbd = ready(live, KING_BLACK_DRAGON, false,
                        new int[][] {{HITS, 82}, {ATTACK, 82}, {DEFENSE, 82}, {STRENGTH, 84}, {PRAYER, 60}, {RANGED, 77}});
                    p.level[HITS] = 28;
                    p.level[ATTACK] = 95;
                    p.level[DEFENSE] = 95;
                    p.level[STRENGTH] = 97;
                    p.level[PRAYER] = 0;
                    List<Integer> stats = statsSent(live, p, () -> live.server.combatForTest().startCombat(kbd, p));
                    return new Object[] {levels(p, HITS, ATTACK, DEFENSE, STRENGTH, PRAYER, RANGED), stats};
                });
                assertArrayEquals(new int[] {19, 86, 86, 88, 0, 77}, (int[]) after[0], "Hits, attack, defence, strength, prayer and ranged");
                assertEquals(List.of(DEFENSE, ATTACK, STRENGTH, PRAYER), after[1], "the levels sent, Hits aside");
            }
        }
    }

    /**
     * The skills of the SEND_STATs {@code work} sends {@code p}, Hits left out, read off its outbox on the game thread in
     * the u16 framing: a length of the opcode and the payload, the opcode, the skill first.
     */
    private static List<Integer> statsSent(LiveWorld live, Player p, Runnable work) {
        GameWorld world = live.server.world();
        p.out.take();
        p.out.plain(Codecs.Framing.U16, Codecs.generator(ClientProfile.Family.CUSTOM, world));
        try {
            work.run();
            byte[] b = p.out.take();
            List<Integer> out = new ArrayList<>();
            for (int i = 0; i + 3 < b.length; ) {
                int length = (b[i] & 0xFF) << 8 | b[i + 1] & 0xFF;
                if ((b[i + 2] & 0xFF) == SEND_STAT && (b[i + 3] & 0xFF) != HITS) {
                    out.add(b[i + 3] & 0xFF);
                }
                i += 2 + length;
            }
            return out;
        } finally {
            p.out.plain(Codecs.framing(ClientProfile.Family.CUSTOM), Codecs.generator(ClientProfile.Family.CUSTOM, world));
        }
    }

    /** The breath at a player who casts at the dragon. */
    static final class AtACaster {

        /**
         * Behind the shield the King Black Dragon takes 4% of the Hits, prayer to a twenty-fifth and 30% of the current
         * ranged level (1,006 of 1,006; R-ab695e48 at 0:06:11.70, 27 to 19 at a maximum of 38, where upstream's table leaves 20).
         */
        @Test
        void theKingBlackDragonBehindTheShieldTakesThirtyPercentOfTheRangedLevel(@TempDir Path dir) throws Exception {
            try (LiveWorld live = boot(dir); LiveWorld.Client client = live.logIn("slayer")) {
                live.ticks(2);
                int[] after = live.call(() -> {
                    Player p = live.server.online("slayer");
                    Npc kbd = ready(live, KING_BLACK_DRAGON, true, new int[][] {{HITS, 75}, {PRAYER, 51}, {RANGED, 38}});
                    p.level[RANGED] = 27;
                    live.server.combatForTest().breatheAtShooter(p, kbd);
                    return levels(p, HITS, PRAYER, RANGED);
                });
                assertArrayEquals(new int[] {72, 3, 19}, after, "Hits, prayer and ranged");
            }
        }

        /** Without the shield, 20% of the Hits, 2% of each melee level and half the ranged level (10 of 10, R-1f6736f9 at 2:22:07.68). */
        @Test
        void theKingBlackDragonWithoutTheShieldHalvesTheRangedLevel(@TempDir Path dir) throws Exception {
            try (LiveWorld live = boot(dir); LiveWorld.Client client = live.logIn("slayer")) {
                live.ticks(2);
                int[] after = live.call(() -> {
                    Player p = live.server.online("slayer");
                    Npc kbd = ready(live, KING_BLACK_DRAGON, false,
                        new int[][] {{HITS, 40}, {ATTACK, 60}, {DEFENSE, 59}, {STRENGTH, 63}, {RANGED, 47}});
                    p.level[RANGED] = 24;
                    live.server.combatForTest().breatheAtShooter(p, kbd);
                    return levels(p, HITS, ATTACK, DEFENSE, STRENGTH, RANGED);
                });
                assertArrayEquals(new int[] {32, 59, 58, 62, 12}, after, "Hits, attack, defence, strength and ranged");
            }
        }

        /** At Elvarg behind the shield, 10% of the Hits and prayer to a fifth (17 of 17, R-b1a71d24 at 6:19:56.92). */
        @Test
        void elvargBehindTheShieldTakesThePrayer(@TempDir Path dir) throws Exception {
            try (LiveWorld live = boot(dir); LiveWorld.Client client = live.logIn("slayer")) {
                live.ticks(2);
                int[] after = live.call(() -> {
                    Player p = live.server.online("slayer");
                    Npc elvarg = ready(live, ELVARG, true, new int[][] {{HITS, 46}, {PRAYER, 38}});
                    live.server.combatForTest().breatheAtShooter(p, elvarg);
                    return levels(p, HITS, PRAYER);
                });
                assertEquals(42, after[0], "Hits");
                assertEquals(8, after[1], "prayer");
            }
        }
    }
}
