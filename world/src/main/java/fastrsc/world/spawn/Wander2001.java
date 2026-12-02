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
 * Jagex's roaming square: in its build-110 data each NPC type has one wander radius, and a spawn roams its own tile plus or
 * minus it on both axes. Upstream gives each spawn a box of its own, most of them five or ten tiles a side of the start
 * ({@code conf/server/defs/locs/NpcLocs.json}). A world spawn that starts on the tile of a 2001 spawn of its type roams
 * Jagex's square, as the recordings show, a deliberate deviation (design §2, U241).
 * A spawn 2001 did not have, of a type 2001 had under upstream's name, roams its own start plus or minus its type's
 * radius ({@code npc-wander-type-2001.tsv}), as the recordings show but for the types the table says no to,
 * a deliberate deviation (design §2, U247).
 * A spawn of a type 2001 lacked, whose NPCs keep a hard-edged range in the recordings, roams its own start plus or minus
 * the radius that range fits ({@code npc-wander-type-fit.tsv}), a deliberate deviation (design §2, U250).
 */
public final class Wander2001 {

    private static final String RESOURCE = "npc-wander-2001.tsv";
    private static final Map<Long, Integer> RADIUS = load();

    private Wander2001() {}

    private static long key(int id, int x, int y) {
        return ((long) id << 40) | ((long) x << 20) | y;
    }

    private static Map<Long, Integer> load() {
        Map<Long, Integer> m = new HashMap<>();
        try (InputStream in = Wander2001.class.getResourceAsStream(RESOURCE);
             BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8))) {
            for (String line; (line = r.readLine()) != null; ) {
                if (line.isEmpty() || line.startsWith("#")) {
                    continue;
                }
                String[] f = line.split("\t");
                m.put(key(Integer.parseInt(f[0]), Integer.parseInt(f[1]), Integer.parseInt(f[2])), Integer.parseInt(f[3]));
            }
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        return Map.copyOf(m);
    }

    /** The radius of the 2001 spawn of this type on this spawn's start tile, -1 when there is none. */
    public static int radius(NpcLoc loc) {
        return RADIUS.getOrDefault(key(loc.id(), loc.startX(), loc.startY()), -1);
    }

    private static final String TYPE_RESOURCE = "npc-wander-type-2001.tsv";
    private static final Map<Integer, Integer> TYPE_RADIUS = loadTypes();

    private static Map<Integer, Integer> loadTypes() {
        Map<Integer, Integer> m = new HashMap<>();
        try (InputStream in = Wander2001.class.getResourceAsStream(TYPE_RESOURCE);
             BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8))) {
            for (String line; (line = r.readLine()) != null; ) {
                if (line.isEmpty() || line.startsWith("#")) {
                    continue;
                }
                String[] f = line.split("\t");
                if (f[3].equals("yes") && m.put(Integer.parseInt(f[0]), Integer.parseInt(f[1])) != null) {
                    throw new IllegalStateException(TYPE_RESOURCE + " lists a type twice: " + line);
                }
            }
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        return Map.copyOf(m);
    }

    /**
     * The 2001 radius of this spawn's type when the type's square is used at spawns 2001 lacks
     * ({@code npc-wander-type-2001.tsv}), -1 when it is not.
     */
    public static int typeRadius(NpcLoc loc) {
        return TYPE_RADIUS.getOrDefault(loc.id(), -1);
    }

    private static final String FIT_RESOURCE = "npc-wander-type-fit.tsv";
    private static final Map<Integer, Integer> FIT_RADIUS = loadFit();

    private static Map<Integer, Integer> loadFit() {
        Map<Integer, Integer> m = new HashMap<>();
        try (InputStream in = Wander2001.class.getResourceAsStream(FIT_RESOURCE);
             BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8))) {
            for (String line; (line = r.readLine()) != null; ) {
                if (line.isEmpty() || line.startsWith("#")) {
                    continue;
                }
                String[] f = line.split("\t");
                if (f[3].equals("yes") && m.put(Integer.parseInt(f[0]), Integer.parseInt(f[1])) != null) {
                    throw new IllegalStateException(FIT_RESOURCE + " lists a type twice: " + line);
                }
            }
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        return Map.copyOf(m);
    }

    /**
     * The radius the recordings' hard-edged range fits for this spawn's type, a type 2001 lacked
     * ({@code npc-wander-type-fit.tsv}), -1 when its range has no hard edge or the table does not list it.
     */
    public static int fitRadius(NpcLoc loc) {
        return FIT_RADIUS.getOrDefault(loc.id(), -1);
    }

    /**
     * The radius of the square {@link #box} gives this spawn: the 2001 spawn's of its type on its start tile (U241), else
     * its type's 2001 radius (U247), else the radius its type's hard-edged range fits (U250); -1 when none.
     */
    public static int squareRadius(NpcLoc loc) {
        int r = radius(loc);
        if (r < 0) {
            r = typeRadius(loc);
        }
        return r < 0 ? fitRadius(loc) : r;
    }

    /**
     * The spawn with Jagex's square for its box: its start plus or minus the radius of the 2001 spawn of its type on its
     * start tile (U241), else of its type, a deliberate deviation (design §2, U247), else the radius its type's
     * hard-edged range fits in the recordings, a deliberate deviation (design §2, U250); else the spawn as it is.
     */
    public static NpcLoc box(NpcLoc loc) {
        int r = squareRadius(loc);
        if (r < 0) {
            return loc;
        }
        // The square stops at the map's edge, as rscsundae's does (npc.c:255-258); only a skeleton at 6,3395 reaches it.
        return new NpcLoc(loc.id(), loc.startX(), loc.startY(), Math.max(0, loc.startX() - r), loc.startX() + r,
                Math.max(0, loc.startY() - r), loc.startY() + r);
    }
}
