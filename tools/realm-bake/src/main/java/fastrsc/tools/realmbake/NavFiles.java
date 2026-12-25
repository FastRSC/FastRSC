package fastrsc.tools.realmbake;

import java.io.IOException;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.function.Consumer;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.landscape.LandscapeSource;
import openrsc.maprender.bake.NavSnapshotBaker;
import openrsc.mapbake.WorldBake;
import openrsc.nav.Pathfinder;
import openrsc.nav.cache.NavCaches;
import openrsc.nav.walkfile.WalkFile;

/**
 * The route planner the pages run, in a realm's bake under {@code api/nav/}, where the planner's worker fetches its
 * files from the realm's root (rsc-map-renderer viewer {@code navWorker.ts}): nav-web's module and its JS runtime, the
 * world's snapshot it plans over ({@link NavSnapshotBaker}); and the walker file ({@link WalkFile}), {@code <key>.walk},
 * which the Rust walker plans over and the page's walk reads its crossings from.
 */
public final class NavFiles {

    public static final String WASM = "api/nav/nav.wasm";
    public static final String RUNTIME = "api/nav/wasm-gc-module-runtime.js";
    public static final String SNAPSHOT = NavSnapshotBaker.SNAPSHOT;

    /** Where the bake keeps the walker file of the realm {@code key}. */
    public static String walkFile(String key) {
        return "api/nav/" + key + ".walk";
    }

    private NavFiles() {}

    /** A realm's data as its bake loads it, its NPCs placed, and with {@code overlay} its ground's overlay too. */
    record Loaded(ServerData data, byte[] overlay) {}

    static Loaded load(WorldBake.Inputs in, boolean overlay) throws IOException {
        WorldProfile world = in.world();
        try (LandscapeSource landscape = world.openLandscape(in.conf())) {
            return new Loaded(
                    WorldBake.spawned(in, ServerData.load(in.conf(), world, landscape)),
                    overlay ? PlannerFiles.overlay(landscape) : null);
        }
    }

    /** Writes the walker file of {@code data} at {@code walk}. */
    static void writeWalk(ServerData data, Path walk) throws IOException {
        try (OutputStream out = Files.newOutputStream(walk)) {
            WalkFile.of(data, Pathfinder.load(data, NavCaches.none())).write(out);
        }
    }

    /**
     * Adds the planner's files of {@code in}'s world to the bake in {@code bakeDir} ({@link Rebake#add}), with
     * {@code navWeb}'s module; {@code keep} is the bake a host may still be serving. With {@code walkerTools}, the folder
     * of the walker's tools, the hosted planner's files of the walker file written here too ({@link PlannerFiles}),
     * which the bot lab's bots route with; null in a build without the walker, whose lab's bots then have no routes.
     * With {@code plannerFiles}, a folder those tools made them in beforehand, they are taken from there when they are
     * of the same inputs ({@link PlannerFiles#given}).
     */
    public static void add(
            Path bakeDir,
            WorldBake.Inputs in,
            Path navWeb,
            Path walkerTools,
            Path plannerFiles,
            String keep,
            Consumer<String> log)
            throws IOException {
        Loaded loaded = load(in, walkerTools != null);
        ServerData data = loaded.data();
        byte[] overlay = loaded.overlay();
        byte[] sites = PlannerFiles.sites(data);
        Path scratch = Files.createTempDirectory(bakeDir.toAbsolutePath().getParent(), ".nav-");
        try {
            Path walk = scratch.resolve("realm.walk");
            writeWalk(data, walk);
            NavSnapshotBaker.export(in.conf(), data, scratch);
            Map<String, Path> files = new LinkedHashMap<>();
            files.put(SNAPSHOT, scratch.resolve(SNAPSHOT));
            files.put(walkFile(in.key()), walk);
            files.put(WASM, navWeb.resolve("nav.wasm"));
            files.put(RUNTIME, navWeb.resolve("wasm-gc-module-runtime.js"));
            if (overlay != null) {
                Map<String, Path> hosted = plannerFiles == null
                        ? null
                        : PlannerFiles.given(plannerFiles, in.key(), walk, overlay, sites);
                if (hosted != null) {
                    log.accept("planner files: " + plannerFiles + "'s, of the same walker file, overlay and sites");
                } else {
                    if (plannerFiles != null) {
                        log.accept("planner files: " + plannerFiles + " holds none of these inputs: made here");
                    }
                    hosted = PlannerFiles.make(
                            walkerTools, walk, overlay, sites, Files.createDirectory(scratch.resolve("hosted")));
                }
                hosted.forEach((part, file) -> files.put(PlannerFiles.path(in.key(), part), file));
            }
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
