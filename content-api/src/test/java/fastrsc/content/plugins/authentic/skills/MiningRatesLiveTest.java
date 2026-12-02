package fastrsc.content.plugins.authentic.skills;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.server.ContentLiveWorld;
import fastrsc.server.login.Logins;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A swing at a rock gives the ore at Jagex's chance for the ore, as the recordings show,
 * a deliberate deviation (design §2, U210): interp(low, high) of the current level, whatever the pickaxe, where upstream
 * rolls one of 128 against the level + 40 - 1.5 × the requirement for every ore (Mining.java:383-385,
 * Formulae.java:332-343). On a live Uranium world over sockets, its tick at 40 ms, under ContentLiveWorld's boot seed;
 * runs only with {@code -Dfastrsc.dataRoot}.
 */
class MiningRatesLiveTest {

    private static final int RUNE_PICKAXE = 1262;
    private static final int CHARGED_DRAGONSTONE_AMULET = 597;
    private static final String SWING = "You swing your pick at the rock...";
    private static final String SCRATCH = "You only succeed in scratching the rock";
    /** A gem, found on any swing in place of its outcome (U232). */
    private static final String GEM = "You just found a";
    /** The gem table's nothing, on any swing in place of its outcome, ending the batch (U232). */
    private static final String SLIP = "You slip and fail to hit the rock";
    /** Ticks of 40 ms, and the respawns' upstream times scaled to them (ServerConfiguration.scaledGameMs). */
    private static final Map<String, String> FAST = Map.of("game_tick", "40", "duration_tick", "640");

    private static int count(String text, String what) {
        int n = 0;
        for (int i = text.indexOf(what); i >= 0; i = text.indexOf(what, i + what.length())) {
            n++;
        }
        return n;
    }

    private static int sceneryAt(ContentLiveWorld live, int x, int y) throws Exception {
        return live.content(w -> {
            GameObject o = w.getRegionManager().getRegion(x, y).getGameObject(new Point(x, y));
            return o == null ? -1 : o.getID();
        });
    }

    /** The miner's mining at {@code level}, current and max, fatigue none, the rune pickaxe its pack, and a charged dragonstone amulet worn if {@code dragonstone}. */
    private static void ready(ContentLiveWorld live, String name, int level, boolean dragonstone) throws Exception {
        live.call(world -> {
            Player p = world.onlinePlayer.apply(Logins.usernameToHash(name));
            int mining = world.skills.index("Mining");
            p.level[mining] = level;
            p.maxLevel[mining] = level;
            p.fatigue = 0;
            p.inventory.clear();
            p.inventory.add(new Item(RUNE_PICKAXE, 1, false, false));
            if (dragonstone) {
                p.inventory.add(new Item(CHARGED_DRAGONSTONE_AMULET, 1, false, true));
            }
            return null;
        });
    }

    /** Swings, successes (ores and gems) and slips from one click (custom opcode 136) on the rock at x,y, waited out to its batch's end; a slip is its last swing. */
    private static int[] click(ContentLiveWorld live, ContentLiveWorld.Client client, String name, String ore, int x, int y)
            throws Exception {
        String before = client.text();
        int swings = count(before, SWING);
        int ores = count(before, ore) + count(before, GEM);
        int scratches = count(before, SCRATCH);
        int slips = count(before, SLIP);
        client.send(136, ByteBuffer.allocate(4).putShort((short) x).putShort((short) y).array());
        try {
            ContentLiveWorld.waitFor(() -> {
                String t = client.text();
                return count(t, ore) + count(t, GEM) > ores || count(t, SLIP) > slips || count(t, SCRATCH) - scratches >= 12;
            }, "the click's last swing at " + x + "," + y);
        } catch (AssertionError e) {
            String since = client.text().substring(before.length());
            throw new AssertionError(e.getMessage() + "; sent since the click: "
                + String.join(" | ", java.util.Arrays.stream(since.split("[^\\x20-\\x7e]+")).filter(t -> t.length() > 3).toList()), e);
        }
        ContentLiveWorld.waitFor(() -> live.of(name, p -> !p.busy), "the batch's end");
        String after = client.text();
        String since = after.substring(before.length());
        int slip = since.lastIndexOf(SLIP);
        assertTrue(slip < 0 || !since.substring(slip).contains(SWING), "a swing after a slip: " + since);
        return new int[] {count(after, SWING) - swings, count(after, ore) + count(after, GEM) - ores, count(after, SLIP) - slips};
    }

    /** Swings on the rocks ({x, y, id}, the id or the one after it) in turn, each when it holds {@code rock}'s ore, until {@code swings} are made: the swings, the successes and the slips. */
    private static int[] mine(ContentLiveWorld live, ContentLiveWorld.Client client, String name, String ore, int level,
            boolean dragonstone, int[][] rocks, int swings) throws Exception {
        int[] ids = new int[rocks.length];
        for (int i = 0; i < rocks.length; i++) {
            ids[i] = sceneryAt(live, rocks[i][0], rocks[i][1]);
            assertTrue(ids[i] == rocks[i][2] || ids[i] == rocks[i][2] + 1, "rock " + rocks[i][2] + " at " + rocks[i][0] + "," + rocks[i][1] + ", not " + ids[i]);
        }
        int made = 0;
        int got = 0;
        int slipped = 0;
        for (int i = 0; made < swings; i = (i + 1) % rocks.length) {
            int[] rock = rocks[i];
            int id = ids[i];
            ContentLiveWorld.waitFor(() -> sceneryAt(live, rock[0], rock[1]) == id, "the rock at " + rock[0] + "," + rock[1] + " back");
            ready(live, name, level, dragonstone);
            assertNotNull(live.besideTile(name, rock[0], rock[1]), "a tile beside the rock");
            live.ticks(1);
            int[] r = click(live, client, name, ore, rock[0], rock[1]);
            made += r[0];
            got += r[1];
            slipped += r[2];
        }
        assertFalse(live.log().contains("plugin threw"), live.log());
        return new int[] {made, got, slipped};
    }

    private static ContentLiveWorld boot(Path dir, String name) throws Exception {
        return ContentLiveWorld.boot(dir, "uranium.conf", FAST, new ContentLiveWorld.Character(name, 10, 120, 648));
    }

    /** Barbarian Village's coal (Coal, 110 and 111, ObjectMining.xml), at level 61. */
    static final class Coal {

        private static final int[][] ROCKS = {{225, 504, 110}, {225, 505, 110}, {227, 507, 110}, {228, 505, 110}};

        /**
         * interp(16, 100) of level 61 is 68 of 256, 0.266 (Jagex's 2,045 of 7,724 at levels 61 to 65); upstream's is 56
         * of 128, 0.4375. Over 240 swings the bound is about three standard errors of Jagex's either side.
         */
        @Test
        void aCoalSwingAtLevel61GetsOreAboutOneTimeInFour(@TempDir Path dir) throws Exception {
            String name = "coalminer";
            try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
                int[] r = mine(live, client, name, "You manage to obtain some coal", 61, false, ROCKS, 240);
                double rate = (double) r[1] / r[0];
                assertTrue(rate > 0.18 && rate < 0.35, r[1] + " ores in " + r[0] + " swings");
            }
        }
    }

    /** Rimmington's clay (Clay, 114 and 115), on Jagex's (128, 400). */
    static final class Clay {

        private static final int[][] ROCKS = {{306, 639, 114}, {339, 608, 114}, {339, 609, 114}};

        /** interp(128, 400) of level 50 is past 256, so every swing gives. */
        @Test
        void everyClaySwingAtLevel50GetsClay(@TempDir Path dir) throws Exception {
            String name = "claydigger";
            try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
                int[] r = mine(live, client, name, "You manage to obtain some clay", 50, false, ROCKS, 40);
                assertEquals(r[0], r[1] + r[2], "every swing gives clay or slips (upstream's 89 of 128 would fail about 12 of 40)");
            }
        }

        /**
         * At level 41 it is 239 of 256: 6.6 scratches expected in 100 swings, none under the recordings' bare fit (131,
         * 518), certain from 36, and 37 under upstream's 80 of 128.
         */
        @Test
        void aClaySwingAtLevel41SometimesScratches(@TempDir Path dir) throws Exception {
            String name = "claypicker";
            try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
                int[] r = mine(live, client, name, "You manage to obtain some clay", 41, false, ROCKS, 100);
                int scratches = r[0] - r[1] - r[2];
                assertTrue(scratches >= 1 && scratches <= 18, scratches + " scratches in " + r[0] + " swings");
            }
        }
    }

    /** Tourist Trap's jail rocks (1030, "Tourist trap cave jail rocks"), at level 50: every swing gives, as Jagex's 382 did. */
    static final class JailRocks {

        private static final int[][] ROCKS = {{75, 3616, 1030}, {76, 3616, 1030}};

        @Test
        void everyJailRockSwingGivesRocks(@TempDir Path dir) throws Exception {
            String name = "jailbird";
            try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
                int[] r = mine(live, client, name, "You manage to obtain some rocks", 50, false, ROCKS, 30);
                assertEquals(r[0], r[1] + r[2], "every swing gives rocks or slips (upstream's 89 of 128 would fail about 9 of 30)");
            }
        }
    }

    /**
     * The runite rock at 353,3277 (Rune, 210, ObjectMining.xml), at level 54, below its 85, with the charged
     * dragonstone amulet: no swing can get the ore, and a gem still comes, as Jagex's did there at level 54 (R-0695eb1d at
     * 1:16:53.10, server packet 16835), and a slip ends a click, as Jagex's 51 did,
     * a deliberate deviation (design §2, U232), where upstream draws the gem only on a swing that got the ore and never
     * slips (Mining.java:239-240).
     */
    static final class RuniteBelowItsLevel {

        private static final int[][] ROCKS = {{353, 3277, 210}};

        /** 4 in 256 a swing reach the table: 2.5 gems and 3.1 slips expected in 360 swings, none from upstream; the seed fixes this player's stream. */
        @Test
        void aSwingBelowTheRocksLevelStillFindsAGemOrSlips(@TempDir Path dir) throws Exception {
            String name = "runeminer";
            try (ContentLiveWorld live = boot(dir, name); ContentLiveWorld.Client client = live.logIn(name)) {
                int[] r = mine(live, client, name, "You manage to obtain some runite ore", 54, true, ROCKS, 360);
                String text = client.text();
                assertEquals(0, count(text, "You manage to obtain some runite ore"), "no runite ore below level 85");
                assertTrue(r[1] >= 1 && r[1] <= 12, r[1] + " gems in " + r[0] + " swings");
                assertTrue(r[2] >= 1 && r[2] <= 14, r[2] + " slips in " + r[0] + " swings");
            }
        }
    }
}
