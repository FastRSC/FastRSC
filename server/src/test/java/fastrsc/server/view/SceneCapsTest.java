package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.world.spawn.SceneryLoc;
import java.lang.reflect.RecordComponent;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * A viewer past its client's lists, a deliberate deviation (design §2, U257): of the ground items in range, an authentic
 * client is shown its own and then the nearest, at most 393; of the scenery, the map's and then the nearest, at most
 * 1,500, those placed since the boot, as fires are, shown last. The view checks each pass against the walk and the full
 * pass itself (its test capability). A view under the lists sends what a client of no such limits is sent. Needs
 * {@code -Dfastrsc.dataRoot}.
 */
class SceneCapsTest {

    private static final int BONES = 20;
    private static final int FIRE = 97;
    /** Varrock's west bank, among buildings, where the map's scenery stands about. */
    private static final int BANK_X = 150;
    private static final int BANK_Y = 505;

    private static GameWorld world(boolean populated) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        if (populated) {
            world.populate();
        }
        return world;
    }

    private static ViewUpdater view(GameWorld world) {
        ViewUpdater view = new ViewUpdater(world);
        view.checkPacked(true);
        return view;
    }

    /** A 235 client's player at ({@code x}, {@code y}), of {@code profile} or the family's own. */
    private static Player viewer(GameWorld world, int x, int y, ClientProfile profile) {
        Player p = TestWorld.player(world, "viewer", 0, x, y);
        p.profile = profile != null ? profile : ClientProfile.of(235, ClientProfile.LoginLimits.NONE, false);
        return p;
    }

    /** The 235 profile with no lists: each of the three at its most. */
    private static ClientProfile unlimited() throws Exception {
        ClientProfile p = ClientProfile.of(235, ClientProfile.LoginLimits.NONE, false);
        RecordComponent[] parts = ClientProfile.class.getRecordComponents();
        Object[] values = new Object[parts.length];
        Class<?>[] types = new Class<?>[parts.length];
        for (int i = 0; i < parts.length; i++) {
            types[i] = parts[i].getType();
            String name = parts[i].getName();
            values[i] = name.equals("maxGroundItems") || name.equals("maxScenery") || name.equals("maxBoundaries")
                    ? Integer.MAX_VALUE
                    : parts[i].getAccessor().invoke(p);
        }
        return ClientProfile.class.getDeclaredConstructor(types).newInstance(values);
    }

    private static byte[] tick(GameWorld world, ViewUpdater view, Player p) {
        view.startUpdates();
        view.sendUpdatePackets(p);
        byte[] out = p.out.take();
        world.skipTicks(1);
        return out;
    }

    private static int distance(Player p, int x, int y) {
        return Math.max(Math.abs(x - p.x), Math.abs(y - p.y));
    }

    /** {@code n} bones nobody owns about ({@code x}, {@code y}), two to a tile, the nearest first. */
    private static List<GroundItem> pile(GameWorld world, int x, int y, int n) {
        List<GroundItem> out = new ArrayList<>();
        for (int r = 0; r < 16 && out.size() < n; r++) {
            for (int dx = -r; dx <= r && out.size() < n; dx++) {
                for (int dy = -r; dy <= r && out.size() < n; dy++) {
                    if (Math.max(Math.abs(dx), Math.abs(dy)) != r) {
                        continue;
                    }
                    for (int k = 0; k < 2 && out.size() < n; k++) {
                        out.add(world.placeItem(BONES, 1, false, null, x + dx, y + dy));
                    }
                }
            }
        }
        return out;
    }

    private static List<GroundItem> shown(Player p, List<GroundItem> items) {
        return items.stream().filter(g -> p.view.items.contains(g)).toList();
    }

    /** Every one shown is as near as every one held back. */
    private static void nearestFirst(Player p, List<GroundItem> items) {
        int farthest = items.stream().filter(g -> p.view.items.contains(g)).mapToInt(g -> distance(p, g.x, g.y)).max().orElse(0);
        int nearest = items.stream().filter(g -> !p.view.items.contains(g)).mapToInt(g -> distance(p, g.x, g.y)).min()
                .orElse(Integer.MAX_VALUE);
        assertTrue(farthest <= nearest, "a shown item " + farthest + " tiles off, a held one " + nearest);
    }

    @Test
    void a_pile_past_the_list_shows_the_viewers_own_and_the_nearest() throws Exception {
        GameWorld world = world(false);
        ViewUpdater view = view(world);
        Player p = viewer(world, 693, 525, null);
        assertEquals(393, p.profile.maxGroundItems());
        tick(world, view, p);
        List<GroundItem> items = pile(world, 693, 525, 700);
        List<GroundItem> own = new ArrayList<>();
        for (int k = 0; k < 5; k++) {
            own.add(world.placeItem(BONES, 1, false, p, 693 + 14, 525 - 3 + k));
        }
        tick(world, view, p);
        assertEquals(393, p.view.items.count());
        assertEquals(own, shown(p, own), "the viewer's own, the farthest, are shown");
        assertEquals(388, shown(p, items).size());
        nearestFirst(p, items);
        for (int t = 0; t < 3; t++) {
            tick(world, view, p);
            assertEquals(393, p.view.items.count(), "settled");
        }
    }

    @Test
    void an_item_held_back_is_shown_as_room_frees_and_as_the_viewer_walks() throws Exception {
        GameWorld world = world(false);
        ViewUpdater view = view(world);
        Player p = viewer(world, 693, 525, null);
        List<GroundItem> items = pile(world, 693, 525, 600);
        tick(world, view, p);
        List<GroundItem> before = shown(p, items);
        assertEquals(393, before.size());
        // Ten of the nearest taken: ten of those held back come in.
        List<GroundItem> taken = before.subList(0, 10);
        for (GroundItem g : taken) {
            world.unregisterItem(g);
        }
        tick(world, view, p);
        List<GroundItem> live = items.stream().filter(g -> !taken.contains(g)).toList();
        assertEquals(393, p.view.items.count());
        assertEquals(393, shown(p, live).size());
        nearestFirst(p, live);
        // Walking off over a cell's edge: the choice follows the viewer.
        for (int t = 0; t < 11; t++) {
            p.x++;
            world.regions.moved(p);
            tick(world, view, p);
            assertTrue(p.view.items.count() <= 393);
        }
        nearestFirst(p, live);
        // Taken down to under the list: every one in range is shown.
        for (GroundItem g : live.subList(200, live.size())) {
            world.unregisterItem(g);
        }
        tick(world, view, p);
        List<GroundItem> left = live.subList(0, 200);
        int r = world.config.client().viewDistance();
        long inRange = left.stream().filter(g -> Math.abs((g.x >> 3) - (p.x >> 3)) <= r && Math.abs((g.y >> 3) - (p.y >> 3)) <= r).count();
        assertTrue(inRange > 0);
        assertEquals(inRange, shown(p, left).size());
    }

    @Test
    void a_view_under_the_lists_sends_what_one_of_no_limits_is_sent() throws Exception {
        List<List<byte[]>> takes = new ArrayList<>();
        for (ClientProfile profile : new ClientProfile[] {null, unlimited()}) {
            GameWorld world = world(true);
            ViewUpdater view = view(world);
            Player p = viewer(world, BANK_X, BANK_Y, profile);
            List<byte[]> out = new ArrayList<>();
            out.add(tick(world, view, p));
            List<GroundItem> items = pile(world, BANK_X, BANK_Y, 380);
            out.add(tick(world, view, p));
            int before = p.view.items.count();
            assertTrue(before >= items.size() && before <= 393, before + " items in view");
            int gone = 0;
            for (int i = 0; i < items.size(); i += 7, gone++) {
                world.unregisterItem(items.get(i));
            }
            for (int k = 0; k < 6; k++) {
                world.sceneryChanges.register(new SceneryLoc(FIRE, BANK_X + 3 + k, BANK_Y + 9, 0, 0));
                out.add(tick(world, view, p));
            }
            assertEquals(before - gone, p.view.items.count());
            takes.add(out);
        }
        assertEquals(takes.get(0).size(), takes.get(1).size());
        for (int i = 0; i < takes.get(0).size(); i++) {
            assertArrayEquals(takes.get(1).get(i), takes.get(0).get(i), "tick " + i);
        }
    }

    @Test
    void past_the_scenery_list_the_fires_go_first() throws Exception {
        GameWorld world = world(true);
        ViewUpdater view = view(world);
        Player p = viewer(world, BANK_X, BANK_Y, null);
        tick(world, view, p);
        int map = p.view.objects.count();
        int cx = BANK_X >> 3;
        int cy = BANK_Y >> 3;
        List<int[]> tiles = new ArrayList<>();
        for (int x = (cx - 2) * 8; x < (cx + 3) * 8; x++) {
            for (int y = (cy - 2) * 8; y < (cy + 3) * 8; y++) {
                if (world.sceneryChanges.sceneryAt(x, y) == null) {
                    tiles.add(new int[] {x, y});
                }
            }
        }
        tiles.sort(Comparator.comparingInt(t -> distance(p, t[0], t[1])));
        assertTrue(map + tiles.size() > 1500 + 20, map + " scenery and " + tiles.size() + " free tiles");
        List<WorldObject> fires = new ArrayList<>();
        for (int i = tiles.size() - 1; i >= 0; i--) {
            WorldObject o = world.sceneryChanges.register(new SceneryLoc(FIRE, tiles.get(i)[0], tiles.get(i)[1], 0, 0));
            assertTrue(o.temporary);
            fires.add(o);
        }
        tick(world, view, p);
        assertEquals(1500, p.view.objects.count());
        List<WorldObject> shown = fires.stream().filter(o -> p.view.objects.contains(o)).toList();
        assertEquals(1500 - map, shown.size(), "every map scenery is kept");
        int farthest = shown.stream().mapToInt(o -> distance(p, o.x(), o.y())).max().orElseThrow();
        int nearest = fires.stream().filter(o -> !p.view.objects.contains(o)).mapToInt(o -> distance(p, o.x(), o.y())).min()
                .orElseThrow();
        assertTrue(farthest <= nearest, "a fire shown " + farthest + " tiles off, one held " + nearest);
        // Fires going out free room for those held back.
        for (WorldObject o : shown.subList(0, 30)) {
            world.sceneryChanges.unregister(o);
        }
        tick(world, view, p);
        assertEquals(1500, p.view.objects.count());
    }
}
