package fastrsc.world.spawn;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * Jagex's spawns upstream lacks, has too many of, or gives the wrong type ({@code npc-spawn-changes.tsv}). Upstream
 * spawns {@code NpcLocs.json} as it is ({@code WorldPopulator.java:342-347}); as the recordings show,
 * a deliberate deviation (design §2, U249):
 * an {@code add} row is a spawn after every one of the image's, in the table's order, so no spawn's index moves;
 * a {@code none} row's spawn keeps its index and never enters the world, as a dead NPC whose respawn never comes;
 * a {@code type} row's spawn keeps its index as the row's type on the row's tile, its box shifted with it.
 */
public final class SpawnChanges {

    private static final String RESOURCE = "npc-spawn-changes.tsv";
    private static final List<NpcLoc> ADDED = new ArrayList<>();
    private static final Set<Long> NONE = new HashSet<>();
    private static final Map<Long, int[]> TYPE = new HashMap<>();

    static {
        try (InputStream in = SpawnChanges.class.getResourceAsStream(RESOURCE);
             BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8))) {
            for (String line; (line = r.readLine()) != null; ) {
                if (line.isEmpty() || line.startsWith("#")) {
                    continue;
                }
                String[] f = line.split("\t");
                int id = Integer.parseInt(f[1]);
                switch (f[0]) {
                    case "add" -> {
                        int x = Integer.parseInt(f[5]);
                        int y = Integer.parseInt(f[6]);
                        if (f[7].equals("-")) {
                            ADDED.add(new NpcLoc(id, x, y, x, x, y, y));
                        } else {
                            String[] b = f[7].split(",");
                            ADDED.add(new NpcLoc(id, x, y, Integer.parseInt(b[0]), Integer.parseInt(b[1]), Integer.parseInt(b[2]),
                                    Integer.parseInt(b[3])));
                        }
                    }
                    case "none" -> {
                        if (!NONE.add(key(id, Integer.parseInt(f[2]), Integer.parseInt(f[3])))) {
                            throw new IllegalStateException(RESOURCE + " lists a spawn twice: " + line);
                        }
                    }
                    case "type" -> {
                        int[] v = {Integer.parseInt(f[4]), Integer.parseInt(f[5]), Integer.parseInt(f[6])};
                        if (TYPE.put(key(id, Integer.parseInt(f[2]), Integer.parseInt(f[3])), v) != null) {
                            throw new IllegalStateException(RESOURCE + " lists a spawn twice: " + line);
                        }
                    }
                    default -> throw new IllegalStateException(RESOURCE + ": no kind " + f[0]);
                }
            }
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    private SpawnChanges() {}

    private static long key(int id, int x, int y) {
        return ((long) id << 40) | ((long) x << 20) | y;
    }

    /**
     * The spawns Jagex's had and upstream lacks, in their index order after the image's spawns. A row without a box
     * stands on its tile alone until U241 or U247 gives it Jagex's square.
     */
    public static List<NpcLoc> added() {
        return List.copyOf(ADDED);
    }

    /** Whether this spawn (upstream's start) keeps its index but never enters the world. */
    public static boolean none(NpcLoc spawn) {
        return NONE.contains(key(spawn.id(), spawn.startX(), spawn.startY()));
    }

    /** The spawn as the row's type on the row's tile, its box shifted with it, when its type is not Jagex's; else as it is. */
    public static NpcLoc retype(NpcLoc spawn) {
        int[] t = TYPE.get(key(spawn.id(), spawn.startX(), spawn.startY()));
        if (t == null) {
            return spawn;
        }
        int dx = t[1] - spawn.startX();
        int dy = t[2] - spawn.startY();
        return new NpcLoc(t[0], t[1], t[2], spawn.minX() + dx, spawn.maxX() + dx, spawn.minY() + dy, spawn.maxY() + dy);
    }
}
