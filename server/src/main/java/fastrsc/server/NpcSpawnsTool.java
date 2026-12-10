package fastrsc.server;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.rng.Streams;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.spawn.NpcLoc;
import java.io.IOException;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Writes each realm's NPC spawns as its worlds place them at boot ({@link GameWorld#populate}), in index order, in
 * {@code NpcLocs.json}'s format, for the map bake's {@code --npc-spawns}:
 *
 * <pre>
 * java -cp fastrsc-deployment.jar fastrsc.server.NpcSpawnsTool --data-root &lt;dir&gt; --out &lt;dir&gt; &lt;key&gt;=&lt;conf&gt;...
 * </pre>
 *
 * Each {@code <key>=<conf>} writes {@code <out>/<key>.json} for the realm conf {@code <conf>} (relative to the data root,
 * or absolute), read over the data root's {@code connections.conf} as a world boots ({@link GameServer#confs}). A spawn
 * that keeps its index but never enters the world is written with the id -1. Exits 0 when written, 1 when a world does not
 * load, 2 on a usage error.
 */
public final class NpcSpawnsTool {

    /** The id of a spawn that keeps its index but never enters the world. */
    static final int NEVER_SPAWNS = -1;

    private NpcSpawnsTool() {}

    public static void main(String[] args) throws Exception {
        int code = run(args, System.out, System.err);
        if (code != 0) {
            System.exit(code);
        }
    }

    /** The command's exit code: 0 written, 1 a world that does not load, 2 a usage error. */
    public static int run(String[] args, PrintStream out, PrintStream err) throws IOException {
        Path dataRoot = null;
        Path dir = null;
        Map<String, String> realms = new LinkedHashMap<>();
        for (int i = 0; i < args.length; i++) {
            String a = args[i];
            if ((a.equals("--data-root") || a.equals("--out")) && i + 1 < args.length) {
                Path p = Path.of(args[++i]);
                if (a.equals("--data-root")) {
                    dataRoot = p;
                } else {
                    dir = p;
                }
            } else if (!a.startsWith("--") && a.indexOf('=') > 0 && a.indexOf('=') < a.length() - 1) {
                realms.put(a.substring(0, a.indexOf('=')), a.substring(a.indexOf('=') + 1));
            } else {
                usage(err);
                return 2;
            }
        }
        if (dataRoot == null || dir == null || realms.isEmpty()) {
            usage(err);
            return 2;
        }
        Files.createDirectories(dir);
        for (Map.Entry<String, String> r : realms.entrySet()) {
            List<NpcLoc> spawns;
            try {
                spawns = spawns(dataRoot, r.getValue());
            } catch (IOException | RuntimeException e) {
                err.println("npc-spawns: " + r.getKey() + " (" + r.getValue() + ") does not load: " + e);
                return 1;
            }
            Path file = dir.resolve(r.getKey() + ".json");
            Files.writeString(file, json(spawns), StandardCharsets.UTF_8);
            out.println("npc-spawns: " + r.getKey() + ": " + spawns.size() + " spawns -> " + file);
        }
        return 0;
    }

    /** The realm's spawns as its worlds place them, by index; one that never enters the world has the id -1. */
    public static List<NpcLoc> spawns(Path dataRoot, String conf) throws IOException {
        ServerConfig config = ConfigParser.parse(GameServer.confs(dataRoot, conf, Map.of()), dataRoot, conf);
        GameWorld world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(0), 0,
                config.game().gameTick());
        world.populate();
        List<NpcLoc> out = new ArrayList<>(world.npcCount);
        for (int i = 0; i < world.npcCount; i++) {
            Npc n = world.npcs[i];
            // populate leaves a spawn that never enters the world dead and removed, its respawn never due.
            out.add(n.removed ? new NpcLoc(NEVER_SPAWNS, n.loc.startX(), n.loc.startY(), n.loc.minX(), n.loc.maxX(),
                    n.loc.minY(), n.loc.maxY()) : n.loc);
        }
        return out;
    }

    /** {@code NpcLocs.json}'s format: {@code {"npclocs":[{"id":…,"start":{"X":…,"Y":…},"min":…,"max":…},…]}}. */
    static String json(List<NpcLoc> spawns) {
        StringBuilder b = new StringBuilder("{\"npclocs\":[");
        for (int i = 0; i < spawns.size(); i++) {
            NpcLoc s = spawns.get(i);
            if (i > 0) {
                b.append(',');
            }
            b.append("{\"id\":").append(s.id())
                    .append(",\"start\":{\"X\":").append(s.startX()).append(",\"Y\":").append(s.startY())
                    .append("},\"min\":{\"X\":").append(s.minX()).append(",\"Y\":").append(s.minY())
                    .append("},\"max\":{\"X\":").append(s.maxX()).append(",\"Y\":").append(s.maxY()).append("}}");
        }
        return b.append("]}").toString();
    }

    private static void usage(PrintStream err) {
        err.println("usage: NpcSpawnsTool --data-root <dir> --out <dir> <key>=<conf>...");
    }
}
