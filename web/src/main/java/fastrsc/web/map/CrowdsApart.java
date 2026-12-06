package fastrsc.web.map;

import java.util.ArrayList;
import java.util.List;
import openrsc.gamedata.world.CollisionMap;

/**
 * The places the realms' cards show in one frame, kept apart: no two near each other ({@link #near}). The realms pick
 * in turn, each the first of its places, in its own order, not near one picked before it; a realm all of whose places
 * are near takes the one farthest from those picked. A pure function of the realms' places, so every realm's frame of a
 * crowd shows the same pair.
 */
final class CrowdsApart {

    /** A sector's tiles: a card draws the 3 by 3 sectors round its camera's ({@code RealmScene.SPAN}). */
    static final int SECTOR = 48;
    /**
     * How many sectors apart two cameras' sectors must be, east-west or north-south: their 3 by 3 windows do not
     * overlap and at least a sector lies between them.
     */
    static final int SECTORS_APART = 4;

    private CrowdsApart() {}

    /**
     * Whether cameras at tiles {@code a} and {@code b} ({@code x, z}, z absolute) are near: their sectors fewer than
     * {@link #SECTORS_APART} apart both ways, whatever their floors, a place under or over another being near it too.
     */
    static boolean near(double[] a, double[] b) {
        return Math.abs(sector(a[0]) - sector(b[0])) < SECTORS_APART
                && Math.abs(sector(local(a[1])) - sector(local(b[1]))) < SECTORS_APART;
    }

    private static long sector(double tile) {
        return Math.floorDiv((long) Math.floor(tile), SECTOR);
    }

    private static double local(double z) {
        return z - Math.floorDiv((long) Math.floor(z), CollisionMap.FLOOR_HEIGHT) * (double) CollisionMap.FLOOR_HEIGHT;
    }

    /**
     * Each realm's pick among its {@code places} (per realm, in the order it picks, its places in its own order of
     * preference, each a camera's tile {@code x, z}), as an index into its places: the first not near a pick made
     * before it, or else the one farthest from those. A realm with no places picks -1.
     */
    static int[] pick(List<List<double[]>> places) {
        int[] out = new int[places.size()];
        List<double[]> taken = new ArrayList<>();
        for (int r = 0; r < places.size(); r++) {
            List<double[]> mine = places.get(r);
            int best = -1;
            double farthest = -1;
            for (int i = 0; i < mine.size(); i++) {
                double[] p = mine.get(i);
                if (taken.stream().noneMatch(t -> near(p, t))) {
                    best = i;
                    break;
                }
                double d = Double.MAX_VALUE;
                for (double[] t : taken) {
                    d = Math.min(d, Math.max(Math.abs(p[0] - t[0]), Math.abs(local(p[1]) - local(t[1]))));
                }
                if (d > farthest) {
                    farthest = d;
                    best = i;
                }
            }
            out[r] = best;
            if (best >= 0) {
                taken.add(mine.get(best));
            }
        }
        return out;
    }
}
