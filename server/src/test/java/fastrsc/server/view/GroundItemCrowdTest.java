package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Player;
import java.lang.management.ManagementFactory;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import javax.management.ObjectName;
import org.junit.jupiter.api.Test;

/**
 * A crowd at a pile of drops, as spinners dropping their bow strings at a wheel leave one: each drop hidden from the
 * others for 64 s of game time and gone after its 300 ticks (GroundItem.java:147-166, DropObject.java:86), every player
 * there walking the whole pile each tick upstream (GameStateUpdater.java:1124-1171). The passes add and remove what the
 * full pass would, each tick, and a take finds the item upstream's walk of the regions finds; a viewer's share of the
 * pile costs a few bytes an item and goes back when it leaves; and a viewer standing in place tests the items placed or
 * turned visible since its last pass, not the pile. Runs only with {@code -Dfastrsc.dataRoot}.
 */
class GroundItemCrowdTest {

    private static final int FLAX = 675;
    private static final int BOW_STRING = 676;
    private static final int PILE_X = 693;
    private static final int PILE_Y = 525;

    private static Player viewer(GameWorld world, int i) {
        Player p = TestWorld.player(world, "crowd" + i, i, 690 + i % 6, 521 + (i / 6) % 6);
        // A client's limits: with none, an item over the limit 0 is invisible to it (GroundItem.java:156-157).
        p.profile = fastrsc.server.protocol.ClientProfile.of(10010,
                new fastrsc.server.protocol.ClientProfile.LoginLimits(1289, 793, 1188, 213, 228, 40, false), false);
        return p;
    }

    private static void tick(GameWorld world, ViewUpdater view, List<Player> crowd) {
        view.startUpdates();
        for (Player p : crowd) {
            view.sendUpdatePackets(p);
            p.out.giveBack.accept(p.out.lend());
        }
        world.skipTicks(1);
    }

    /**
     * Drops by the crowd, by a player out of it and by nobody, on the pile and beside it; taken at random or gone after
     * 300 ticks; some of the crowd stepping over a cell's edge and back, one now and then walking off out of offset range
     * and back. Each pass checks its removals against the walk of the set and its additions against the full pass.
     */
    @Test
    void the_passes_at_a_pile_send_what_the_full_passes_send() throws Exception {
        GameWorld world = TestWorld.of("rsccoleslaw.conf");
        List<Player> crowd = new ArrayList<>();
        for (int i = 0; i < 20; i++) {
            crowd.add(viewer(world, i));
        }
        Player stranger = viewer(world, 99);
        world.regions.remove(stranger);
        ViewUpdater view = new ViewUpdater(world);
        view.checkPacked(true);
        Random r = new Random(5);
        ArrayDeque<GroundItem> live = new ArrayDeque<>();
        List<GroundItem> all = new ArrayList<>();
        long added = 0;
        for (int t = 0; t < 450; t++) {
            for (int j = r.nextInt(12); j > 0; j--) {
                int who = r.nextInt(25);
                Player owner = who < 20 ? crowd.get(who) : who < 23 ? stranger : null;
                GroundItem g = world.placeItem(r.nextInt(6) == 0 ? FLAX : BOW_STRING, 1, false, owner,
                        PILE_X + (r.nextInt(8) == 0 ? 1 : 0), PILE_Y);
                live.add(g);
                all.add(g);
            }
            while (!live.isEmpty() && live.peek().spawnedTime <= world.gameTime() - 300L * world.gameTick) {
                world.unregisterItem(live.poll());
            }
            if (!live.isEmpty() && r.nextInt(3) == 0) {
                GroundItem taken = all.get(all.size() - 1 - r.nextInt(Math.min(all.size(), 400)));
                world.unregisterItem(taken);
            }
            for (int m = r.nextInt(3); m > 0; m--) {
                Player p = crowd.get(r.nextInt(crowd.size()));
                p.x = p.x == 695 ? 696 : p.x == 696 ? 695 : p.x;
                world.regions.moved(p);
            }
            if (t % 90 == 45) {
                Player p = crowd.get(r.nextInt(crowd.size()));
                p.y += 944;
                world.regions.moved(p);
                tick(world, view, crowd);
                p.y -= 944;
                world.regions.moved(p);
            }
            tick(world, view, crowd);
            for (Player p : crowd) {
                added += p.view.items.count();
            }
            Player looking = crowd.get(r.nextInt(crowd.size()));
            for (int x = PILE_X - 1; x <= PILE_X + 1; x++) {
                for (int id : new int[] {FLAX, BOW_STRING}) {
                    assertSame(regionWalk(world, looking, id, x, PILE_Y), ViewUpdater.visibleGroundItem(world, looking, looking, id, x, PILE_Y),
                            looking.username + " looking for " + id + " at " + x);
                }
            }
        }
        assertTrue(added > 0);
        view.startUpdates();
        for (Player p : crowd) {
            view.sendUpdatePackets(p);
        }
        for (Player p : crowd) {
            int shown = 0;
            for (GroundItem g : live) {
                shown += !g.removed && !ViewUpdater.itemInvisibleTo(world, g, p) ? 1 : 0;
            }
            assertEquals(shown, p.view.items.count(), p.username + " sees every item there visible to it");
        }
    }

    /**
     * 20,000 items nobody owns on one tile, seen by 50 players: the view's sets hold them in under 16 bytes an item a
     * viewer, and once the viewers leave for upstairs and the passes have run a while, the sets and the outboxes hold
     * well under a byte an item a viewer.
     */
    @Test
    void a_viewers_share_of_a_pile_costs_a_few_bytes_an_item_and_goes_back_when_it_leaves() throws Exception {
        int items = 20_000;
        GameWorld world = TestWorld.of("rsccoleslaw.conf");
        List<Player> crowd = new ArrayList<>();
        for (int i = 0; i < 50; i++) {
            crowd.add(viewer(world, i));
        }
        ViewUpdater view = new ViewUpdater(world);
        tick(world, view, crowd);
        for (int i = 0; i < items; i++) {
            world.placeItem(BOW_STRING, 1, false, null, PILE_X, PILE_Y);
        }
        long placed = liveBytes();
        tick(world, view, crowd);
        for (Player p : crowd) {
            assertEquals(items, p.view.items.count());
        }
        for (int t = 0; t < 400; t++) {
            tick(world, view, crowd);
        }
        double seen = (double) (liveBytes() - placed) / items / crowd.size();
        System.out.printf("seen: %.2f bytes an item a viewer%n", seen);
        assertTrue(seen < 16, "the views hold " + seen + " bytes an item a viewer");
        for (Player p : crowd) {
            p.y += 944;
            world.regions.moved(p);
        }
        for (int t = 0; t < 400; t++) {
            tick(world, view, crowd);
        }
        for (Player p : crowd) {
            assertEquals(0, p.view.items.count());
        }
        double left = (double) (liveBytes() - placed) / items / crowd.size();
        System.out.printf("left: %.2f bytes an item a viewer%n", left);
        assertTrue(left < 0.5, "the views hold " + left + " bytes an item a viewer after leaving");
    }

    /**
     * 150 players standing at a pile that the crowd keeps at about 21,000 drops, 71 a tick: past the first minutes, a pass
     * tests about the 71 items placed since the last and the 71 another dropped 64 s before, not the 10,000 or so younger
     * than 64 s that a viewer cannot see yet.
     */
    @Test
    void a_viewer_standing_at_a_pile_tests_the_items_placed_or_turned_visible_since_its_last_pass() throws Exception {
        GameWorld world = TestWorld.of("rsccoleslaw.conf");
        List<Player> crowd = new ArrayList<>();
        for (int i = 0; i < 150; i++) {
            crowd.add(viewer(world, i));
        }
        ViewUpdater view = new ViewUpdater(world);
        ArrayDeque<GroundItem> live = new ArrayDeque<>();
        int seq = 0;
        long tested = 0;
        int counted = 0;
        for (int t = 0; t < 600; t++) {
            for (int j = 0; j < 71; j++) {
                live.add(world.placeItem(BOW_STRING, 1, false, crowd.get(seq++ % crowd.size()), PILE_X, PILE_Y));
            }
            while (live.peek().spawnedTime <= world.gameTime() - 300L * world.gameTick) {
                world.unregisterItem(live.poll());
            }
            view.itemsTested();
            tick(world, view, crowd);
            long n = view.itemsTested();
            if (t >= 300) {
                tested += n;
                counted++;
            }
        }
        assertTrue(live.size() > 20_000, live.size() + " on the pile");
        double perPass = (double) tested / counted / crowd.size();
        System.out.printf("a pass tests %.1f items, the pile %d%n", perPass, live.size());
        assertTrue(perPass < 200, "a pass tests " + perPass + " items");
    }

    /**
     * {@code ViewArea.getVisibleGroundItem} as upstream walks it (ViewArea.java:76-83, RegionManager.java:102-112): the
     * viewer's visible regions in their order, each region's items in theirs.
     */
    private static GroundItem regionWalk(GameWorld world, Player viewer, int id, int x, int y) {
        int viewDistance = world.config.client().viewDistance();
        int dx = (x >> 3) - (viewer.x >> 3);
        int dy = (y >> 3) - (viewer.y >> 3);
        if (Math.abs(dx) > viewDistance || Math.abs(dy) > viewDistance) {
            return null;
        }
        for (int region : ViewUpdater.visibleRegions(viewDistance, viewer.x, viewer.y)) {
            for (GroundItem g : world.regions.items(region)) {
                if (g.x == x && g.y == y && g.id == id && !ViewUpdater.itemInvisibleTo(world, g, viewer)) {
                    return g;
                }
            }
        }
        return null;
    }

    /** The live heap after a full collection: the class histogram's total. */
    private static long liveBytes() throws Exception {
        String h = (String) ManagementFactory.getPlatformMBeanServer().invoke(new ObjectName("com.sun.management:type=DiagnosticCommand"),
                "gcClassHistogram", new Object[] {new String[0]}, new String[] {String[].class.getName()});
        String[] lines = h.strip().split("\n");
        String[] total = lines[lines.length - 1].trim().split("\\s+");
        assertEquals("Total", total[0]);
        return Long.parseLong(total[2]);
    }
}
