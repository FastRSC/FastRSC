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
 * Jagex's floor restriction per NPC type ({@code npc-move-restrict.tsv}): 1 outdoors only, 2 indoors only, indoors being
 * a tile whose ground overlay is a floor of type 2. Jagex's NPCs of these types never stepped onto the forbidden kind, as
 * the recordings show, a deliberate deviation (design §2, U246).
 */
public final class MoveRestrict {

    public static final int NONE = 0;
    public static final int OUTDOORS = 1;
    public static final int INDOORS = 2;

    private static final String RESOURCE = "npc-move-restrict.tsv";
    /** By type id, its restriction; a type past the end has none. */
    private static final byte[] RESTRICT = load();

    private MoveRestrict() {}

    private static byte[] load() {
        Map<Integer, Integer> m = new HashMap<>();
        try (InputStream in = MoveRestrict.class.getResourceAsStream(RESOURCE);
             BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8))) {
            for (String line; (line = r.readLine()) != null; ) {
                if (line.isEmpty() || line.startsWith("#")) {
                    continue;
                }
                String[] f = line.split("\t");
                int restrict = Integer.parseInt(f[1]);
                if (restrict != OUTDOORS && restrict != INDOORS) {
                    throw new IllegalStateException(RESOURCE + ": a restriction of 1 or 2: " + line);
                }
                if (m.put(Integer.parseInt(f[0]), restrict) != null) {
                    throw new IllegalStateException(RESOURCE + " lists a type twice: " + line);
                }
            }
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        byte[] byId = new byte[m.keySet().stream().mapToInt(Integer::intValue).max().orElse(-1) + 1];
        m.forEach((id, restrict) -> byId[id] = (byte) restrict.intValue());
        return byId;
    }

    /** The type's restriction: {@link #NONE}, {@link #OUTDOORS} or {@link #INDOORS}. */
    public static int of(int npcId) {
        return npcId >= 0 && npcId < RESTRICT.length ? RESTRICT[npcId] : NONE;
    }

    /** Whether an NPC of this restriction may not stand on a tile that is (or is not) indoors. */
    public static boolean forbids(int restrict, boolean indoors) {
        return restrict == OUTDOORS ? indoors : restrict == INDOORS && !indoors;
    }
}
