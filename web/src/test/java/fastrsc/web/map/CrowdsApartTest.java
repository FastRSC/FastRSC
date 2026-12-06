package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.SplittableRandom;
import openrsc.gamedata.world.CollisionMap;
import org.junit.jupiter.api.Test;

/**
 * The realms' cards of a frame kept apart ({@link CrowdsApart}, {@link RealmCard3d#pickApart}): no two looking at
 * places near each other, none looking at a tile of the hidden area or the wilderness, each on a crowd with players in
 * view, whatever the crowds.
 */
class CrowdsApartTest {

    private static final long FLOOR = CollisionMap.FLOOR_HEIGHT;

    /** {@code n} players about {@code x, z}, a few tiles apart. */
    private static List<Long> crowd(long x, long z, int n) {
        List<Long> out = new ArrayList<>();
        for (int i = 0; i < n; i++) {
            out.add(x + i % 5);
            out.add(z + i % 3);
        }
        return out;
    }

    private static long[] tiles(List<List<Long>> crowds) {
        return crowds.stream().flatMap(List::stream).mapToLong(Long::longValue).toArray();
    }

    private static RealmShot.Land allLand() {
        boolean[] land = new boolean[CollisionMap.WIDTH * CollisionMap.FLOOR_HEIGHT];
        Arrays.fill(land, true);
        return new RealmShot.Land(land);
    }

    private static double[] focus(long number, RealmShot.Choice c, long[] at) {
        return RealmCard3d.focus(number, c.box(), at);
    }

    /** The players at {@code at} the camera shows at every angle round {@code focus}. */
    private static int inView(double[] focus, long[] at) {
        int n = 0;
        for (int i = 0; i + 1 < at.length; i += 2) {
            if (Math.hypot(at[i] + 0.5 - focus[0], at[i + 1] + 0.5 - focus[1]) <= RealmShot.REACH) {
                n++;
            }
        }
        return n;
    }

    @Test
    void nearIsWithinFourSectorsBothWaysOnAnyFloor() {
        assertTrue(CrowdsApart.near(new double[] {100, 500}, new double[] {100, 500}));
        assertTrue(CrowdsApart.near(new double[] {100, 500}, new double[] {244, 500}), "windows a sector apart");
        assertFalse(CrowdsApart.near(new double[] {100, 500}, new double[] {292, 500}), "a whole sector between them");
        assertFalse(CrowdsApart.near(new double[] {100, 500}, new double[] {100, 692}));
        assertTrue(CrowdsApart.near(new double[] {100, 500}, new double[] {100, 500 + 3 * FLOOR}), "under it");
    }

    @Test
    void eachRealmTakesItsFirstPlaceNotNearAnEarlierPickElseTheFarthest() {
        List<double[]> a = List.of(new double[] {100, 500}, new double[] {500, 500});
        List<double[]> b = List.of(new double[] {110, 510}, new double[] {120, 600}, new double[] {700, 200});
        assertArrayEquals(new int[] {0, 2}, CrowdsApart.pick(List.of(a, b)));
        assertArrayEquals(new int[] {0, 1}, CrowdsApart.pick(List.of(b, a)));
        assertArrayEquals(new int[] {0, 1}, CrowdsApart.pick(List.of(a, List.of(new double[] {100, 500},
                new double[] {150, 520}))), "all near: the farthest");
        assertArrayEquals(new int[] {-1, 0}, CrowdsApart.pick(List.of(List.of(), a)));
    }

    @Test
    void twoRealmsWhoseCrowdsCoincideShowTwoOfThemApart() {
        long[] at = tiles(List.of(crowd(120, 650, 40), crowd(420, 650, 30)));
        RealmShot radium = new RealmShot("radium", null, new SplittableRandom(1));
        RealmShot kimchi = new RealmShot("kimchi", null, new SplittableRandom(2));
        List<RealmShot.Choice> picks = RealmCard3d.pickApart(0, List.of(radium, kimchi), List.of(at, at), List.of());
        assertNotNull(picks.get(0).spot());
        assertNotNull(picks.get(1).spot());
        assertFalse(CrowdsApart.near(focus(0, picks.get(0), at), focus(0, picks.get(1), at)),
                "the second realm shows the other crowd: " + picks);
    }

    @Test
    void aRealmWhoseOnlyCrowdTheOtherShowsShowsASpotOfLandApart() {
        long[] at = tiles(List.of(crowd(120, 650, 40)));
        RealmShot radium = new RealmShot("radium", allLand(), new SplittableRandom(1));
        RealmShot kimchi = new RealmShot("kimchi", allLand(), new SplittableRandom(2));
        List<RealmShot.Choice> picks = RealmCard3d.pickApart(0, List.of(radium, kimchi), List.of(at, at), List.of());
        assertNotNull(picks.get(0).spot());
        assertNull(picks.get(1).spot(), "a spot of land");
        assertFalse(CrowdsApart.near(focus(0, picks.get(0), at), focus(0, picks.get(1), at)));

        RealmShot bare = new RealmShot("kimchi", null, new SplittableRandom(2));
        RealmShot.Choice only = RealmCard3d.pickApart(0, List.of(bare), List.of(at),
                List.of(focus(0, picks.get(0), at))).getFirst();
        assertArrayEquals(RealmShot.fallback("kimchi"), only.box(), "no land to wander: the farthest, its fallback");
    }

    @Test
    void theFallbacksAreOutsideTheHiddenArea() {
        for (String realm : List.of("radium", "kimchi", "other")) {
            long[] box = RealmShot.fallback(realm);
            assertFalse(RealmCard3d.hidden(RealmCard3d.focus(0, box, new long[0])), realm);
        }
    }

    @Test
    void overALongRunNoFramePairsNearbyPlacesAndNoneLooksIntoTheHiddenArea() {
        // Where the realms' bots gather, the same for both: two spots of the mainland, one at the wilderness's south
        // edge, and two crowds either side of its corner whose middle is inside it.
        long[][] sites = {{120, 650}, {420, 650}, {215, 433}, {338, 425}, {330, 432}};
        RealmShot radium = new RealmShot("radium", allLand(), new SplittableRandom(1));
        RealmShot kimchi = new RealmShot("kimchi", allLand(), new SplittableRandom(2));
        SplittableRandom r = new SplittableRandom(9);
        int crowds = 0;
        int land = 0;
        for (long n = 0; n < 1500; n++) {
            List<List<Long>> in = new ArrayList<>();
            for (long[] s : sites) {
                if (r.nextInt(3) > 0) {
                    in.add(crowd(s[0] + r.nextInt(-2, 3), s[1] + r.nextInt(-1, 2), 4 + r.nextInt(40)));
                }
            }
            long[] a = tiles(in);
            long[] b = r.nextInt(4) == 0 ? new long[0] : a;
            // Each crowd a different realm picks first, as the cards' plan has them.
            boolean flip = n % 2 == 1;
            List<RealmShot.Choice> picks = flip
                    ? RealmCard3d.pickApart(n, List.of(kimchi, radium), List.of(b, a), List.of()).reversed()
                    : RealmCard3d.pickApart(n, List.of(radium, kimchi), List.of(a, b), List.of());
            double[] fa = focus(n, picks.get(0), a);
            double[] fb = focus(n, picks.get(1), b);
            assertFalse(CrowdsApart.near(fa, fb), n + ": " + Arrays.toString(fa) + " and " + Arrays.toString(fb));
            assertFalse(RealmCard3d.hidden(fa), n + ": " + Arrays.toString(fa));
            assertFalse(RealmCard3d.hidden(fb), n + ": " + Arrays.toString(fb));
            for (int i = 0; i < 2; i++) {
                double[] f = i == 0 ? fa : fb;
                long[] at = i == 0 ? a : b;
                if (picks.get(i).spot() != null) {
                    assertTrue(inView(f, at) > 0, n + ": no one in view at " + Arrays.toString(f));
                }
            }
            crowds += (picks.get(0).spot() != null ? 1 : 0) + (picks.get(1).spot() != null ? 1 : 0);
            land += (picks.get(0).spot() == null ? 1 : 0) + (picks.get(1).spot() == null ? 1 : 0);
        }
        assertTrue(crowds > 2000, "mostly crowds: " + crowds);
        assertTrue(land > 0, "and spots of land: " + land);
    }
}
