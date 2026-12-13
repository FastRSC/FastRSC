package openrsc.mapbake;

import java.io.OutputStream;
import java.nio.channels.Channels;
import java.nio.channels.FileChannel;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardOpenOption;
import java.util.ArrayList;
import java.util.List;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.ServerData;
import openrsc.nav.Pathfinder;
import openrsc.nav.cache.NavCaches;
import openrsc.nav.walkfile.WalkFile;

/**
 * Writes a world's walker file ({@link WalkFile}):
 *
 * <pre>
 * java -cp map-bake.jar openrsc.mapbake.WalkFileMain --out &lt;file.walk&gt; [--data-root &lt;dir&gt;]
 *     [--server-conf &lt;dir&gt;] [--conf &lt;realm conf&gt;] [--landscape &lt;file.orsc&gt;] [--npc-spawns &lt;file.json&gt;]
 * </pre>
 *
 * The world's inputs are {@link MapBakeMain}'s. Exits 0 when written, 2 on arguments it cannot use, 1 when it failed.
 */
public final class WalkFileMain {

    private WalkFileMain() {}

    public static void main(String[] args) {
        Path out = null;
        Path dataRoot = null;
        Path serverConf = null;
        String conf = null;
        Path landscape = null;
        Path npcSpawns = null;
        List<String> rest = new ArrayList<>(List.of(args));
        try {
            while (!rest.isEmpty()) {
                String a = rest.remove(0);
                switch (a) {
                    case "--out" -> out = Path.of(value(rest, a));
                    case "--data-root" -> dataRoot = Path.of(value(rest, a));
                    case "--server-conf" -> serverConf = Path.of(value(rest, a));
                    case "--conf" -> conf = value(rest, a);
                    case "--landscape" -> landscape = Path.of(value(rest, a));
                    case "--npc-spawns" -> npcSpawns = Path.of(value(rest, a));
                    default -> throw new IllegalArgumentException("unknown argument " + a);
                }
            }
            if (out == null) {
                throw new IllegalArgumentException("no --out");
            }
            if (serverConf != null
                    && dataRoot == null
                    && conf != null
                    && !Path.of(conf).isAbsolute()) {
                throw new IllegalArgumentException("--conf is absolute with --server-conf");
            }
        } catch (IllegalArgumentException e) {
            System.err.println("walk-file: " + e.getMessage());
            System.err.println("usage: WalkFileMain --out <file.walk> [--data-root <dir>] [--server-conf <dir>]"
                    + " [--conf <file>] [--landscape <file.orsc>] [--npc-spawns <file.json>]");
            System.exit(2);
            return;
        }
        WorldBake.Inputs in;
        try {
            in = MapBakeMain.inputs(
                    serverConf != null ? ServerConf.at(serverConf) : null,
                    dataRoot,
                    conf,
                    "none",
                    landscape,
                    npcSpawns,
                    null);
        } catch (IllegalArgumentException e) {
            System.err.println("walk-file: " + e.getMessage());
            System.exit(2);
            return;
        } catch (Exception e) {
            System.err.println("walk-file: reading the world's inputs failed");
            e.printStackTrace();
            System.exit(1);
            return;
        }
        try {
            write(in, out);
        } catch (Exception e) {
            System.err.println("walk-file: writing " + out + " failed");
            e.printStackTrace();
            System.exit(1);
            return;
        }
        System.exit(0);
    }

    /** Loads {@code in}'s world and its planner, and writes its walker file to {@code out}, replacing it whole. */
    public static void write(WorldBake.Inputs in, Path out) throws Exception {
        ServerData data = WorldBake.serverData(in);
        WalkFile file = WalkFile.of(data, Pathfinder.load(data, NavCaches.none()));
        Path dir = out.toAbsolutePath().getParent();
        Files.createDirectories(dir);
        Path tmp = dir.resolve("." + out.getFileName() + ".tmp");
        try {
            try (FileChannel ch = FileChannel.open(
                            tmp,
                            StandardOpenOption.CREATE,
                            StandardOpenOption.TRUNCATE_EXISTING,
                            StandardOpenOption.WRITE);
                    OutputStream o = Channels.newOutputStream(ch)) {
                file.write(o);
                ch.force(true);
            }
            Files.move(tmp, out, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
        } finally {
            Files.deleteIfExists(tmp);
        }
    }

    private static String value(List<String> rest, String option) {
        if (rest.isEmpty()) {
            throw new IllegalArgumentException(option + " takes a value");
        }
        return rest.remove(0);
    }
}
