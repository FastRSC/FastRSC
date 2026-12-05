package fastrsc.server.model;

import static org.junit.jupiter.api.Assertions.assertSame;

import fastrsc.world.defs.NpcDef;
import fastrsc.world.spawn.NpcLoc;
import java.util.ArrayList;
import java.util.List;
import java.util.Random;
import org.junit.jupiter.api.Test;

/**
 * The NPC and player lookups by tile, through the counts, against the walk of the region's mobs in last-move order; and
 * the log of object removals; and the ground items' cells beside their lists.
 */
class RegionsTest {

    /** Every removal is logged in order, the last {@code REMOVALS_KEPT} of them kept, and none outside them read. */
    @Test
    void the_removals_log_keeps_the_last_ones_in_order() {
        Regions regions = new Regions();
        SceneryChanges.Hook hook = SceneryHooksTest.hook();
        List<WorldObject> removed = new ArrayList<>();
        Random r = new Random(3);
        for (int i = 0; i < Regions.REMOVALS_KEPT * 3 + 17; i++) {
            WorldObject o = new WorldObject(new fastrsc.world.spawn.SceneryLoc(1, r.nextInt(900), r.nextInt(3000), 0, r.nextInt(2)));
            regions.add(o, hook);
            regions.remove(o, hook);
            removed.add(o);
            org.junit.jupiter.api.Assertions.assertEquals(removed.size(), regions.objectRemovals());
            long first = Math.max(0, removed.size() - Regions.REMOVALS_KEPT);
            for (long n = Math.max(first, removed.size() - 40); n < removed.size(); n++) {
                assertSame(removed.get((int) n), regions.removedObject(n));
            }
            if (first > 0) {
                long gone = first - 1;
                org.junit.jupiter.api.Assertions.assertThrows(IllegalArgumentException.class, () -> regions.removedObject(gone));
            }
            org.junit.jupiter.api.Assertions.assertThrows(IllegalArgumentException.class, () -> regions.removedObject(removed.size()));
        }
        for (long n = removed.size() - Regions.REMOVALS_KEPT; n < removed.size(); n++) {
            assertSame(removed.get((int) n), regions.removedObject(n));
        }
    }

    private static final NpcDef DEF = new NpcDef("n", "", false, 1, true, false, 0, 0, 0, "", "", 1, 1, 0, 1, 0, 0, List.of(), 1, 1,
            0, 0, 0, 0, 0, 0);

    /** The region's walk as it was before the counts. */
    private static Npc walk(Regions regions, Npc[] all, int x, int y, java.util.function.Predicate<Npc> seen) {
        int r = Regions.regionOf(x, y);
        for (Npc n = regions.firstNpc(r); n != null; n = regions.next(n)) {
            if (n.x == x && n.y == y && seen.test(n)) {
                return n;
            }
        }
        return null;
    }

    /**
     * NPCs crowd a few tiles across a region's edge: they step, teleport, are removed and come back, all through
     * {@code moved} and {@code remove} as the engine moves them; every tile's first NPC, plain and filtered, agrees.
     */
    @Test
    void the_first_npc_on_a_tile_is_the_walks() {
        Random r = new Random(9);
        Regions regions = new Regions();
        Npc[] all = new Npc[80];
        for (int i = 0; i < all.length; i++) {
            all[i] = new Npc(i, new NpcLoc(0, 94 + r.nextInt(6), 94 + r.nextInt(6), 0, 0, 0, 0), DEF, new int[18]);
            regions.moved(all[i]);
        }
        List<int[]> tiles = new ArrayList<>();
        for (int x = 92; x < 102; x++) {
            for (int y = 92; y < 102; y++) {
                tiles.add(new int[] {x, y});
            }
        }
        for (int step = 0; step < 50_000; step++) {
            Npc n = all[r.nextInt(all.length)];
            switch (r.nextInt(5)) {
                case 0 -> {
                    n.removed = true;
                    regions.remove(n);
                }
                case 1 -> {
                    n.removed = false;
                    n.x = 94 + r.nextInt(6);
                    n.y = 94 + r.nextInt(6);
                    regions.moved(n);
                }
                default -> {
                    if (!n.removed) {
                        n.x += r.nextInt(3) - 1;
                        n.y += r.nextInt(3) - 1;
                        regions.moved(n);
                    }
                }
            }
            int[] t = tiles.get(r.nextInt(tiles.size()));
            assertSame(walk(regions, all, t[0], t[1], m -> true), regions.npcAt(t[0], t[1]), "step " + step);
            assertSame(walk(regions, all, t[0], t[1], m -> m.index % 2 == 0), regions.npcAt(t[0], t[1], m -> m.index % 2 == 0),
                    "step " + step);
        }
        for (int[] t : tiles) {
            assertSame(walk(regions, all, t[0], t[1], m -> true), regions.npcAt(t[0], t[1]));
        }
    }

    /** The region's player walk as it was before the counts. */
    private static fastrsc.server.model.player.Player walkPlayers(
            Regions regions, int x, int y, java.util.function.Predicate<fastrsc.server.model.player.Player> seen) {
        for (fastrsc.server.model.player.Player p = regions.firstPlayer(Regions.regionOf(x, y)); p != null; p = p.regionNext) {
            if (p.x == x && p.y == y && seen.test(p)) {
                return p;
            }
        }
        return null;
    }

    /**
     * Players crowd a few tiles across a region's edge: they step, teleport, log out and come back, all through
     * {@code moved} and {@code remove} as the engine moves them; every tile's first player, plain and filtered, agrees.
     */
    @Test
    void the_first_player_on_a_tile_is_the_walks() {
        Random r = new Random(11);
        Regions regions = new Regions();
        fastrsc.server.model.player.Player[] all = new fastrsc.server.model.player.Player[80];
        boolean[] out = new boolean[all.length];
        for (int i = 0; i < all.length; i++) {
            all[i] = new fastrsc.server.model.player.Player("p" + i, i + 1, 18, 14);
            all[i].x = 94 + r.nextInt(6);
            all[i].y = 94 + r.nextInt(6);
            regions.moved(all[i]);
        }
        List<int[]> tiles = new ArrayList<>();
        for (int x = 92; x < 102; x++) {
            for (int y = 92; y < 102; y++) {
                tiles.add(new int[] {x, y});
            }
        }
        java.util.function.Predicate<fastrsc.server.model.player.Player> even = q -> q.usernameHash % 2 == 0;
        for (int step = 0; step < 50_000; step++) {
            int i = r.nextInt(all.length);
            fastrsc.server.model.player.Player p = all[i];
            switch (r.nextInt(5)) {
                case 0 -> {
                    out[i] = true;
                    regions.remove(p);
                }
                case 1 -> {
                    out[i] = false;
                    p.x = 94 + r.nextInt(6);
                    p.y = 94 + r.nextInt(6);
                    regions.moved(p);
                }
                default -> {
                    if (!out[i]) {
                        p.x += r.nextInt(3) - 1;
                        p.y += r.nextInt(3) - 1;
                        regions.moved(p);
                    }
                }
            }
            int[] t = tiles.get(r.nextInt(tiles.size()));
            assertSame(walkPlayers(regions, t[0], t[1], q -> true), regions.playerAt(t[0], t[1]), "step " + step);
            assertSame(walkPlayers(regions, t[0], t[1], even), regions.playerAt(t[0], t[1], even), "step " + step);
        }
        for (int[] t : tiles) {
            assertSame(walkPlayers(regions, t[0], t[1], q -> true), regions.playerAt(t[0], t[1]));
        }
    }

    /** A tile lookup reads only the players on its tile, however many stand around it in its region. */
    @Test
    void a_lookup_reads_only_its_tiles_players() {
        Regions regions = new Regions();
        for (int i = 0; i < 2000; i++) {
            fastrsc.server.model.player.Player p = new fastrsc.server.model.player.Player("p" + i, i + 1, 18, 14);
            p.x = 100 + i % 40;
            p.y = 100;
            regions.moved(p);
        }
        long before = regions.playersRead;
        for (int i = 0; i < 10_000; i++) {
            org.junit.jupiter.api.Assertions.assertNull(regions.playerAt(100 + i % 40, 101 + i % 7));
        }
        org.junit.jupiter.api.Assertions.assertEquals(before, regions.playersRead, "an empty tile reads no one");
        assertSame(walkPlayers(regions, 105, 100, q -> true), regions.playerAt(105, 100));
        org.junit.jupiter.api.Assertions.assertEquals(before + 1, regions.playersRead, "the tile's first player matches");
        fastrsc.server.model.player.Player last = walkPlayers(regions, 105, 100, q -> q.usernameHash > 1960);
        assertSame(last, regions.playerAt(105, 100, q -> q.usernameHash > 1960));
        org.junit.jupiter.api.Assertions.assertEquals(before + 1 + 50, regions.playersRead, "the tile's 50 players, no more");
    }

    /**
     * Each region's item cells and times follow its list through placings and removals, in its order, each its item's; each
     * logged removal keeps its item's cell and identity hash.
     */
    @Test
    void a_regions_item_cells_are_its_items_cells_in_order() {
        Regions regions = new Regions();
        Random r = new Random(5);
        List<GroundItem> placed = new ArrayList<>();
        for (int step = 0; step < 20_000; step++) {
            if (placed.isEmpty() || r.nextInt(3) > 0) {
                GroundItem g = new GroundItem(10, 1, false, 0, step, 100 + r.nextInt(150), 500 + r.nextInt(150), null);
                regions.add(g);
                placed.add(g);
            } else {
                GroundItem gone = placed.remove(r.nextInt(placed.size()));
                regions.remove(gone);
                long n = regions.itemRemovals() - 1;
                org.junit.jupiter.api.Assertions.assertSame(gone, regions.removedItem(n));
                org.junit.jupiter.api.Assertions.assertEquals(Regions.itemCell(gone.x, gone.y), regions.removedItemCell(n));
                org.junit.jupiter.api.Assertions.assertEquals(System.identityHashCode(gone), regions.removedItemId(n));
            }
            if (step % 97 == 0) {
                for (int region = 0; region < fastrsc.world.map.WorldArea.REGIONS; region++) {
                    List<GroundItem> in = regions.items(region);
                    long[] cells = regions.itemCells(region);
                    long[] times = regions.itemTimes(region);
                    for (int k = 0; k < in.size(); k++) {
                        org.junit.jupiter.api.Assertions.assertEquals(Regions.itemCell(in.get(k).x, in.get(k).y), cells[k],
                                "region " + region + ", item " + k + " at step " + step);
                        org.junit.jupiter.api.Assertions.assertEquals(in.get(k).spawnedTime, times[k],
                                "region " + region + ", item " + k + "'s time at step " + step);
                    }
                }
            }
        }
        for (int[] t : new int[][] {{0, 0}, {7, 8}, {1000, 3800}, {-1, -9}, {Integer.MAX_VALUE, Integer.MIN_VALUE}}) {
            long c = Regions.itemCell(t[0], t[1]);
            org.junit.jupiter.api.Assertions.assertEquals(t[0] >> 3, (int) (c >> 32), "x of " + t[0] + "," + t[1]);
            org.junit.jupiter.api.Assertions.assertEquals(t[1] >> 3, (int) c, "y of " + t[0] + "," + t[1]);
        }
    }
}
