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
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A click on a rock that empties or goes before the miner reaches it, and a swing at an empty rock, as the recordings
 * show. On a live Uranium world over sockets, its tick at 40 ms; runs only with {@code -Dfastrsc.dataRoot}.
 */
class StaleRockClickLiveTest {

    private static final int RUNE_PICKAXE = 1262;
    private static final int EMPTY_ROCK = 98;
    private static final String SWING = "You swing your pick at the rock...";
    private static final String NO_ORE = "There is currently no ore available in this rock";
    private static final String ORE = "You manage to obtain some";
    private static final String SCRATCH = "You only succeed in scratching the rock";
    private static final Map<String, String> FAST = Map.of("game_tick", "40", "duration_tick", "640");
    /** Rimmington's copper (100, ObjectMining.xml). */
    private static final int[] COPPER = {309, 635, 100};

    private static int count(String text, String what) {
        int n = 0;
        for (int i = text.indexOf(what); i >= 0; i = text.indexOf(what, i + what.length())) {
            n++;
        }
        return n;
    }

    /** The miner at level 99 with the rune pickaxe, fatigue none. */
    private static void ready(ContentLiveWorld live, String name) throws Exception {
        live.call(world -> {
            Player p = world.onlinePlayer.apply(Logins.usernameToHash(name));
            int mining = world.skills.index("Mining");
            p.level[mining] = 99;
            p.maxLevel[mining] = 99;
            p.fatigue = 0;
            p.inventory.clear();
            p.inventory.add(new Item(RUNE_PICKAXE, 1, false, false));
            return null;
        });
    }

    /**
     * The miner put {@code back} tiles behind the free tile beside the rock, on a straight run of free tiles: the tile
     * beside it, where the walk ends.
     */
    private static int[] behind(ContentLiveWorld live, String name, int x, int y, int back) throws Exception {
        int[] beside = live.besideTile(name, x, y);
        assertNotNull(beside, "a tile beside the rock");
        int dx = Integer.signum(beside[0] - x);
        int dy = Integer.signum(beside[1] - y);
        boolean placed = live.call(world -> {
            for (int k = 1; k <= back; k++) {
                if (world.traversalMask(beside[0] + k * dx, beside[1] + k * dy) != 0) {
                    return false;
                }
            }
            Player p = world.onlinePlayer.apply(Logins.usernameToHash(name));
            p.x = beside[0] + back * dx;
            p.y = beside[1] + back * dy;
            world.regions.moved(p);
            return true;
        });
        assertTrue(placed, "a straight run of " + back + " free tiles behind " + beside[0] + "," + beside[1]);
        return beside;
    }

    /** The walk to the tile beside the rock (custom opcode 16) and the click on it (136), read together. */
    private static void walkAndClick(ContentLiveWorld.Client client, int[] beside, int x, int y) throws Exception {
        client.sendTogether(ContentLiveWorld.frame(16, ByteBuffer.allocate(4).putShort((short) beside[0]).putShort((short) beside[1]).array()),
                ContentLiveWorld.frame(136, ByteBuffer.allocate(4).putShort((short) x).putShort((short) y).array()));
    }

    private static GameObject rockAt(fastrsc.content.api.model.world.World w, int x, int y) {
        return w.getRegionManager().getRegion(x, y).getGameObject(new Point(x, y));
    }

    /**
     * The items shown in a bubble over the player of that index in the frames the world sent (custom framing: a u16 frame
     * size, the opcode, the payload), from the byte {@code from} on: the action bubbles lead opcode 234's updates, each
     * a u16 index, type 0 and the u16 item.
     */
    private static List<Integer> bubbles(String text, int index, int from) {
        byte[] b = text.getBytes(StandardCharsets.ISO_8859_1);
        List<Integer> out = new ArrayList<>();
        for (int at = 0; at + 3 <= b.length; ) {
            int size = ((b[at] & 0xff) << 8) | (b[at + 1] & 0xff);
            if (size < 3 || at + size > b.length) {
                break;
            }
            if ((b[at + 2] & 0xff) == 234 && at >= from) {
                int p = at + 3;
                int n = ((b[p] & 0xff) << 8) | (b[p + 1] & 0xff);
                p += 2;
                for (int i = 0; i < n && p + 5 <= at + size && b[p + 2] == 0; i++, p += 5) {
                    if ((((b[p] & 0xff) << 8) | (b[p + 1] & 0xff)) == index) {
                        out.add(((b[p + 3] & 0xff) << 8) | (b[p + 4] & 0xff));
                    }
                }
            }
            at += size;
        }
        return out;
    }

    /**
     * Copper emptied while the miner walks to it: on arrival the rock is an empty rock, so the swing finds no ore, as
     * Jagex's did, a deliberate deviation (design §2, U234), where upstream mines the rock of the click and gets the
     * copper (GameObjectAction.java:55, :61-80; Mining.java:128, :193).
     */
    @Test
    void aRockEmptiedDuringTheWalkIsAnEmptyRockOnArrival(@TempDir Path dir) throws Exception {
        String name = "lateminer";
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", FAST, new ContentLiveWorld.Character(name, 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn(name)) {
            ready(live, name);
            int[] beside = behind(live, name, COPPER[0], COPPER[1], 4);
            live.ticks(1);
            String before = client.text();
            walkAndClick(client, beside, COPPER[0], COPPER[1]);
            ContentLiveWorld.waitFor(() -> live.of(name, p -> p.walkToAction != null), "the click read");
            boolean emptied = live.content(w -> {
                GameObject rock = rockAt(w, COPPER[0], COPPER[1]);
                if (rock == null || rock.getID() != COPPER[2]) {
                    return false;
                }
                w.replaceGameObject(rock, new GameObject(w, rock.getLocation(), EMPTY_ROCK, rock.getDirection(), rock.getType()));
                return true;
            });
            assertTrue(emptied, "the copper emptied");
            boolean onTheWay = live.of(name, p -> Math.max(Math.abs(p.x - COPPER[0]), Math.abs(p.y - COPPER[1])) > 1);
            assertTrue(onTheWay, "the miner still on the way");
            ContentLiveWorld.waitFor(() -> client.text().substring(before.length()).contains(NO_ORE), "the empty rock's line");
            String since = client.text().substring(before.length());
            assertEquals(1, count(since, SWING), since);
            assertEquals(0, count(since, ORE), "no copper from the emptied rock");
            assertEquals(0, count(since, SCRATCH), since);
            assertFalse(live.log().contains("plugin threw"), live.log());
        }
    }

    /**
     * Copper gone from its tile while the miner walks to it: the action ends then, with the walk and nothing sent, a
     * deliberate deviation (design §2, U234), where upstream walks on and mines the rock of the click
     * (GameObjectAction.java:55, :61-80).
     */
    @Test
    void aRockGoneDuringTheWalkEndsTheAction(@TempDir Path dir) throws Exception {
        String name = "lostminer";
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", FAST, new ContentLiveWorld.Character(name, 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn(name)) {
            ready(live, name);
            int[] beside = behind(live, name, COPPER[0], COPPER[1], 4);
            live.ticks(1);
            String before = client.text();
            walkAndClick(client, beside, COPPER[0], COPPER[1]);
            ContentLiveWorld.waitFor(() -> live.of(name, p -> p.walkToAction != null), "the click read");
            boolean gone = live.content(w -> {
                GameObject rock = rockAt(w, COPPER[0], COPPER[1]);
                if (rock == null || rock.getID() != COPPER[2]) {
                    return false;
                }
                w.unregisterGameObject(rock);
                return true;
            });
            assertTrue(gone, "the copper gone");
            live.ticks(10);
            String since = client.text().substring(before.length());
            assertEquals(0, count(since, SWING), "no swing at a tile with no rock: " + since);
            boolean stopped = live.of(name, p -> Math.max(Math.abs(p.x - COPPER[0]), Math.abs(p.y - COPPER[1])) > 1);
            assertTrue(stopped, "the walk ended short of the rock");
            assertFalse(live.log().contains("plugin threw"), live.log());
        }
    }

    /**
     * A swing at an empty rock: the sound, "You swing your pick at the rock..." and "There is currently no ore available
     * in this rock", and no pickaxe over the miner, as Jagex's 99 such swings showed none,
     * a deliberate deviation (design §2, U236), where upstream shows the pickaxe (Mining.java:195-196).
     */
    @Test
    void anEmptyRockShowsNoPickaxe(@TempDir Path dir) throws Exception {
        String name = "emptyminer";
        try (ContentLiveWorld live = ContentLiveWorld.boot(dir, "uranium.conf", FAST, new ContentLiveWorld.Character(name, 10, 120, 648));
                ContentLiveWorld.Client client = live.logIn(name)) {
            ready(live, name);
            live.content(w -> {
                GameObject rock = rockAt(w, COPPER[0], COPPER[1]);
                w.replaceGameObject(rock, new GameObject(w, rock.getLocation(), EMPTY_ROCK, rock.getDirection(), rock.getType()));
                return null;
            });
            assertNotNull(live.besideTile(name, COPPER[0], COPPER[1]), "a tile beside the rock");
            int index = live.of(name, p -> p.index);
            live.ticks(1);
            String before = client.text();
            client.send(136, ByteBuffer.allocate(4).putShort((short) COPPER[0]).putShort((short) COPPER[1]).array());
            ContentLiveWorld.waitFor(() -> client.text().substring(before.length()).contains(NO_ORE), "the empty rock's line");
            live.ticks(2);
            String since = client.text().substring(before.length());
            assertEquals(1, count(since, SWING), since);
            assertEquals(List.of(), bubbles(client.text(), index, before.length()), "no pickaxe over the miner");
        }
    }
}
