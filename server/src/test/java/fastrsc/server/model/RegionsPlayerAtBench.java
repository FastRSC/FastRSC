package fastrsc.server.model;

import fastrsc.server.model.player.Player;
import java.util.Random;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * What an NPC's blocking test pays to ask for a player on a tile, in a region holding a crowd: the per-tile counts
 * against the walk of the region's players that preceded them. Prints nanoseconds a lookup.
 */
@Tag("soak")
class RegionsPlayerAtBench {

    private static Player walk(Regions regions, int x, int y) {
        for (Player p = regions.firstPlayer(Regions.regionOf(x, y)); p != null; p = p.regionNext) {
            if (p.x == x && p.y == y) {
                return p;
            }
        }
        return null;
    }

    @Test
    void lookups_among_a_crowd() {
        for (int crowd : new int[] {50, 500, 2000}) {
            Regions regions = new Regions();
            Random r = new Random(5);
            for (int i = 0; i < crowd; i++) {
                Player p = new Player("p" + i, i + 1, 18, 14);
                p.x = 96 + r.nextInt(48);
                p.y = 96 + r.nextInt(48);
                regions.moved(p);
            }
            int[] xs = new int[4096];
            int[] ys = new int[4096];
            for (int i = 0; i < xs.length; i++) {
                xs[i] = 96 + r.nextInt(48);
                ys[i] = 96 + r.nextInt(48);
            }
            long sink = 0;
            for (int round = 0; round < 3; round++) {
                long t0 = System.nanoTime();
                for (int k = 0; k < 200; k++) {
                    for (int i = 0; i < xs.length; i++) {
                        sink += walk(regions, xs[i], ys[i]) == null ? 0 : 1;
                    }
                }
                long t1 = System.nanoTime();
                for (int k = 0; k < 200; k++) {
                    for (int i = 0; i < xs.length; i++) {
                        sink += regions.playerAt(xs[i], ys[i]) == null ? 0 : 1;
                    }
                }
                long t2 = System.nanoTime();
                double n = 200.0 * xs.length;
                System.out.printf(
                        "crowd %4d round %d: walk %.1f ns, by tile %.1f ns a lookup (sink %d)%n",
                        crowd, round, (t1 - t0) / n, (t2 - t1) / n, sink);
            }
        }
    }
}
