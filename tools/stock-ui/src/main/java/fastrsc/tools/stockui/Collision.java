package fastrsc.tools.stockui;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.zip.GZIPOutputStream;

/**
 * The client's static collision (docs/2026-11-24-world-map.md §7.8): the flags Client_Base's {@code World} computes from
 * the landscape alone when it loads a region ({@code generateLandscapeModel}, World.java:526-528, :632-638, :826-888),
 * before any scenery or boundary the server sends is laid over them. One floor of one landscape is one array, a byte a
 * tile ({@code CollisionFlag}'s bits all fit), {@code [(x − baseX) × sizeZ + (z − baseZ)]}, x and z the server's tiles,
 * z within its floor.
 *
 * <p>A tile's flags are the same in every region the client loads it in at local {@code x < 94} and {@code z < 94}.
 * Further out the region lacks the walls it does not visit (the walls' loop runs to 94, World.java:827-828): a tile at
 * local x 94 has no {@code WALL_WEST}, which only a wall at x 95 sets; one at local z 94 no {@code WALL_SOUTH}; one at
 * local 95 nothing. The page builds a region's 96 × 96 back that way (web/frontend's {@code world/play/walk.ts}); the
 * bake fails if any region the client loads is not given back flag for flag.
 */
final class Collision {

    static final int SIDE = 96;
    static final int WALL_SOUTH = 4;
    static final int WALL_WEST = 8;

    private Collision() {}

    /** A region's flag at local {@code lx}, {@code lz} from the floor's tile flag {@code tile}. */
    static int inRegion(int tile, int lx, int lz) {
        if (lx >= SIDE - 1 || lz >= SIDE - 1) {
            return 0;
        }
        if (lx == SIDE - 2) {
            tile &= ~WALL_WEST;
        }
        if (lz == SIDE - 2) {
            tile &= ~WALL_SOUTH;
        }
        return tile;
    }

    /** One floor of one landscape, gathered region by region from the client's {@code World.collisionFlags}. */
    static final class Floor {
        final Minimap.Regions regions;
        final int sizeX;
        final int sizeZ;
        final byte[] tiles;
        private final boolean[] canonical;
        private final List<Seen> seen = new ArrayList<>();

        private record Seen(int i, int j, byte[] flags) {}

        Floor(Minimap.Regions regions) {
            this.regions = regions;
            sizeX = (regions.nx() + 1) * 48;
            sizeZ = (regions.nz() + 1) * 48;
            tiles = new byte[sizeX * sizeZ];
            canonical = new boolean[tiles.length];
        }

        /** Region {@code i}, {@code j}'s flags as the client computed them, {@code flags[x][z]}. */
        void region(int i, int j, int[][] flags, String what) {
            byte[] copy = new byte[SIDE * SIDE];
            for (int lx = 0; lx < SIDE; lx++) {
                for (int lz = 0; lz < SIDE; lz++) {
                    int v = flags[lx][lz];
                    if ((v & ~0xFF) != 0) {
                        throw new IllegalStateException(what + ": flag " + v + " at " + lx + "," + lz + " is past a byte");
                    }
                    copy[lx * SIDE + lz] = (byte) v;
                    if (lx >= SIDE - 1 || lz >= SIDE - 1) {
                        continue;
                    }
                    int o = (i * 48 + lx) * sizeZ + j * 48 + lz;
                    boolean whole = lx < SIDE - 2 && lz < SIDE - 2;
                    if (whole) {
                        if (canonical[o] && tiles[o] != (byte) v) {
                            throw new IllegalStateException(what + ": tile " + lx + "," + lz + " is " + v
                                    + ", another region's " + (tiles[o] & 0xFF));
                        }
                        tiles[o] = (byte) v;
                        canonical[o] = true;
                    } else if (!canonical[o]) {
                        // Seen only at local 94 (the floor's far edge): each sighting lacks some of its bits.
                        tiles[o] |= (byte) v;
                    }
                }
            }
            seen.add(new Seen(i, j, copy));
        }

        /** Fails unless every region gathered is given back by {@link #inRegion}, flag for flag. */
        void check(String what) {
            for (Seen s : seen) {
                int i = s.i();
                int j = s.j();
                byte[] want = s.flags();
                for (int lx = 0; lx < SIDE; lx++) {
                    for (int lz = 0; lz < SIDE; lz++) {
                        int tile = lx >= SIDE - 1 || lz >= SIDE - 1 ? 0 : tiles[(i * 48 + lx) * sizeZ + j * 48 + lz] & 0xFF;
                        int got = inRegion(tile, lx, lz);
                        if (got != (want[lx * SIDE + lz] & 0xFF)) {
                            throw new IllegalStateException(what + ", region " + i + "," + j + ": tile " + lx + ","
                                    + lz + " gives " + got + ", the client's " + (want[lx * SIDE + lz] & 0xFF));
                        }
                    }
                }
            }
            seen.clear();
        }

        /** The floor, gzipped (the page reads it through {@code DecompressionStream}). */
        void write(Path file) throws IOException {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            try (OutputStream gz = new GZIPOutputStream(bytes)) {
                gz.write(tiles);
            }
            Files.write(file, bytes.toByteArray());
        }

        String json() {
            return "{\"baseX\":" + regions.baseX(0) + ",\"baseZ\":" + regions.baseZ(0) + ",\"sizeX\":" + sizeX
                    + ",\"sizeZ\":" + sizeZ + "}";
        }
    }

    static String file(Minimap.Landscape l, int plane) {
        return "collision-" + l.key() + "-" + plane + ".bin";
    }
}
