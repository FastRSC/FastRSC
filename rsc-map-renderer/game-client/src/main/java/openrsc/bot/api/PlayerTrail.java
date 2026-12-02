package openrsc.bot.api;

import java.util.AbstractList;
import java.util.List;
import java.util.Objects;
import java.util.RandomAccess;
import openrsc.gamedata.geometry.Point;

/**
 * A player's trail held in two primitives: its newest tile, packed, and a code of its tile count and the steps into
 * the newest tile. Each step is a move of at most one tile on each axis, so it takes four bits, the newest lowest.
 */
final class PlayerTrail {

    private static final int COUNT_SHIFT = 60;

    private static final long STEPS = (1L << (4 * (MutablePlayer.TRAIL - 1))) - 1;

    private PlayerTrail() {}

    static int count(long code) {
        return (int) (code >>> COUNT_SHIFT);
    }

    static int pack(int x, int z) {
        return (x << 16) | (z & 0xFFFF);
    }

    static int x(int packed) {
        return packed >> 16;
    }

    static int z(int packed) {
        return (short) packed;
    }

    /** The code once a trail ending on {@code end} is walked on to {@code (x, z)}, at most one tile away. */
    static long walked(long code, int end, int x, int z) {
        int n = count(code);
        long steps = code & STEPS;
        if (n > 0) {
            int step = (x - x(end) + 1) * 3 + (z - z(end) + 1);
            steps = ((steps << 4) | step) & STEPS;
        }
        return ((long) Math.min(n + 1, MutablePlayer.TRAIL) << COUNT_SHIFT) | steps;
    }

    /** The trail, oldest first: {@code here} alone when it holds no tile. */
    static List<Point> list(long code, int end, Point here) {
        int n = count(code);
        if (n == 0) {
            return List.of(here);
        }
        int[] coords = new int[n];
        int x = x(end);
        int z = z(end);
        coords[n - 1] = pack(x, z);
        for (int i = n - 2; i >= 0; i--) {
            int step = (int) (code >>> (4 * (n - 2 - i))) & 0xF;
            x -= step / 3 - 1;
            z -= step % 3 - 1;
            coords[i] = pack(x, z);
        }
        return new Tiles(coords);
    }

    private static final class Tiles extends AbstractList<Point> implements RandomAccess {
        private final int[] coords;

        Tiles(int[] coords) {
            this.coords = coords;
        }

        @Override
        public Point get(int index) {
            Objects.checkIndex(index, coords.length);
            return Point.of(x(coords[index]), z(coords[index]));
        }

        @Override
        public int size() {
            return coords.length;
        }
    }
}
