package openrsc.maprender.bake;

import java.awt.image.BufferedImage;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.function.Consumer;
import java.util.function.IntFunction;
import openrsc.bot.render.WorldRenderer;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.defs.BoundaryLocs;
import openrsc.gamedata.defs.SceneryLocs;
import openrsc.gamedata.geometry.HiddenArea;
import openrsc.gamedata.landscape.LandscapeSource;
import orsc.graphics.three.MeshExporter;
import orsc.graphics.three.RegionExporter;
import tools.jackson.databind.JsonNode;

/**
 * Bakes the landscape into binary mesh cells, with the model library, door library and sprite
 * atlases beside them, and last {@code manifest.json}, which lists the cells.
 *
 * <p>A cell is the 48 by 48 tile interior (local tiles 24 to 71) of a 96 by 96 tile load centred on
 * the corner of sectors {@code (a, b)}; loads overlap, one sector apart. The interior is what the
 * engine builds completely: it makes terrain only for local tiles 0 to 94, and lights each vertex
 * from the faces around it.
 *
 * <p>Every ground-floor cell of the range is baked, since the engine draws a sector the landscape
 * lacks as water there; on the other floors it draws nothing for one, so a cell with none of its
 * four sectors is left out.
 *
 * <p>A cell file is big-endian: u32 {@code 0x52534333}; u16 format 4; u8 plane; u8 kind; i32 origin x and z, in
 * landscape tiles; u16 group count; per group i16 texture ({@code -1} for none), i32 vertex count n (at most
 * 65536), i32 index count m, then the columns: x, y and z in engine units (128 to a tile) from the origin, n
 * shades, n times r, g, b, for a texture u and v (times 512), and the m vertex indices, three to a triangle. Each
 * distinct vertex is stored once. A column of 16-bit values is stored as each value's difference from the one
 * before it (from 0 for the first, wrapping at 16 bits), zigzagged ({@code (d << 1) ^ (d >> 15)}), as n high bytes
 * and then n low bytes: neighbouring vertices are alike, so the differences are small and compress well. A terrain
 * cell ends with u16 grid size g and g times g bytes: the ground height at each tile corner divided by 3, x-major,
 * unflattened where the mesh lowers a bridge's tile to the water.
 *
 * <p>The cell files are not written one by one: each plane's are packed by {@link MeshBundles} into
 * {@code bundle/f<plane>_<part>.bin}, which the manifest's {@code bundles} lists.
 *
 * <p>Beside them, the {@link OccluderField} over the hidden area ({@link HiddenArea#DRAWN}), which the clouds over it
 * fade into.
 */
public final class WorldMeshExporter {

    /** {@code botX0, botZ0} is the cell's first tile in server coordinates; {@code kinds} the files written. */
    private record Cell(int a, int b, int plane, int botX0, int botZ0, List<String> kinds) {}

    /**
     * One bundle file, {@code bundle/<file>}, of {@code plane}'s cells in sector rows {@code bMin} to {@code bMax};
     * {@code bytes} as stored (gzipped), {@code rawBytes} unpacked.
     */
    private record Bundle(int plane, String file, int bMin, int bMax, int cells, int bytes, int rawBytes) {}

    private record Manifest(
            int version,
            String world,
            String landscapeFile,
            long baked,
            int cellTiles,
            int unitsPerTile,
            int textures,
            int botXTiles,
            int botZTiles,
            List<Cell> cells,
            List<Bundle> bundles) {}

    /**
     * The format the manifest records. {@link #bakeIsCurrent} compares only this number, so it must
     * change whenever what the bake writes does.
     */
    public static final int FORMAT_VERSION = 30;

    /** The world of a manifest that names none. */
    private static final String UNSTAMPED_WORLD = WorldProfile.authentic().name();

    /**
     * Whether {@code outDir} holds a finished bake of this format for {@code world}, made on
     * {@code landscapeFile} ({@code null} for the world's own landscape). Only the manifest is read:
     * {@link #export} deletes it first and writes it last. Any read failure answers {@code false}.
     */
    public static boolean bakeIsCurrent(Path outDir, WorldProfile world, Path landscapeFile) {
        try {
            Path mf = outDir.resolve("manifest.json");
            if (!Files.isRegularFile(mf)) {
                return false;
            }
            JsonNode manifest = BakeJson.MAPPER.readTree(Files.readAllBytes(mf));
            if (manifest.path("version").asInt(-1) != FORMAT_VERSION) {
                return false;
            }
            String bakedWorld = string(manifest.path("world"));
            return (bakedWorld != null ? bakedWorld : UNSTAMPED_WORLD).equals(world.name())
                    && Objects.equals(string(manifest.path("landscapeFile")), stamp(landscapeFile));
        } catch (IOException | RuntimeException e) {
            return false;
        }
    }

    /** The world {@code outDir}'s finished bake is of, or {@code null} when it holds none. */
    public static String bakedWorld(Path outDir) throws IOException {
        Path mf = outDir.resolve("manifest.json");
        if (!Files.isRegularFile(mf)) {
            return null;
        }
        String world = string(BakeJson.MAPPER.readTree(Files.readAllBytes(mf)).path("world"));
        return world != null ? world : UNSTAMPED_WORLD;
    }

    private static String string(JsonNode node) {
        return node.isNull() || node.isMissingNode() ? null : node.asString();
    }

    private static String stamp(Path landscapeFile) {
        return landscapeFile == null
                ? null
                : landscapeFile.toAbsolutePath().normalize().toString();
    }

    private static final String PLAYER_LAYERS = "player-layers";

    // Kind 3 is never written: the viewer places scenery from the model library. Kinds 4 to 7 are
    // the walls and roofs of floors 1 and 2 as the ground floor's load builds them, at their height.
    private static final String[] KIND_NAMES = {
        "terrain", "walls", "roofs", "scenery", "walls1", "roofs1", "walls2", "roofs2"
    };

    // The sector range the bake covers, inclusive.
    private static final int SEC_X_MIN = 48;

    private static final int SEC_X_MAX = 68;
    private static final int SEC_Y_MIN = 37;
    private static final int SEC_Y_MAX = 57;

    /** Rebakes only the mesh: {@code WorldMeshExporter [outDir] [clientCacheDir]}. */
    public static void main(String[] args) throws Exception {
        String cacheDir = args.length > 1 ? args[1] : "../../openrsc/Client_Base/Cache";
        File outDir = new File(args.length > 0 ? args[0] : "/tmp/world-mesh");
        export(cacheDir, outDir, System.out::println);
    }

    /** Bakes the world {@link WorldProfile#resolve} selects. */
    public static void export(String cacheDir, File outDir, Consumer<String> log) throws Exception {
        export(cacheDir, outDir, log, WorldProfile.resolve(ServerConf.resolve()));
    }

    /**
     * Bakes {@code world} on the landscape {@code LandscapeSource.resolve} picks. The manifest records
     * no landscape file, even when a property names one.
     */
    public static void export(String cacheDir, File outDir, Consumer<String> log, WorldProfile world) throws Exception {
        var conf = ServerConf.resolve();
        try (LandscapeSource landscape = LandscapeSource.resolve(conf, world)) {
            export(cacheDir, outDir, log, conf, world, landscape, null);
        }
    }

    /**
     * Bakes {@code world} on {@code landscape}.
     *
     * @param landscapeFile the file {@code landscape} was opened from when it is not the world's own,
     *     else {@code null}; the manifest records it for {@link #bakeIsCurrent}
     */
    public static void export(
            String cacheDir,
            File outDir,
            Consumer<String> log,
            ServerConf conf,
            WorldProfile world,
            LandscapeSource landscape,
            Path landscapeFile)
            throws Exception {
        export(cacheDir, outDir, log, conf, world, landscape, landscapeFile, Map.of());
    }

    /**
     * Bakes {@code world} on {@code landscape}, and each of {@code sets}' item, NPC and player layer atlases into the
     * directory it maps to, laid out as in {@code outDir}; a sprite any of them wants is drawn once. Object previews
     * are {@link ObjectPreviewBaker}'s.
     *
     * @param landscapeFile the file {@code landscape} was opened from when it is not the world's own,
     *     else {@code null}; the manifest records it for {@link #bakeIsCurrent}
     */
    public static void export(
            String cacheDir,
            File outDir,
            Consumer<String> log,
            ServerConf conf,
            WorldProfile world,
            LandscapeSource landscape,
            Path landscapeFile,
            Map<SpriteSet, Path> sets)
            throws Exception {
        outDir.mkdirs();
        Files.deleteIfExists(outDir.toPath().resolve("manifest.json"));
        // Loose cell files another format left here: nothing reads them, and they are most of a bake's size.
        try (var old = Files.newDirectoryStream(outDir.toPath(), "c_p*.bin")) {
            for (Path p : old) {
                Files.delete(p);
            }
        }
        log.accept("world: " + world);
        List<SceneryLocs.Loc> scenery = new ArrayList<>();
        for (var p : world.sceneryLocs(conf)) {
            scenery.addAll(SceneryLocs.load(p));
        }
        List<BoundaryLocs.Loc> boundaries = new ArrayList<>();
        for (var p : world.boundaryLocs(conf)) {
            boundaries.addAll(BoundaryLocs.load(p));
        }

        log.accept("terrain source: " + landscape.describe());
        export(cacheDir, outDir, log, world, stamp(landscapeFile), landscape, scenery, boundaries, sets);
    }

    private static void export(
            String cacheDir,
            File outDir,
            Consumer<String> log,
            WorldProfile world,
            String landscapeFile,
            LandscapeSource landscape,
            List<SceneryLocs.Loc> scenery,
            List<BoundaryLocs.Loc> boundaries,
            Map<SpriteSet, Path> sets)
            throws Exception {
        WorldRenderer r = new WorldRenderer(cacheDir, 512, 512);
        LandscapeSectorProvider provider = new LandscapeSectorProvider(landscape);
        provider.stripBoundaries(boundaries);
        r.setSectorProvider(provider);
        ObjectLibExporter.registerAnimModels(r.defs());
        r.loadModels();
        int textures = r.dumpTextures(new File(outDir, "tex"));
        IntFunction<BufferedImage> textureImages =
                OccluderField.readTextures(new File(outDir, "tex").toPath(), textures);
        int textureSide = TexturePack.pack(new File(outDir, "tex"), textures, new File(outDir, "tex.png"));
        log.accept("textures: " + textures + " layers of " + textureSide + "px in tex.png");

        r.loadRegion(51 * 48 + 23, 50 * 48 + 23, 0);
        ObjectLibExporter.export(r, outDir, log);
        DoorLibExporter.export(r.defs(), boundaries, outDir, log);
        List<Sheet> npcs = new ArrayList<>(List.of(Sheet.all(outDir.toPath())));
        List<Sheet> items = new ArrayList<>(npcs);
        List<Sheet> anims = new ArrayList<>(List.of(Sheet.all(outDir.toPath().resolve(PLAYER_LAYERS))));
        sets.forEach((set, dir) -> {
            npcs.add(new Sheet(dir, set.npcs()::contains));
            items.add(new Sheet(dir, set.items()::contains));
            anims.add(new Sheet(dir.resolve(PLAYER_LAYERS), set.anims()::contains));
        });
        NpcSpriteAtlasBaker.export(r.defs(), npcs, log);
        ItemSpriteAtlasBaker.export(r.defs(), items, log);
        FontAtlasBaker.export(cacheDir, outDir, log);
        PlayerLayerAtlasBaker.export(r.defs(), anims, log);

        List<Cell> manifestCells = new ArrayList<>();
        List<Bundle> bundles = new ArrayList<>();
        Path bundleDir = outDir.toPath().resolve("bundle");
        Files.createDirectories(bundleDir);
        try (var old = Files.newDirectoryStream(bundleDir, "f*_*.bin")) {
            for (Path p : old) {
                Files.delete(p);
            }
        }
        long totalBytes = 0;
        int cells = 0;

        final int WIN_MIN = 24;
        final int WIN_MAX = 72;
        for (int plane = 0; plane <= 3; plane++) {
            List<MeshBundles.Entry> planeEntries = new ArrayList<>();
            for (int a = SEC_X_MIN; a <= SEC_X_MAX + 1; a++) {
                for (int b = SEC_Y_MIN; b <= SEC_Y_MAX + 1; b++) {
                    if (plane != 0 && !cellHasSectors(landscape, plane, a, b)) {
                        continue;
                    }
                    try {
                        // Terrain from a load with every boundary in place; see setStripping.
                        provider.setStripping(false);
                        r.loadRegion(a * 48 + 23, b * 48 + 23, plane);
                    } catch (RuntimeException e) {
                        log.accept("cell p" + plane + " " + a + "," + b + " load failed: " + e);
                        continue;
                    }

                    int loadBotX0 = (a - 49) * 48;
                    int loadBotZ0 = (b - 38) * 48;
                    int botX0 = loadBotX0 + WIN_MIN;
                    int botZ0 = loadBotZ0 + WIN_MIN;

                    // Placed before the terrain is exported, since placing an object shades the terrain
                    // round its footprint, objects just outside the window included.
                    for (SceneryLocs.Loc loc : scenery) {
                        int y = loc.pos().y();
                        if (y / 944 != plane) {
                            continue;
                        }
                        int lx = loc.pos().x() - loadBotX0;
                        int lz = (y % 944) - loadBotZ0;
                        if (lx < 0 || lx >= 96 || lz < 0 || lz >= 96) {
                            continue;
                        }
                        r.world().registerObjectDir(lx, lz, loc.direction());
                        r.world().addGameObject_UpdateCollisionMap(lx, lz, loc.id(), false);
                    }

                    MeshExporter[] byKind = new MeshExporter[KIND_NAMES.length];
                    for (int k = 0; k < byKind.length; k++) {
                        byKind[k] = new MeshExporter();
                        if (k == 3) {
                            byKind[k].setOrigin(WIN_MIN * 128, WIN_MIN * 128);
                        } else {
                            byKind[k].setWindow(WIN_MIN * 128, WIN_MIN * 128, WIN_MAX * 128, WIN_MAX * 128);
                        }
                    }
                    byKind[0].setDropVoidFills(true);
                    RegionExporter.exportTerrain(r.world(), byKind[0]);

                    final int GRID = WIN_MAX - WIN_MIN + 1;
                    byte[] elevGrid = new byte[GRID * GRID];
                    for (int i = 0; i < GRID; i++) {
                        for (int j = 0; j < GRID; j++) {
                            elevGrid[i * GRID + j] = (byte) (r.elevation((WIN_MIN + i) * 128, (WIN_MIN + j) * 128) / 3);
                        }
                    }

                    try {
                        provider.setStripping(true);
                        r.loadRegion(a * 48 + 23, b * 48 + 23, plane);
                    } catch (RuntimeException e) {
                        log.accept("cell p" + plane + " " + a + "," + b + " wall pass failed: " + e);
                        continue;
                    }
                    RegionExporter.exportWalls(r.world(), byKind[1], plane);
                    RegionExporter.exportRoofs(r.world(), byKind[2], plane);
                    if (plane == 0) {
                        RegionExporter.exportWalls(r.world(), byKind[4], 1);
                        RegionExporter.exportRoofs(r.world(), byKind[5], 1);
                        RegionExporter.exportWalls(r.world(), byKind[6], 2);
                        RegionExporter.exportRoofs(r.world(), byKind[7], 2);
                    }

                    List<String> kinds = new ArrayList<>();
                    for (int kind = 0; kind < byKind.length; kind++) {
                        byte[] bin = encodeCell(
                                byKind[kind],
                                plane,
                                kind,
                                (a - 1) * 48 + WIN_MIN,
                                (b - 1) * 48 + WIN_MIN,
                                kind == 0 ? elevGrid : null,
                                GRID);
                        if (bin == null) {
                            continue;
                        }
                        planeEntries.add(new MeshBundles.Entry(a, b, kind, bin));
                        totalBytes += bin.length;
                        kinds.add(KIND_NAMES[kind]);
                    }
                    if (!kinds.isEmpty()) {
                        manifestCells.add(new Cell(a, b, plane, botX0, botZ0, kinds));
                        cells++;
                    }
                }
            }
            List<MeshBundles.Part> parts = MeshBundles.pack(planeEntries);
            for (int i = 0; i < parts.size(); i++) {
                MeshBundles.Part part = parts.get(i);
                String file = "f" + plane + "_" + i + ".bin";
                Files.write(bundleDir.resolve(file), part.gzipped());
                bundles.add(new Bundle(
                        plane, file, part.bMin(), part.bMax(), part.entries(), part.gzipped().length, part.rawBytes()));
            }
            log.accept("plane " + plane + " done (" + cells + " cells so far, " + (totalBytes / 1024 / 1024) + " MB, "
                    + parts.size() + " bundles)");
        }

        OccluderField occluders = new OccluderField(HiddenArea.DRAWN);
        occluders.bake(r, provider, landscape, scenery, textureImages, log);
        occluders.write(outDir.toPath());

        BakeJson.MAPPER.writeValue(
                new File(outDir, "manifest.json"),
                new Manifest(
                        FORMAT_VERSION,
                        world.name(),
                        landscapeFile,
                        System.currentTimeMillis(),
                        48,
                        128,
                        textures,
                        (SEC_X_MAX - SEC_X_MIN + 1) * 48,
                        (SEC_Y_MAX - SEC_Y_MIN + 1) * 48,
                        manifestCells,
                        bundles));
        log.accept("world mesh export complete: " + cells + " cells, " + (totalBytes / 1024 / 1024) + " MB, " + textures
                + " textures -> " + outDir);
    }

    private static boolean cellHasSectors(LandscapeSource landscape, int plane, int a, int b) {
        for (int dx = -1; dx <= 0; dx++) {
            for (int dy = -1; dy <= 0; dy++) {
                if (landscape.exists(plane, a + dx, b + dy)) {
                    return true;
                }
            }
        }
        return false;
    }

    private static byte[] encodeCell(
            MeshExporter ex, int plane, int kind, int originTileX, int originTileZ, byte[] elevGrid, int gridDim)
            throws IOException {
        List<MeshExporter.Group> groups = new ArrayList<>();
        for (MeshExporter.Group g : ex.groups()) {
            if (!g.positions.isEmpty()) {
                groups.add(g);
            }
        }
        if (groups.isEmpty() && elevGrid == null) {
            return null;
        }
        ByteArrayOutputStream bos = new ByteArrayOutputStream(1 << 20);
        DataOutputStream out = new DataOutputStream(bos);
        out.writeInt(0x52534333);
        out.writeShort(4);
        out.writeByte(plane);
        out.writeByte(kind);
        out.writeInt(originTileX);
        out.writeInt(originTileZ);
        out.writeShort(groups.size());
        for (MeshExporter.Group g : groups) {
            writeIndexedGroup(out, g);
        }
        if (kind == 0 && elevGrid != null) {
            out.writeShort(gridDim);
            out.write(elevGrid);
        }
        out.flush();
        return bos.toByteArray();
    }

    /** A vertex as the file stores it, so vertices that would write the same bytes are one. */
    private record Vertex(int x, int y, int z, int shade, int r, int g, int b, int u, int v) {}

    private static void writeIndexedGroup(DataOutputStream out, MeshExporter.Group g) throws IOException {
        boolean textured = g.texture >= 0;
        Map<Vertex, Integer> index = new HashMap<>();
        List<Vertex> unique = new ArrayList<>();
        int count = g.positions.size();
        int[] indices = new int[count];
        for (int i = 0; i < count; i++) {
            float[] p = g.positions.get(i);
            float[] c = g.bases.get(i);
            float[] uv = textured ? g.uvs.get(i) : null;
            Vertex v = new Vertex(
                    clampI16(Math.round(p[0])),
                    clampI16(Math.round(p[1])),
                    clampI16(Math.round(p[2])),
                    g.shades.get(i) & 0xff,
                    Math.round(c[0] * 255),
                    Math.round(c[1] * 255),
                    Math.round(c[2] * 255),
                    uv == null ? 0 : clampI16(Math.round(uv[0] * 512)),
                    uv == null ? 0 : clampI16(Math.round(uv[1] * 512)));
            indices[i] = index.computeIfAbsent(v, k -> {
                unique.add(k);
                return unique.size() - 1;
            });
        }
        int n = unique.size();
        if (n > 65536) {
            throw new IllegalStateException("a group of " + n + " vertices is past what 16-bit indices reach");
        }
        out.writeShort(g.texture);
        out.writeInt(n);
        out.writeInt(count);
        writeColumn(out, unique.stream().mapToInt(Vertex::x).toArray());
        writeColumn(out, unique.stream().mapToInt(Vertex::y).toArray());
        writeColumn(out, unique.stream().mapToInt(Vertex::z).toArray());
        for (Vertex v : unique) {
            out.writeByte(v.shade());
        }
        for (Vertex v : unique) {
            out.writeByte(v.r());
            out.writeByte(v.g());
            out.writeByte(v.b());
        }
        if (textured) {
            writeColumn(out, unique.stream().mapToInt(Vertex::u).toArray());
            writeColumn(out, unique.stream().mapToInt(Vertex::v).toArray());
        }
        writeColumn(out, indices);
    }

    /** 16-bit {@code values} as zigzagged differences, high bytes then low bytes; see the class comment. */
    private static void writeColumn(DataOutputStream out, int[] values) throws IOException {
        int[] zz = new int[values.length];
        int prev = 0;
        for (int i = 0; i < values.length; i++) {
            int d = (short) (values[i] - prev);
            zz[i] = ((d << 1) ^ (d >> 15)) & 0xffff;
            prev = values[i];
        }
        for (int z : zz) {
            out.writeByte(z >>> 8);
        }
        for (int z : zz) {
            out.writeByte(z);
        }
    }

    private static int clampI16(int v) {
        return Math.max(Short.MIN_VALUE, Math.min(Short.MAX_VALUE, v));
    }

    private WorldMeshExporter() {}
}
