package fastrsc.world.spawn;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.HashSet;
import java.util.Set;

/**
 * The spawns whose NPC Jagex's recordings show never stepping ({@code npc-still.tsv}: the upstream spawn and the
 * evidence). Upstream gives each a box to roam ({@code conf/server/defs/locs/NpcLocs.json}); a world spawn of that type
 * starting on that start stands still, its box its start tile alone, as the recordings show,
 * a deliberate deviation (design §2, U245).
 * The tile it stands on is its start, Jagex's where U248 moves it ({@link SpawnTiles}).
 */
public final class StillSpawns {

    private static final String RESOURCE = "npc-still.tsv";
    private static final Set<Long> STILL = load();

    private StillSpawns() {}

    private static long key(int id, int x, int y) {
        return ((long) id << 40) | ((long) x << 20) | y;
    }

    private static Set<Long> load() {
        Set<Long> m = new HashSet<>();
        try (InputStream in = StillSpawns.class.getResourceAsStream(RESOURCE);
             BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8))) {
            for (String line; (line = r.readLine()) != null; ) {
                if (line.isEmpty() || line.startsWith("#")) {
                    continue;
                }
                String[] f = line.split("\t");
                if (!m.add(key(Integer.parseInt(f[0]), Integer.parseInt(f[1]), Integer.parseInt(f[2])))) {
                    throw new IllegalStateException(RESOURCE + " lists a spawn twice: " + line);
                }
            }
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        return Set.copyOf(m);
    }

    /** Whether Jagex's NPC of this spawn (upstream's start) never stepped. */
    public static boolean still(NpcLoc spawn) {
        return STILL.contains(key(spawn.id(), spawn.startX(), spawn.startY()));
    }

    /** The spawn standing on its start, its box that tile alone. */
    public static NpcLoc pin(NpcLoc loc) {
        return new NpcLoc(loc.id(), loc.startX(), loc.startY(), loc.startX(), loc.startX(), loc.startY(), loc.startY());
    }
}
