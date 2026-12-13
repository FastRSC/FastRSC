package fastrsc.tools.realmbake;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.function.Consumer;
import java.util.zip.GZIPInputStream;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.ServerDataSnapshot;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.landscape.LandscapeSource;
import openrsc.maprender.bake.NavSnapshotBaker;
import openrsc.mapbake.WorldBake;
import openrsc.nav.Pathfinder;
import openrsc.nav.cache.NavCaches;
import openrsc.nav.transports.AllTransports;
import openrsc.nav.walkfile.WalkFile;

/**
 * The route planner the pages run, in a realm's bake under {@code api/nav/}, where the planner's worker fetches its
 * files from the realm's root (rsc-map-renderer viewer {@code navWorker.ts}): nav-web's module and its JS runtime, the
 * world's snapshot it plans over ({@link NavSnapshotBaker}), and what the walk needs of each crossing that nav-web does
 * not say ({@link Crossings}); and the walker file the Rust walker plans over ({@link WalkFile}), {@code <key>.walk}.
 */
public final class NavFiles {

    public static final String WASM = "api/nav/nav.wasm";
    public static final String RUNTIME = "api/nav/wasm-gc-module-runtime.js";
    public static final String SNAPSHOT = NavSnapshotBaker.SNAPSHOT;
    public static final String CROSSINGS = "api/nav/crossings.json";

    /** Where the bake keeps the walker file of the realm {@code key}. */
    public static String walkFile(String key) {
        return "api/nav/" + key + ".walk";
    }

    private NavFiles() {}

    /**
     * Adds the planner's files of {@code in}'s world to the bake in {@code bakeDir} ({@link Rebake#add}), with
     * {@code navWeb}'s module; {@code keep} is the bake a host may still be serving.
     */
    public static void add(Path bakeDir, WorldBake.Inputs in, Path navWeb, String keep, Consumer<String> log)
            throws IOException {
        WorldProfile world = in.world();
        ServerData data;
        try (LandscapeSource landscape = world.openLandscape(in.conf())) {
            data = WorldBake.spawned(in, ServerData.load(in.conf(), world, landscape));
        }
        Path scratch = Files.createTempDirectory(bakeDir.toAbsolutePath().getParent(), ".nav-");
        try {
            Path walk = scratch.resolve("realm.walk");
            try (OutputStream out = Files.newOutputStream(walk)) {
                WalkFile.of(data, Pathfinder.load(data, NavCaches.none())).write(out);
            }
            NavSnapshotBaker.export(in.conf(), data, scratch);
            // The crossings as the page's planner derives them: from the snapshot it reads (NavWeb.loadWorld).
            byte[] snapshot;
            try (InputStream gz = new GZIPInputStream(Files.newInputStream(scratch.resolve(SNAPSHOT)))) {
                snapshot = gz.readAllBytes();
            }
            ServerData planned = ServerDataSnapshot.read(snapshot);
            Path crossings = scratch.resolve(CROSSINGS);
            Files.write(crossings, Crossings.json(planned, AllTransports.defaultRegistry(planned)));
            Map<String, Path> files = new LinkedHashMap<>();
            files.put(SNAPSHOT, scratch.resolve(SNAPSHOT));
            files.put(CROSSINGS, crossings);
            files.put(walkFile(in.key()), walk);
            files.put(WASM, navWeb.resolve("nav.wasm"));
            files.put(RUNTIME, navWeb.resolve("wasm-gc-module-runtime.js"));
            for (Path f : files.values()) {
                if (!Files.isRegularFile(f)) {
                    throw new IOException("no file " + f);
                }
            }
            Rebake.add(bakeDir, files, keep, log);
        } finally {
            try (var walk = Files.walk(scratch)) {
                for (Path p : walk.sorted(java.util.Comparator.reverseOrder()).toList()) {
                    Files.delete(p);
                }
            }
        }
    }
}
