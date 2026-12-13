package openrsc.mapbake;

import java.awt.image.BufferedImage;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.DirectoryStream;
import java.nio.file.FileVisitOption;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.time.Instant;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import java.util.zip.GZIPOutputStream;
import openrsc.bot.api.Nullable;
import openrsc.gamedata.DataViews;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.defs.NpcLocs;
import openrsc.gamedata.defs.SceneryLocs;
import openrsc.gamedata.geometry.HiddenArea;
import openrsc.gamedata.landscape.LandscapeSource;
import openrsc.gamedata.world.CollisionMap;
import openrsc.map.render.MapGeoJsonExporter;
import openrsc.map.render.MapPreview;
import openrsc.map.render.TerrainRenderer;
import openrsc.map.render.WallsRenderer;
import openrsc.map.render.WildernessBlank;
import openrsc.maprender.bake.AuxDataBaker;
import openrsc.maprender.bake.ComponentsBaker;
import openrsc.maprender.bake.DangerBaker;
import openrsc.maprender.bake.NavSnapshotBaker;
import openrsc.maprender.bake.ObjectPreviewBaker;
import openrsc.maprender.bake.SceneryAtlasBaker;
import openrsc.maprender.bake.TransportsBaker;
import openrsc.maprender.bake.WorldMeshExporter;
import tools.jackson.databind.JsonNode;

/**
 * Bakes a world's map into a {@link BakedTree}: the 2D floors of both audiences, the world data and items the pages
 * read, and, given a client cache, the 3D world and the scenery atlas. A bake of the same {@link Inputs} into a
 * directory that holds one already is skipped. The 3D world can be baked on its own ({@link #bake3d}) and copied into
 * any bake of the same {@link Inputs#hash3d}.
 */
public final class WorldBake {

    /**
     * What a bake is made from.
     *
     * @param key the bake's name in a host's URLs
     * @param realmConf the world's conf file; null for {@link WorldProfile#authentic()}
     * @param clientCache the client's {@code Cache} folder; null for a bake without the 3D world
     * @param landscapeFile an {@code .orsc} landscape in place of the world's own; null for its own
     * @param npcSpawns the world's NPC spawns in {@code NpcLocs.json}'s format, in index order, in place of its
     *     {@code NpcLocs}: those a server that spawns its NPCs its own way runs; null for its {@code NpcLocs}
     */
    public record Inputs(
            String key,
            ServerConf conf,
            @Nullable Path realmConf,
            @Nullable Path clientCache,
            @Nullable Path landscapeFile,
            @Nullable Path npcSpawns) {

        /** Inputs of a world whose NPCs spawn as its {@code NpcLocs} say. */
        public Inputs(
                String key,
                ServerConf conf,
                @Nullable Path realmConf,
                @Nullable Path clientCache,
                @Nullable Path landscapeFile) {
            this(key, conf, realmConf, clientCache, landscapeFile, null);
        }

        public WorldProfile world() throws IOException {
            return realmConf == null ? WorldProfile.authentic() : WorldProfile.fromConfFile(realmConf);
        }

        /** A hash of every file the bake reads, and of what it is asked for. */
        public String hash(boolean site) throws IOException {
            MessageDigest d = BakedTree.sha256();
            text(d, BakedTree.FORMAT);
            text(d, key);
            text(d, world().name());
            text(d, site ? "site" : "tree");
            file(d, realmConf);
            tree(d, conf.root());
            file(d, landscapeFile);
            file(d, npcSpawns);
            // A landscape named by a property in place of the world's own (LandscapeSource.resolve), when no file is.
            text(
                    d,
                    landscapeFile != null
                            ? ""
                            : setting(LandscapeSource.LANDSCAPE_PROPERTY, LandscapeSource.LANDSCAPE_ENV));
            text(d, System.getProperty(LandscapeSource.MAP_REV_PROPERTY, ""));
            if (clientCache != null) {
                tree(d, clientCache);
                d.update(ObjectPreviewBaker.tableJson());
            } else {
                text(d, "no client cache");
            }
            return BakedTree.hex(d);
        }

        /**
         * A hash of every file the 3D world of a bake reads, and of its format: what {@link #bake3d} bakes. The key
         * and the NPC spawns are not among them.
         *
         * @throws IllegalStateException when there is no client cache, so no 3D world
         */
        public String hash3d() throws IOException {
            if (clientCache == null) {
                throw new IllegalStateException(key + " has no client cache, so no 3D world");
            }
            MessageDigest d = BakedTree.sha256();
            text(d, WORLD3D_FORMAT);
            text(d, world().name());
            file(d, realmConf);
            tree(d, conf.root());
            file(d, landscapeFile);
            // The 3D world's manifest names the landscape file by its absolute path.
            text(
                    d,
                    landscapeFile == null
                            ? ""
                            : landscapeFile.toAbsolutePath().normalize().toString());
            text(
                    d,
                    landscapeFile != null
                            ? ""
                            : setting(LandscapeSource.LANDSCAPE_PROPERTY, LandscapeSource.LANDSCAPE_ENV));
            text(d, setting(LandscapeSource.MAP_REV_PROPERTY, LandscapeSource.MAP_REV_ENV));
            tree(d, clientCache);
            d.update(ObjectPreviewBaker.tableJson());
            return BakedTree.hex(d);
        }

        private static String setting(String property, String env) {
            String v = System.getProperty(property);
            if (v == null || v.isBlank()) {
                v = System.getenv(env);
            }
            return v == null || v.isBlank() ? "" : v.trim();
        }

        private static void text(MessageDigest d, String s) {
            d.update(s.getBytes(StandardCharsets.UTF_8));
            d.update((byte) 0);
        }

        private static void file(MessageDigest d, @Nullable Path f) throws IOException {
            if (f == null) {
                text(d, "none");
                return;
            }
            try (InputStream in = Files.newInputStream(f)) {
                byte[] buf = new byte[1 << 16];
                for (int n; (n = in.read(buf)) > 0; ) {
                    d.update(buf, 0, n);
                }
            }
            d.update((byte) 0);
        }

        private static void tree(MessageDigest d, Path dir) throws IOException {
            List<Path> files;
            try (Stream<Path> walk = Files.walk(dir, FileVisitOption.FOLLOW_LINKS)) {
                files = walk.filter(Files::isRegularFile).sorted().toList();
            }
            for (Path f : files) {
                text(d, dir.relativize(f).toString());
                file(d, f);
            }
        }
    }

    /**
     * The format of a {@link #bake3d} directory: its own layout's number, then the 3D world's and the scenery atlas's
     * formats.
     */
    public static final String WORLD3D_FORMAT = "1." + BakedTree.MESH_FORMAT + "." + BakedTree.SCENERY_ATLAS_FORMAT;

    /** The file in a {@link #bake3d} directory saying what it holds ({@link World3d}). */
    public static final String WORLD3D_INFO = "world3d.json";

    /** What a {@link #bake3d} directory holds: its format, its inputs' {@link Inputs#hash3d}, its world's name. */
    record World3d(String format, String hash3d, String world) {}

    private static final Pattern HASH_DIR = Pattern.compile("[0-9a-f]{" + BakedTree.HASH_CHARS + "}");

    /** The smallest file worth a gzipped copy, in bytes. */
    private static final int GZIP_MIN = 1024;

    private WorldBake() {}

    /** Whether {@code bakeDir} holds a bake of {@code in} of this code's format already. */
    public static boolean isCurrent(Path bakeDir, Inputs in) throws IOException {
        BakedTree.Info info = BakedTree.info(bakeDir);
        return info != null
                && BakedTree.FORMAT.equals(info.format())
                && info.inputs().equals(in.hash(false))
                && Files.isDirectory(bakeDir.resolve(info.hash()));
    }

    /**
     * Bakes {@code in} into {@code bakeDir}, unless it holds a bake of them already and {@code force} is false: the
     * files into a directory of their hash, then {@code bake.json} naming it. Every older bake there but the one it
     * replaces is deleted.
     */
    public static BakedTree.Info bake(Inputs in, Path bakeDir, boolean force, Consumer<String> log) throws Exception {
        return bake(in, bakeDir, force, null, log);
    }

    /**
     * {@link #bake(Inputs, Path, boolean, Consumer)}, its 3D world copied from {@code world3d}, a {@link #bake3d}
     * directory, in place of exported: the same files as a bake that exported them itself. Null exports it.
     *
     * @throws IOException when {@code world3d} holds no 3D world of {@code in} ({@link #isCurrent3d})
     * @throws IllegalStateException when {@code world3d} is given and {@code in} has no client cache
     */
    public static BakedTree.Info bake(
            Inputs in, Path bakeDir, boolean force, @Nullable Path world3d, Consumer<String> log) throws Exception {
        checkFormats();
        String inputs = in.hash(false);
        BakedTree.Info was = BakedTree.info(bakeDir);
        if (!force && isCurrent(bakeDir, in) && was != null) {
            log.accept("already baked: " + bakeDir + " holds " + was.hash() + " of these inputs (" + inputs + ")");
            return was;
        }
        Files.createDirectories(bakeDir);
        Path staging = bakeDir.resolve(".baking-" + ProcessHandle.current().pid() + "-" + System.nanoTime());
        try {
            boolean has3d = bakeFiles(in, world3d, staging, false, log);
            gzipCopies(staging.resolve("api"));
            String hash = BakedTree.hash(staging);
            Path files = bakeDir.resolve(hash);
            if (Files.isDirectory(files)) {
                deleteTree(staging);
            } else {
                Files.move(staging, files, StandardCopyOption.ATOMIC_MOVE);
            }
            BakedTree.Info info = new BakedTree.Info(
                    BakedTree.FORMAT,
                    hash,
                    in.key(),
                    in.world().name(),
                    in.realmConf() == null ? null : in.realmConf().getFileName().toString(),
                    inputs,
                    has3d,
                    Instant.now().toString());
            Path tmp = bakeDir.resolve(".bake.json-" + ProcessHandle.current().pid());
            Files.write(tmp, BakedTree.JSON.writerWithDefaultPrettyPrinter().writeValueAsBytes(info));
            Files.move(tmp, bakeDir.resolve(BakedTree.INFO), StandardCopyOption.ATOMIC_MOVE);
            prune(bakeDir, hash, was == null ? null : was.hash(), log);
            log.accept("baked " + bakeDir + "/" + hash + (has3d ? "" : " (2D only: no client cache)"));
            return info;
        } finally {
            if (Files.exists(staging)) {
                deleteTree(staging);
            }
        }
    }

    /**
     * Bakes {@code in} into a static site's {@code <site>/api/}, as a static host serves it to the 3D viewer: the
     * files of a {@link #bake} without the gzipped copies, and the route planner's data beside them ({@code api/nav/},
     * the danger, components and transports layers of each floor). Each part of {@code api/} the bake writes is
     * replaced whole.
     */
    public static void bakeSite(Inputs in, Path site, Consumer<String> log) throws Exception {
        bakeSite(in, site, null, log);
    }

    /**
     * {@link #bakeSite(Inputs, Path, Consumer)}, its 3D world copied from {@code world3d}, a {@link #bake3d}
     * directory, in place of exported. Null exports it.
     *
     * @throws IOException when {@code world3d} holds no 3D world of {@code in} ({@link #isCurrent3d})
     * @throws IllegalStateException when {@code world3d} is given and {@code in} has no client cache
     */
    public static void bakeSite(Inputs in, Path site, @Nullable Path world3d, Consumer<String> log) throws Exception {
        checkFormats();
        Files.createDirectories(site);
        Path staging = site.resolve(".baking-" + ProcessHandle.current().pid());
        try {
            bakeFiles(in, world3d, staging, true, log);
            Path api = site.resolve("api");
            Files.createDirectories(api);
            try (DirectoryStream<Path> parts = Files.newDirectoryStream(staging.resolve("api"))) {
                for (Path part : parts) {
                    Path into = api.resolve(part.getFileName().toString());
                    if (Files.exists(into)) {
                        deleteTree(into);
                    }
                    Files.move(part, into);
                }
            }
            log.accept("static site tree ready: " + api);
        } finally {
            if (Files.exists(staging)) {
                deleteTree(staging);
            }
        }
    }

    /**
     * Bakes the 3D world of {@code in} into {@code out}, replacing whatever it held: under {@code out/api/} the files a
     * bake's 3D world is ({@code world3d/}, {@code map/scenery-atlas.*}), as a bake writes them before it arranges
     * them for a host, and {@code out/}{@value #WORLD3D_INFO}.
     *
     * @throws IllegalStateException when {@code in} has no client cache
     */
    public static void bake3d(Inputs in, Path out, Consumer<String> log) throws Exception {
        checkFormats();
        String hash3d = in.hash3d();
        checkClientCache(in);
        WorldProfile world = in.world();
        log.accept("baking the 3D world of " + in.key() + ": world " + world.name() + ", client cache "
                + in.clientCache() + " (" + hash3d + ")");
        Path parent = out.toAbsolutePath().getParent();
        Files.createDirectories(parent);
        try (DirectoryStream<Path> ds = Files.newDirectoryStream(parent, ".baking3d-*")) {
            for (Path p : ds) {
                if (ProcessHandle.of(pid(p.getFileName().toString())).isEmpty()) {
                    deleteTree(p);
                    log.accept("deleted " + p);
                }
            }
        }
        Path staging = parent.resolve(".baking3d-" + ProcessHandle.current().pid() + "-" + System.nanoTime());
        try {
            try (LandscapeSource landscape = openLandscape(in, world)) {
                List<SceneryLocs.Loc> scenery =
                        ServerData.load(in.conf(), world, landscape).sceneryLocs();
                export3d(in, world, landscape, scenery, staging.resolve("api"), log);
            }
            Files.write(
                    staging.resolve(WORLD3D_INFO),
                    BakedTree.JSON
                            .writerWithDefaultPrettyPrinter()
                            .writeValueAsBytes(new World3d(WORLD3D_FORMAT, hash3d, world.name())));
            if (Files.exists(out, LinkOption.NOFOLLOW_LINKS)) {
                deleteTree(out);
            }
            Files.move(staging, out, StandardCopyOption.ATOMIC_MOVE);
            log.accept("baked the 3D world into " + out);
        } finally {
            if (Files.exists(staging)) {
                deleteTree(staging);
            }
        }
    }

    /**
     * Whether {@code dir} holds a {@link #bake3d} of {@code in}, of this code's format.
     *
     * @throws IllegalStateException when {@code in} has no client cache
     */
    public static boolean isCurrent3d(Path dir, Inputs in) throws IOException {
        World3d info = world3d(dir);
        return info != null
                && WORLD3D_FORMAT.equals(info.format())
                && in.hash3d().equals(info.hash3d())
                && Files.isDirectory(dir.resolve("api"));
    }

    private static @Nullable World3d world3d(Path dir) {
        try {
            return BakedTree.JSON.readValue(Files.readAllBytes(dir.resolve(WORLD3D_INFO)), World3d.class);
        } catch (IOException | RuntimeException e) {
            return null;
        }
    }

    private static void checkWorld3d(Inputs in, Path dir) throws IOException {
        if (!isCurrent3d(dir, in)) {
            World3d info = world3d(dir);
            String holds = info == null
                    ? "no 3D world (no readable " + WORLD3D_INFO + ")"
                    : "a 3D world of format " + info.format() + " and inputs " + info.hash3d()
                            + (Files.isDirectory(dir.resolve("api")) ? "" : " without its api/");
            throw new IOException(dir + " holds " + holds + ", and " + in.key() + "'s is of format " + WORLD3D_FORMAT
                    + " and inputs " + in.hash3d());
        }
    }

    private static void checkClientCache(Inputs in) throws IOException {
        if (in.clientCache() != null && !Files.isRegularFile(in.clientCache().resolve("video/library.orsc"))) {
            throw new IOException(in.clientCache() + " is not a client cache (no video/library.orsc)");
        }
    }

    private static void checkFormats() {
        if (BakedTree.MESH_FORMAT != WorldMeshExporter.FORMAT_VERSION
                || BakedTree.SCENERY_ATLAS_FORMAT != SceneryAtlasBaker.VERSION) {
            throw new IllegalStateException("BakedTree's MESH_FORMAT and SCENERY_ATLAS_FORMAT are "
                    + BakedTree.MESH_FORMAT + " and " + BakedTree.SCENERY_ATLAS_FORMAT + ", the bakers' "
                    + WorldMeshExporter.FORMAT_VERSION + " and " + SceneryAtlasBaker.VERSION);
        }
    }

    /** Bakes every file under {@code root}/api; whether the 3D world is among them. */
    private static boolean bakeFiles(Inputs in, @Nullable Path world3d, Path root, boolean site, Consumer<String> log)
            throws Exception {
        WorldProfile world = in.world();
        ServerConf conf = in.conf();
        Path api = root.resolve("api");
        log.accept("baking " + in.key() + ": world " + world.name() + ", server data " + conf.root()
                + (in.landscapeFile() != null ? ", landscape " + in.landscapeFile() : "")
                + (in.clientCache() != null ? ", client cache " + in.clientCache() : ", no client cache")
                + (world3d != null ? ", 3D world " + world3d : ""));
        boolean has3d = in.clientCache() != null;
        checkClientCache(in);
        if (world3d != null) {
            checkWorld3d(in, world3d);
        }
        try (LandscapeSource landscape = openLandscape(in, world)) {
            ServerData data = spawned(in, ServerData.load(conf, world, landscape));
            floors(data, api, log);
            worldData(conf, world, data, api, log);
            transports(data, api, log);
            if (world3d != null) {
                copyTree(world3d.resolve("api"), api);
                // Checked again: a bake3d may have replaced it during the 2D bake.
                checkWorld3d(in, world3d);
                log.accept("3D world copied from " + world3d);
            } else if (has3d) {
                export3d(in, world, landscape, data.sceneryLocs(), api, log);
            }
            if (has3d) {
                arrangeMesh(api.resolve("world3d"), site);
            }
            if (site) {
                NavSnapshotBaker.export(conf, data, root);
                DangerBaker.export(data, root);
                ComponentsBaker.export(data, root);
                TransportsBaker.export(data, root);
            }
        }
        return has3d;
    }

    /** The world {@code in} names, as the bake reads it: on its landscape, with its NPC spawns. */
    public static ServerData serverData(Inputs in) throws IOException {
        WorldProfile world = in.world();
        try (LandscapeSource landscape = openLandscape(in, world)) {
            return spawned(in, ServerData.load(in.conf(), world, landscape));
        }
    }

    /** {@code data} with {@code in}'s NPC spawns, when it names a file of them; else {@code data} as it is. */
    public static ServerData spawned(Inputs in, ServerData data) throws IOException {
        return in.npcSpawns() == null ? data : data.withNpcLocs(NpcLocs.load(in.npcSpawns()));
    }

    private static LandscapeSource openLandscape(Inputs in, WorldProfile world) throws IOException {
        return in.landscapeFile() != null
                ? LandscapeSource.fromOrsc(in.landscapeFile())
                : LandscapeSource.resolve(in.conf(), world);
    }

    /** {@code map/floors} and each floor's layers in both image sets ({@link BakedTree#floorFile}). */
    private static void floors(ServerData data, Path api, Consumer<String> log) throws IOException {
        Files.createDirectories(api.resolve("map/floor"));
        List<Integer> floors = new ArrayList<>();
        for (int f = 0; f < CollisionMap.FLOOR_COUNT; f++) {
            floors.add(f);
        }
        write(
                api.resolve("map/floors"),
                new Floors(
                        floors,
                        CollisionMap.WIDTH,
                        CollisionMap.FLOOR_HEIGHT,
                        List.of(BakedTree.PUBLIC_SET),
                        HiddenArea.DRAWN,
                        FloorTilesInfo.of(CollisionMap.WIDTH, CollisionMap.FLOOR_HEIGHT)));
        Path root = api.getParent();
        CollisionMap cm = data.collisionMap();
        for (int f = 0; f < CollisionMap.FLOOR_COUNT; f++) {
            BufferedImage terrain = TerrainRenderer.render(f, cm, data.tileDefs(), false, 1);
            // The terrain is the same for both: the page draws the hidden rectangle over it, cleared where a viewer's
            // own characters see.
            byte[] terrainPng = MapPreview.png(terrain);
            Files.write(root.resolve(BakedTree.floorFile(f, ".png", null)), terrainPng);
            Files.write(root.resolve(BakedTree.floorFile(f, ".png", BakedTree.PUBLIC_SET)), terrainPng);
            FloorTiles.write(
                    terrain, List.of(tilesOf(root, f, ".png", null), tilesOf(root, f, ".png", BakedTree.PUBLIC_SET)));
            for (var part : List.of(WallsRenderer.Part.FILL, WallsRenderer.Part.LINES)) {
                String name = part == WallsRenderer.Part.FILL ? ".walls-fill.png" : ".walls-lines.png";
                BufferedImage walls = WallsRenderer.render(f, cm, part, 1);
                byte[] png = MapPreview.png(walls);
                Files.write(root.resolve(BakedTree.floorFile(f, name, null)), png);
                Files.write(root.resolve(BakedTree.floorFile(f, name, BakedTree.PUBLIC_SET)), png);
                FloorTiles.write(
                        walls, List.of(tilesOf(root, f, name, null), tilesOf(root, f, name, BakedTree.PUBLIC_SET)));
            }
            JsonNode geo = MapGeoJsonExporter.buildFloor(
                    f,
                    data.boundaryLocs(),
                    data.doorDefs(),
                    data.sceneryLocs(),
                    data.objectDefs(),
                    List.of(),
                    data.npcLocs(),
                    data.npcDefs(),
                    data);
            write(root.resolve(BakedTree.floorFile(f, ".geojson", null)), geo);
            write(
                    root.resolve(BakedTree.floorFile(f, ".geojson", BakedTree.PUBLIC_SET)),
                    WildernessBlank.features(geo));
        }
        log.accept("2D floors: " + CollisionMap.FLOOR_COUNT + " floors, the staff's set and the public's");
    }

    private static Path tilesOf(Path root, int f, String part, @Nullable String set) {
        return root.resolve(FloorTiles.dir(BakedTree.floorFile(f, part, set)));
    }

    /**
     * The 2D map's dimensions: its floors, each one's width and height in tiles, the image sets its floors come in
     * besides the staff's, the tiles the public map draws as hidden on every floor ({@link HiddenArea#DRAWN}), and how
     * each floor image is also cut into tiles.
     */
    public record Floors(
            List<Integer> floors,
            int width,
            int floorHeight,
            List<String> imageSets,
            HiddenArea.Tiles hidden,
            FloorTilesInfo tiles) {}

    /**
     * How every floor image is cut ({@link FloorTiles}): a tile's side in pixels, and by image part ({@code terrain},
     * {@code walls-fill}, {@code walls-lines}) its pixels per map tile at level 0 and its count of levels.
     */
    public record FloorTilesInfo(int px, Map<String, Integer> pxPerTile, Map<String, Integer> levels) {
        static FloorTilesInfo of(int width, int height) {
            Map<String, Integer> scale = new LinkedHashMap<>();
            scale.put("terrain", TerrainRenderer.SCALE);
            scale.put("walls-fill", WallsRenderer.SCALE);
            scale.put("walls-lines", WallsRenderer.LINES_SCALE);
            Map<String, Integer> levels = new LinkedHashMap<>();
            scale.forEach((part, s) -> levels.put(part, FloorTiles.levels(width * s, height * s)));
            return new FloorTilesInfo(FloorTiles.PX, scale, levels);
        }
    }

    /** {@code world/}'s scenery, boundaries, NPC spawns, NPC defs and drops, and wearables, and {@code items/}. */
    private static void worldData(ServerConf conf, WorldProfile world, ServerData data, Path api, Consumer<String> log)
            throws IOException {
        Path w = Files.createDirectories(api.resolve("world"));
        write(w.resolve("scenery.json"), DataViews.scenery(data.sceneryLocs()));
        write(w.resolve("boundaries.json"), DataViews.boundaries(data.boundaryLocs()));
        write(w.resolve("npc-spawns.json"), DataViews.spawns(data.npcLocs(), data.npcDefs()));
        write(w.resolve("npc-defs.json"), DataViews.npcDefs(data.npcDefs(), DataViews.npcRespawnScale(conf, world)));
        write(w.resolve("wearables.json"), DataViews.wearables(data.itemDefs()));
        AuxDataBaker.writeDrops(world, data.itemDefs(), w, log);
        Path items = Files.createDirectories(api.resolve("items"));
        write(items.resolve("defs"), ItemViews.names(data.itemDefs()));
        write(items.resolve("defs-full"), ItemViews.full(data.itemDefs(), data::affectedTypes));
        log.accept("world data: " + data.sceneryLocs().size() + " scenery, "
                + data.npcLocs().size() + " NPC spawns, " + data.itemDefs().size() + " items");
    }

    /** {@code map/transports.json}, the transports anyone is shown ({@link PublicTransports}). */
    private static void transports(ServerData data, Path api, Consumer<String> log) throws IOException {
        PublicTransports.File file = PublicTransports.of(data);
        write(api.resolve("map/transports.json"), file);
        log.accept("transports: " + file.places().size() + " places");
    }

    /** Arranges the mesh bake for the pages: a static site loses the TrueType face, which the 3D viewer never loads. */
    private static void arrangeMesh(Path mesh, boolean site) throws IOException {
        if (site) {
            Files.deleteIfExists(mesh.resolve("font-h12b.ttf"));
        }
    }

    /** The 3D world's files under {@code api}: the mesh, the scenery atlas, the object previews. */
    private static void export3d(
            Inputs in,
            WorldProfile world,
            LandscapeSource landscape,
            List<SceneryLocs.Loc> scenery,
            Path api,
            Consumer<String> log)
            throws Exception {
        Path mesh = api.resolve("world3d");
        String cache = in.clientCache().toString();
        WorldMeshExporter.export(cache, mesh.toFile(), log, in.conf(), world, landscape, in.landscapeFile());
        sceneryAtlas(in.clientCache(), scenery, api.resolve("map"), log);
        ObjectPreviewBaker.export(cache, mesh.toFile(), log);
    }

    private static void copyTree(Path from, Path to) throws IOException {
        List<Path> files;
        try (Stream<Path> walk = Files.walk(from)) {
            files = walk.filter(Files::isRegularFile).toList();
        }
        for (Path f : files) {
            Path into = to.resolve(from.relativize(f).toString());
            Files.createDirectories(into.getParent());
            Files.copy(f, into);
        }
    }

    private static void sceneryAtlas(Path cache, List<SceneryLocs.Loc> scenery, Path map, Consumer<String> log)
            throws IOException {
        Path work = map.resolve(".scenery-atlas");
        SceneryAtlasBaker.bake(cache.toString(), scenery, work);
        if (!SceneryAtlasBaker.isBaked(work)) {
            throw new IOException("the scenery atlas was not baked");
        }
        Files.move(SceneryAtlasBaker.atlasPng(work), map.resolve("scenery-atlas.png"));
        Files.move(SceneryAtlasBaker.atlasJson(work), map.resolve("scenery-atlas.json"));
        deleteTree(work);
        log.accept("scenery atlas ok");
    }

    /** A {@code <name>.gz} beside each text file of {@link #GZIP_MIN} bytes or more. */
    private static void gzipCopies(Path dir) throws IOException {
        List<Path> files;
        try (Stream<Path> walk = Files.walk(dir)) {
            files = walk.filter(Files::isRegularFile).toList();
        }
        for (Path f : files) {
            String name = f.getFileName().toString();
            if (!BakedTree.compressible(name) || Files.size(f) < GZIP_MIN) {
                continue;
            }
            try (OutputStream out = new GZIPOutputStream(Files.newOutputStream(f.resolveSibling(name + ".gz")))) {
                Files.copy(f, out);
            }
        }
    }

    /** Deletes every bake under {@code bakeDir} but {@code keep} and {@code previous}, and any unfinished one. */
    private static void prune(Path bakeDir, String keep, @Nullable String previous, Consumer<String> log)
            throws IOException {
        try (DirectoryStream<Path> ds = Files.newDirectoryStream(bakeDir)) {
            for (Path p : ds) {
                String name = p.getFileName().toString();
                boolean old = HASH_DIR.matcher(name).matches() && !name.equals(keep) && !name.equals(previous);
                boolean unfinished = name.startsWith(".baking-")
                        && !ProcessHandle.of(pid(name)).isPresent();
                if (Files.isDirectory(p) && (old || unfinished)) {
                    deleteTree(p);
                    log.accept("deleted " + p);
                }
            }
        }
    }

    private static long pid(String staging) {
        try {
            return Long.parseLong(staging.split("-")[1]);
        } catch (RuntimeException e) {
            return -1;
        }
    }

    private static void write(Path file, Object value) throws IOException {
        Files.write(file, BakedTree.JSON.writeValueAsBytes(value));
    }

    static void deleteTree(Path dir) throws IOException {
        try (Stream<Path> walk = Files.walk(dir)) {
            for (Path p : walk.sorted(Comparator.reverseOrder()).toList()) {
                Files.delete(p);
            }
        }
    }
}
