package fastrsc.world.spawn;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.Map;

/**
 * Jagex's spawn tiles ({@code npc-spawn-tiles.tsv}: the upstream spawn, the tile Jagex's NPC spawned on, the evidence).
 * Upstream's start ({@code conf/server/defs/locs/NpcLocs.json}) is, at 642 spawns, a tile 1 to 20 from Jagex's in no
 * one direction, inside the NPC's roaming square: a tile its NPC stood on, not its spawn. A world spawn of that type
 * starting on that start starts on Jagex's tile, and respawns there, as the recordings show,
 * a deliberate deviation (design §2, U248).
 * Its box moves with it: the row's box ({@code minX,maxX,minY,maxY}) when it has one, else upstream's box shifted by
 * the move; U241, U245 and U247 then give it Jagex's square or its one tile around the moved start.
 */
public final class SpawnTiles {

    private static final String RESOURCE = "npc-spawn-tiles.tsv";
    private static final Map<Long, int[]> TILE = load();

    private SpawnTiles() {}

    private static long key(int id, int x, int y) {
        return ((long) id << 40) | ((long) x << 20) | y;
    }

    private static Map<Long, int[]> load() {
        Map<Long, int[]> m = new HashMap<>();
        try (InputStream in = SpawnTiles.class.getResourceAsStream(RESOURCE);
             BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8))) {
            for (String line; (line = r.readLine()) != null; ) {
                if (line.isEmpty() || line.startsWith("#")) {
                    continue;
                }
                String[] f = line.split("\t");
                int[] v;
                if (f[5].equals("-")) {
                    v = new int[] {Integer.parseInt(f[3]), Integer.parseInt(f[4])};
                } else {
                    String[] b = f[5].split(",");
                    v = new int[] {Integer.parseInt(f[3]), Integer.parseInt(f[4]), Integer.parseInt(b[0]), Integer.parseInt(b[1]),
                        Integer.parseInt(b[2]), Integer.parseInt(b[3])};
                }
                if (m.put(key(Integer.parseInt(f[0]), Integer.parseInt(f[1]), Integer.parseInt(f[2])), v) != null) {
                    throw new IllegalStateException(RESOURCE + " lists a spawn twice: " + line);
                }
            }
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        return Map.copyOf(m);
    }

    /** Whether this spawn's start is moved to Jagex's tile. */
    public static boolean moved(NpcLoc loc) {
        return TILE.containsKey(key(loc.id(), loc.startX(), loc.startY()));
    }

    /**
     * The spawn started on Jagex's tile, its box the row's or upstream's shifted by the move, when upstream's start is not
     * Jagex's spawn tile; else the spawn as it is.
     */
    public static NpcLoc move(NpcLoc loc) {
        int[] t = TILE.get(key(loc.id(), loc.startX(), loc.startY()));
        if (t == null) {
            return loc;
        }
        if (t.length == 6) {
            return new NpcLoc(loc.id(), t[0], t[1], t[2], t[3], t[4], t[5]);
        }
        int dx = t[0] - loc.startX();
        int dy = t[1] - loc.startY();
        return new NpcLoc(loc.id(), t[0], t[1], loc.minX() + dx, loc.maxX() + dx, loc.minY() + dy, loc.maxY() + dy);
    }
}
