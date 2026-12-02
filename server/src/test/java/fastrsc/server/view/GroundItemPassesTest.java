package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.player.Player;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;

/**
 * A viewer standing in its cell while ground items about it are placed, removed and age: the removals the pass takes
 * from the world's log, and those it walks the view's set for once the log no longer holds them all, go out in the set's
 * order, as the walk of upstream's {@code LinkedHashSet} sends them (GameStateUpdater.java:1130-1152); the items another
 * player dropped come into view as their owner's time runs out (GroundItem.java:147-166), each pass testing only the
 * items young enough, in the regions' order (GameStateUpdater.java:1154-1166); and a new client profile's item ids decide
 * again what is shown (GroundItem.java:156-157). The view checks each pass from the log against the walk, and each pass
 * short of a full one against the full one (its test capability). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class GroundItemPassesTest {

    private static final int ITEMS = 99;
    private static final int COINS = 10;
    private static final int BONES = 20;

    @Test
    void removals_from_the_log_and_items_coming_of_age_go_out_as_the_full_passes_send_them() throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        GameWorld world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 0, config.game().gameTick());
        world.populate();
        SkillTable skills = SkillTable.of(config);
        Player viewer = new Player("viewer", 1, skills.count(), 0);
        viewer.index = 0;
        // Lumbridge's field east of the castle, its tiles all in one region.
        viewer.x = 130;
        viewer.y = 650;
        viewer.loggedIn = true;
        // A client's limits: with none, an item over the limit 0 is invisible to it (GroundItem.java:156-157).
        viewer.profile = fastrsc.server.protocol.ClientProfile.of(10010,
                new fastrsc.server.protocol.ClientProfile.LoginLimits(1289, 793, 1188, 213, 228, 40, false), false);
        System.arraycopy(skills.minLevels(), 0, viewer.maxLevel, 0, viewer.maxLevel.length);
        world.regions.moved(viewer);
        Player dropper = new Player("dropper", 2, skills.count(), 0);
        ViewUpdater view = new ViewUpdater(world);
        view.checkPacked(true);
        // The ticks until another's drop shows: invisible while now - spawned <= 64 s (ViewUpdater.itemVisibleFrom).
        long hidden = world.scaledGameMs(64000) / config.game().gameTick() + 1;

        update(view, viewer);
        List<GroundItem> a = new ArrayList<>();
        for (int i = 0; i < 6; i++) {
            a.add(world.placeItem(COINS, 1, false, null, 131 + i, 651));
        }
        assertEquals(entries("+", viewer, a), update(view, viewer), "nobody's, at once");

        // From the log: two removed out of the set's order, and one far off.
        GroundItem far = world.placeItem(COINS, 1, false, null, 300, 300);
        world.unregisterItem(a.get(4));
        world.unregisterItem(a.get(1));
        world.unregisterItem(far);
        assertEquals(entries("-", viewer, List.of(a.get(1), a.get(4))), update(view, viewer));
        assertEquals(List.of(), update(view, viewer), "settled");

        // Another's drops at two times, long after the first items, and nobody's placed as the first drops' time runs out.
        world.skipTicks(2 * hidden);
        List<GroundItem> b = new ArrayList<>();
        for (int i = 0; i < 3; i++) {
            b.add(world.placeItem(BONES, 1, false, dropper, 131 + i, 652));
        }
        assertEquals(List.of(), update(view, viewer), "another's, hidden");
        world.skipTicks(5);
        for (int i = 3; i < 6; i++) {
            b.add(world.placeItem(BONES, 1, false, dropper, 131 + i, 653));
        }
        assertEquals(List.of(), update(view, viewer));
        world.skipTicks(hidden - 5);
        GroundItem c = world.placeItem(COINS, 1, false, null, 137, 651);
        List<GroundItem> first = new ArrayList<>(b.subList(0, 3));
        first.add(c);
        assertEquals(entries("+", viewer, first), update(view, viewer), "the first drops' time run out, and one placed now");
        world.unregisterItem(b.get(4));
        world.skipTicks(5);
        assertEquals(entries("+", viewer, List.of(b.get(3), b.get(5))), update(view, viewer), "the second drops', one taken first");

        // The log overrun: the pass walks the set.
        world.unregisterItem(a.get(5));
        world.unregisterItem(a.get(0));
        world.unregisterItem(b.get(5));
        for (int i = 0; i < fastrsc.server.model.Regions.REMOVALS_KEPT; i++) {
            world.unregisterItem(world.placeItem(COINS, 1, false, null, 300, 300));
        }
        assertEquals(entries("-", viewer, List.of(a.get(0), a.get(5), b.get(5))), update(view, viewer));
        List<GroundItem> left = List.of(a.get(2), a.get(3), b.get(0), b.get(1), b.get(2), c, b.get(3));
        List<GroundItem> known = new ArrayList<>();
        viewer.view.items.forEach(known::add);
        known.retainAll(new ArrayList<>(left));
        assertEquals(left, known, "the rest, in the order added; the world's own spawns about aside");

        // ::setversion's new profile: another's bones past its item ids go, nobody's coins stay, and come back with the ids.
        var limits = viewer.profile;
        viewer.profile = fastrsc.server.protocol.ClientProfile.of(10010,
                new fastrsc.server.protocol.ClientProfile.LoginLimits(15, 793, 1188, 213, 228, 40, false), false);
        List<GroundItem> bones = List.of(b.get(0), b.get(1), b.get(2), b.get(3));
        assertEquals(entries("-", viewer, bones), update(view, viewer), "past the new profile's ids");
        viewer.profile = limits;
        assertEquals(entries("+", viewer, bones), update(view, viewer), "within the ids again");
    }

    /**
     * A viewer walking from cell to cell within one region, and now and then out of it and back, while nobody's and
     * another's items are placed about it, taken and come of age: after each pass the view knows exactly the items of its
     * visible regions in grid range of its cell, not removed and visible to it, and each item's test of the pass has
     * matched the set's own answer (the view's test capability).
     */
    @Test
    void a_viewer_moving_cell_within_its_regions_knows_what_the_full_pass_shows() throws Exception {
        moving(4, 48, 300, 0, 2, (viewer, r) -> {
            if (r.nextInt(25) == 0) {
                viewer.x = 160 + r.nextInt(20);
                viewer.y = 700 + r.nextInt(20);
            } else {
                // Offsets 17 to 31 in region (2, 13): the view distance's 16 tiles from every edge, one region in view.
                viewer.x = 96 + 17 + r.nextInt(15);
                viewer.y = 624 + 17 + r.nextInt(15);
            }
        });
    }

    /**
     * The same, for a viewer walking a tile at a time over four regions' corner, so that its visible regions change
     * while some stay: the passes that keep a region take what the last pass knew of it, the others test its items anew.
     */
    @Test
    void a_viewer_walking_across_region_edges_knows_what_the_full_pass_shows() throws Exception {
        moving(5, 96, 60, 20, 2, (viewer, r) -> {
            // About the corner of regions (2, 13) to (3, 14), at (144, 672).
            viewer.x = Math.clamp(viewer.x + r.nextInt(3) - 1, 112, 176);
            viewer.y = Math.clamp(viewer.y + r.nextInt(3) - 1, 640, 704);
        });
    }

    /**
     * At a view distance of 3, whose grid range reaches past the visible regions: stepping between offsets 24 and 25 of a
     * region, inside one cell, swaps which neighbour is listed while an item it knew lies in the other. No pass may add an
     * item the view already knows (the passes' check throws).
     */
    @Test
    void at_view_distance_3_a_viewer_swapping_neighbour_regions_in_one_cell_knows_what_the_full_pass_shows() throws Exception {
        moving(6, 96, 0, 20, 3, (viewer, r) -> {
            // Offsets 24 and 25 of region (2, 13) on each axis, now and then a tile further either way.
            viewer.x = 96 + 24 + r.nextInt(2) + (r.nextInt(8) == 0 ? r.nextInt(3) - 1 : 0);
            viewer.y = 624 + 24 + r.nextInt(2) + (r.nextInt(8) == 0 ? r.nextInt(3) - 1 : 0);
        });
    }

    /**
     * 600 steps of the viewer, each moved by {@code move} from its last place, items placed about it, in the {@code span}
     * tiles square from (96, 624), taken and aged; at least {@code cellMoves} steps change its cell and {@code regionShifts}
     * change its visible regions while keeping one.
     */
    private static void moving(long seed, int span, int cellMoves, int regionShifts, int viewDistance,
            java.util.function.BiConsumer<Player, java.util.Random> move) throws Exception {
        String root = System.getProperty("fastrsc.dataRoot");
        assumeTrue(root != null && Files.isDirectory(Path.of(root)), "needs -Dfastrsc.dataRoot");
        Path dataRoot = Path.of(root);
        String conf = "uranium.conf";
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)).override(java.util.Map.of("view_distance", Integer.toString(viewDistance))),
                dataRoot, conf);
        GameWorld world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 0, config.game().gameTick());
        world.populate();
        SkillTable skills = SkillTable.of(config);
        Player viewer = new Player("viewer", 1, skills.count(), 0);
        viewer.index = 0;
        viewer.x = 120;
        viewer.y = 648;
        viewer.loggedIn = true;
        viewer.profile = fastrsc.server.protocol.ClientProfile.of(10010,
                new fastrsc.server.protocol.ClientProfile.LoginLimits(1289, 793, 1188, 213, 228, 40, false), false);
        System.arraycopy(skills.minLevels(), 0, viewer.maxLevel, 0, viewer.maxLevel.length);
        world.regions.moved(viewer);
        Player dropper = new Player("dropper", 2, skills.count(), 0);
        ViewUpdater view = new ViewUpdater(world);
        view.checkPacked(true);
        java.util.Random r = new java.util.Random(seed);
        List<GroundItem> placed = new ArrayList<>();
        int moves = 0;
        int shifts = 0;
        int vd = config.client().viewDistance();
        for (int step = 0; step < 600; step++) {
            int cell = (viewer.x >> 3) << 16 | (viewer.y >> 3);
            List<Integer> was = java.util.Arrays.stream(ViewUpdater.visibleRegions(vd, viewer.x, viewer.y)).boxed().toList();
            move.accept(viewer, r);
            world.regions.moved(viewer);
            if (((viewer.x >> 3) << 16 | (viewer.y >> 3)) != cell) {
                moves++;
            }
            List<Integer> now = java.util.Arrays.stream(ViewUpdater.visibleRegions(vd, viewer.x, viewer.y)).boxed().toList();
            if (!now.equals(was) && now.stream().anyMatch(was::contains)) {
                shifts++;
            }
            for (int i = r.nextInt(4); i > 0; i--) {
                Player owner = r.nextInt(3) == 0 ? null : r.nextBoolean() ? viewer : dropper;
                placed.add(world.placeItem(r.nextBoolean() ? COINS : BONES, 1, false, owner, 96 + r.nextInt(span), 624 + r.nextInt(span)));
            }
            if (!placed.isEmpty() && r.nextInt(3) == 0) {
                GroundItem g = placed.remove(r.nextInt(placed.size()));
                world.unregisterItem(g);
            }
            if (r.nextInt(4) == 0) {
                world.skipTicks(1 + r.nextInt(40));
            }
            update(view, viewer);
            if (viewDistance > 2) {
                // Past 2 the grid range reaches regions the pass does not list, whose items it keeps until out of the grid:
                // the passes' own check (checkPacked) is the test.
                continue;
            }
            java.util.Set<GroundItem> want = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
            for (int reg : ViewUpdater.visibleRegions(config.client().viewDistance(), viewer.x, viewer.y)) {
                for (GroundItem g : world.regions.items(reg)) {
                    int dx = (g.x >> 3) - (viewer.x >> 3);
                    int dy = (g.y >> 3) - (viewer.y >> 3);
                    if (dx >= -vd && dx <= vd && dy >= -vd && dy <= vd && !g.removed && !ViewUpdater.itemInvisibleTo(world, g, viewer)) {
                        want.add(g);
                    }
                }
            }
            java.util.Set<GroundItem> known = java.util.Collections.newSetFromMap(new java.util.IdentityHashMap<>());
            viewer.view.items.forEach(known::add);
            assertEquals(want, known, "step " + step + " at " + viewer.x + "," + viewer.y);
        }
        org.junit.jupiter.api.Assertions.assertTrue(moves > cellMoves, "cells moved: " + moves);
        org.junit.jupiter.api.Assertions.assertTrue(shifts >= regionShifts, "regions shifted: " + shifts);
    }

    /** {@code items}' entries, added ("+") or removed ("-"), in their order: the sign, the id, the offsets. */
    private static List<String> entries(String sign, Player viewer, List<GroundItem> items) {
        List<String> out = new ArrayList<>();
        for (GroundItem g : items) {
            out.add(sign + " " + g.id + " " + (g.x - viewer.x) + " " + (g.y - viewer.y));
        }
        return out;
    }

    /** One view update's ground item entries, as {@link #entries} writes them; "255" and the offsets for one out of range. */
    private static List<String> update(ViewUpdater view, Player viewer) {
        view.startUpdates();
        view.sendUpdatePackets(viewer);
        byte[] out = viewer.out.take();
        List<String> entries = new ArrayList<>();
        for (int at = 0; at < out.length; ) {
            int length = (out[at] & 0xFF) << 8 | out[at + 1] & 0xFF;
            if ((out[at + 2] & 0xFF) == ITEMS) {
                for (int e = at + 3; e < at + length; ) {
                    if ((out[e] & 0xFF) == 255) {
                        entries.add("255 " + out[e + 1] + " " + out[e + 2]);
                        e += 3;
                    } else {
                        int id = (out[e] & 0xFF) << 8 | out[e + 1] & 0xFF;
                        entries.add((id >= 32768 ? "- " + (id - 32768) : "+ " + id) + " " + out[e + 2] + " " + out[e + 3]);
                        e += 4;
                    }
                }
            }
            at += length;
        }
        return entries;
    }
}
