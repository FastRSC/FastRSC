package fastrsc.world.map;

import java.nio.file.Path;
import java.util.Arrays;

/**
 * The direction each tile of a Jagex landscape turns the scenery standing on it, the plane the server reads through and
 * never keeps ({@code LandscapeLoader.skipRuns}): an authentic client draws a scenery it is sent with its tile's direction
 * (rsc-c packet-handler.c:607-652, world.c:372-374 and 626-636), where the custom client is sent one. Only the map link's
 * page reads it, to draw an authentic client's view (docs/2026-11-24-world-map.md §7.5).
 * A deliberate deviation (design §2, D-map-link).
 *
 * <p>Each plane's tile {@code (x, y)} is its sector's, {@code m<plane><(x + 2304) / 48><(y + 1776) / 48>}, as the client
 * loads it: no plane's rows spill into the next, as the server's loader lets them. The members' archive's sector stands
 * for the free one's when it has one.
 *
 * @param tiles the tiles whose direction is not 0, ascending by {@link #key}
 * @param directions each tile's direction, 1 to 7
 */
public record TileDirections(int[] tiles, byte[] directions) {

    private static final int SIZE = WorldArea.TILES_PER_REGION;

    /** A tile's key: {@code x * 4096 + y}, {@code y} the plane's rows added. */
    public static int key(int x, int y) {
        return x * 4096 + y;
    }

    /**
     * The directions of the landscape a world of map data {@code basedMapData} loads under {@code serverDir}, the members'
     * sectors over the free ones' when {@code members}; none for a world of no Jagex archive (an {@code .orsc} landscape
     * holds no directions).
     */
    public static TileDirections load(Path serverDir, int basedMapData, boolean members) {
        Path maps = serverDir.resolve("conf/server/data/maps");
        boolean bzip2 = basedMapData >= 28;
        JagArchive jag = JagArchive.open(maps.resolve(basedMapData == 100 ? "content4_ffffffffaaca2b0d" : "maps" + basedMapData + ".jag"), bzip2);
        JagArchive mem = members
                ? JagArchive.open(maps.resolve(basedMapData == 100 ? "content5_6a1d6b00" : "maps" + basedMapData + ".mem"), bzip2)
                : null;
        if (jag == null) {
            return new TileDirections(new int[0], new byte[0]);
        }
        boolean alt = basedMapData >= 28 && basedMapData <= 62;
        int[] keys = new int[1024];
        byte[] dirs = new byte[1024];
        int n = 0;
        for (int plane = 0; plane < 4; plane++) {
            for (int sx = 0; sx <= WorldArea.WIDTH - WorldArea.REGION_SIZE; sx += WorldArea.REGION_SIZE) {
                for (int sy = 0; sy < WorldArea.PLANE_HEIGHT; sy += WorldArea.REGION_SIZE) {
                    byte[] d = sector(jag, mem, plane, (sx + 2304) / WorldArea.REGION_SIZE, (sy + 1776) / WorldArea.REGION_SIZE, alt);
                    if (d == null) {
                        continue;
                    }
                    for (int x = 0; x < WorldArea.REGION_SIZE; x++) {
                        for (int y = 0; y < WorldArea.REGION_SIZE && sy + y < WorldArea.PLANE_HEIGHT; y++) {
                            byte v = d[x * WorldArea.REGION_SIZE + y];
                            if (v == 0) {
                                continue;
                            }
                            if (n == keys.length) {
                                keys = Arrays.copyOf(keys, n * 2);
                                dirs = Arrays.copyOf(dirs, n * 2);
                            }
                            keys[n] = key(sx + x, plane * WorldArea.PLANE_HEIGHT + sy + y);
                            dirs[n++] = v;
                        }
                    }
                }
            }
        }
        Integer[] order = new Integer[n];
        for (int i = 0; i < n; i++) {
            order[i] = i;
        }
        int[] k = keys;
        Arrays.sort(order, (a, b) -> Integer.compare(k[a], k[b]));
        int[] tiles = new int[n];
        byte[] directions = new byte[n];
        for (int i = 0; i < n; i++) {
            tiles[i] = keys[order[i]];
            directions[i] = dirs[order[i]];
        }
        return new TileDirections(tiles, directions);
    }

    /** The direction of tile {@code (x, y)}: 0 for one the landscape turns no way. */
    public int at(int x, int y) {
        int i = Arrays.binarySearch(tiles, key(x, y));
        return i < 0 ? 0 : directions[i];
    }

    /** A sector's directions, x * 48 + y; null for a sector neither archive has. */
    private static byte[] sector(JagArchive jag, JagArchive mem, int plane, int sectionX, int sectionY, boolean alt) {
        String name = "m" + plane + sectionX / 10 + sectionX % 10 + sectionY / 10 + sectionY % 10;
        JagArchive.Reader dat = mem != null ? mem.unpack(name + ".dat") : null;
        JagArchive.Reader jm = mem != null ? mem.unpack(name + ".jm") : null;
        if (dat == null) {
            dat = jag.unpack(name + ".dat");
        }
        if (jm == null) {
            jm = jag.unpack(name + ".jm");
        }
        if (jm == null && dat == null) {
            return null;
        }
        byte[] out = new byte[SIZE];
        if (dat != null) {
            // The walls' four planes (run-length in the older format), the roofs, the decorations, then the directions.
            for (int block = 0; block < 4; block++) {
                if (alt) {
                    runs(dat, null);
                } else {
                    for (int i = 0; i < SIZE; i++) {
                        dat.readByte();
                    }
                }
            }
            runs(dat, null);
            runs(dat, null);
            runs(dat, out);
        }
        if (jm != null) {
            for (int i = 0; i < 8 * SIZE; i++) {
                jm.readByte();
            }
            for (int i = 0; i < SIZE; i++) {
                out[i] = jm.readByte();
            }
        }
        return out;
    }

    /** A run-length plane: a byte below 128 a tile's, else that less 128 tiles of the plane's default; into {@code out}. */
    private static void runs(JagArchive.Reader in, byte[] out) {
        for (int i = 0; i < SIZE; ) {
            int v = in.readUnsignedByte();
            if (v < 128) {
                if (out != null) {
                    out[i] = (byte) v;
                }
                i++;
            } else {
                i += v - 128;
            }
        }
    }
}
