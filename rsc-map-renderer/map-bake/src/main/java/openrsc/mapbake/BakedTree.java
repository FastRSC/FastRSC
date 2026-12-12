package openrsc.mapbake;

import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileVisitOption;
import java.nio.file.Files;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.List;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import openrsc.bot.api.Nullable;
import tools.jackson.core.JacksonException;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * A world's map, baked ahead of time by {@link MapBakeMain} into a bake directory, as the map's hosts serve it: every
 * file under {@code <bake dir>/<hash>/}, at the path the pages ask for it under an asset root ({@code api/world3d/…},
 * {@code api/map/…}, {@code api/world/…}, {@code api/items/…}), and {@code <bake dir>/bake.json} naming the current
 * {@code hash}, a hash of every one of those files. A host serves the files under a root of their hash, so what it
 * serves under one never changes; a new bake is a new hash directory beside the old, and {@code bake.json} moves to it
 * last, so a host still serving the old one keeps it until it restarts.
 *
 * <p>The 2D floors come in two image sets, which {@code api/map/floors} lists with the tiles the public map draws as
 * hidden ({@code HiddenArea.DRAWN}): {@code api/map/floor/<f>.png}, {@code .walls-fill.png},
 * {@code .walls-lines.png} and {@code .geojson}, the whole world, for staff ({@link #staffOnly}); and the
 * {@code public} set, the same names with {@code .public} before the extension, the same images with those tiles'
 * features left out ({@code openrsc.map.render.WildernessBlank}), for anyone. Each floor image is also cut
 * into a pyramid of tiles ({@link FloorTiles}), under {@code <image name>.tiles/}, staff's only where its image is;
 * {@code api/map/floors} says how ({@code WorldBake.FloorTilesInfo}). The transports,
 * {@code api/map/transports.json}, are one file for both ({@link PublicTransports}). A text file of a kilobyte or more
 * has a gzipped copy beside it, {@code <name>.gz}, for a host to send to a browser that takes gzip.
 *
 * <p>A 3D bake given extra sprite sheets ({@code WorldBake.Inputs.sheets}) holds each beside {@code api/}, in
 * {@code <name>/api/world3d/}: the item, NPC, object preview and player layer atlases of its ids alone, in the files
 * and formats of the realm's, and a {@code manifest.json} holding only the realm's {@code baked}, so a page whose asset
 * root is {@code <root>/<name>} loads them as it loads the realm's.
 *
 * <p>This class only reads a bake, with nothing of the bake's own libraries, so a host that only serves one needs
 * none of them.
 */
public final class BakedTree {

    /**
     * The layout of the files and what each holds, apart from the 3D world's and the scenery atlas's own formats: a
     * change to what any of the files holds (the 2D renderers, the GeoJSON, the world data) changes it, as the 3D
     * world's format changes with what its bake writes.
     */
    public static final int LAYOUT = 13;

    /** The 3D world's format, {@code WorldMeshExporter.FORMAT_VERSION}; the bake checks they are the same. */
    public static final int MESH_FORMAT = 30;

    /** The scenery atlas's, {@code SceneryAtlasBaker.VERSION}; the bake checks they are the same. */
    public static final int SCENERY_ATLAS_FORMAT = 4;

    /** The format of a bake this code reads: a bake of any other is stale. */
    public static final String FORMAT = LAYOUT + "." + MESH_FORMAT + "." + SCENERY_ATLAS_FORMAT;

    /** The file naming the current bake, in the bake directory. */
    public static final String INFO = "bake.json";

    /** How many hex characters of a hash a root carries. */
    static final int HASH_CHARS = 16;

    /** The floors every bake holds. */
    public static final int FLOORS = 4;

    /** The 2D floors' files of the staff's set, per floor {@code f}: {@code api/map/floor/<f>} and one of these. */
    static final List<String> FLOOR_FILES = List.of(".png", ".walls-fill.png", ".walls-lines.png", ".geojson");

    /** The image set the public is drawn, besides the staff's. */
    public static final String PUBLIC_SET = "public";

    private static final Pattern STAFF_ONLY =
            Pattern.compile("api/map/floor/[0-9]+\\.(png|walls-fill\\.png|walls-lines\\.png|geojson)(\\.gz)?"
                    + "|api/map/floor/[0-9]+(\\.walls-fill|\\.walls-lines)?\\.tiles/[0-9]+/[0-9]+_[0-9]+\\.png");

    static final ObjectMapper JSON = JsonMapper.builder().build();

    /**
     * What {@code bake.json} says of a bake.
     *
     * @param format {@link #FORMAT} of the code that baked it
     * @param hash a hash of every file of the bake, the name of its directory and of the root a host serves it under
     * @param key the bake's name in a host's URLs; the world's, unless the bake was given one
     * @param world the world profile's name
     * @param conf the realm conf it was baked from, its file name; null for a world named by a property
     * @param inputs a hash of everything it was baked from (the conf, the server data, the client cache, the landscape),
     *     which a bake of the same inputs skips on
     * @param has3d whether it holds the 3D world and the scenery atlas, which need a client cache
     * @param baked when it was baked, ISO-8601
     */
    public record Info(
            String format,
            String hash,
            String key,
            String world,
            @Nullable String conf,
            String inputs,
            boolean has3d,
            String baked) {}

    /** A bake directory that holds no bake a host can serve, and why. */
    public static final class Unusable extends Exception {
        public Unusable(String message) {
            super(message);
        }
    }

    private final Path dir;
    private final Info info;

    private BakedTree(Path dir, Info info) {
        this.dir = dir;
        this.info = info;
    }

    /** What {@code bakeDir}'s {@code bake.json} says; null when there is none or it cannot be read. */
    public static @Nullable Info info(Path bakeDir) {
        try {
            return JSON.readValue(Files.readAllBytes(bakeDir.resolve(INFO)), Info.class);
        } catch (IOException | JacksonException e) {
            return null;
        }
    }

    /**
     * The bake {@code bakeDir} names, checked as a host needs it: of this {@link #FORMAT}, its files all there (both
     * audiences' 2D floors, and the 3D world's manifest when it has one) and their hash the one it is named by. The
     * directory's links are followed once, here: a host keeps serving the directory it opened.
     *
     * @throws Unusable saying what is missing or wrong
     */
    public static BakedTree open(Path bakeDir) throws Unusable {
        Path real;
        try {
            real = bakeDir.toRealPath();
        } catch (IOException e) {
            throw new Unusable("there is no bake directory " + bakeDir);
        }
        Info info = info(real);
        if (info == null) {
            throw new Unusable(bakeDir + " holds no bake (no readable " + INFO + ")");
        }
        if (!FORMAT.equals(info.format())) {
            throw new Unusable(
                    bakeDir + " holds a bake of format " + info.format() + ", and this code reads " + FORMAT);
        }
        Path files = real.resolve(info.hash());
        List<String> missing = new ArrayList<>();
        for (String f : required(info.has3d())) {
            if (!Files.isRegularFile(files.resolve(f))) {
                missing.add(f);
            }
        }
        if (!missing.isEmpty()) {
            throw new Unusable(bakeDir + "'s bake " + info.hash() + " lacks " + String.join(", ", missing));
        }
        String hash;
        try {
            hash = hash(files);
        } catch (IOException | UncheckedIOException e) {
            throw new Unusable("cannot read " + files + ": " + e.getMessage());
        }
        if (!hash.equals(info.hash())) {
            throw new Unusable(bakeDir + "'s bake " + info.hash()
                    + " was changed after it was baked (its files hash to " + hash + ")");
        }
        return new BakedTree(files, info);
    }

    /** The files every bake holds, those of the 3D world too when {@code has3d}. */
    public static List<String> required(boolean has3d) {
        List<String> out = new ArrayList<>();
        out.add("api/map/floors");
        for (int f = 0; f < FLOORS; f++) {
            for (String part : FLOOR_FILES) {
                for (String set : Arrays.asList(null, PUBLIC_SET)) {
                    String file = floorFile(f, part, set);
                    out.add(file);
                    if (file.endsWith(".png")) {
                        out.add(FloorTiles.dir(file) + "/0/0_0.png");
                    }
                }
            }
        }
        out.addAll(List.of(
                "api/world/scenery.json",
                "api/world/boundaries.json",
                "api/world/npc-spawns.json",
                "api/world/npc-defs.json",
                "api/world/wearables.json",
                "api/map/transports.json",
                "api/items/defs",
                "api/items/defs-full"));
        if (has3d) {
            out.addAll(List.of(
                    "api/world3d/manifest.json",
                    "api/world3d/tex.png",
                    "api/world3d/sprites.png",
                    "api/world3d/sprites.json",
                    "api/world3d/object-previews.png",
                    "api/world3d/object-previews.json",
                    "api/map/scenery-atlas.png",
                    "api/map/scenery-atlas.json"));
        }
        return out;
    }

    /**
     * The file of floor {@code f}'s {@code part} ({@code .png}, {@code .walls-fill.png}, {@code .walls-lines.png} or
     * {@code .geojson}) in image set {@code set}; null for the staff's.
     */
    public static String floorFile(int f, String part, @Nullable String set) {
        if (set == null) {
            return "api/map/floor/" + f + part;
        }
        int dot = part.lastIndexOf('.');
        return "api/map/floor/" + f + part.substring(0, dot) + "." + set + part.substring(dot);
    }

    /**
     * Whether {@code path} (under the files' directory) is of the staff's 2D floors, a gzipped copy among them, which
     * only staff are sent.
     */
    public static boolean staffOnly(String path) {
        return STAFF_ONLY.matcher(path).matches();
    }

    /** The directory of the bake's files. */
    public Path files() {
        return dir;
    }

    public Info info() {
        return info;
    }

    public String hash() {
        return info.hash();
    }

    /**
     * The file at {@code path} (a path under the files' directory, {@code api/…}, without a leading {@code /}); null
     * for a path outside it, one naming a hidden file, or no file.
     */
    public @Nullable Path file(String path) {
        if (path.isEmpty() || path.startsWith("/") || path.contains("\\")) {
            return null;
        }
        for (String part : path.split("/", -1)) {
            if (part.isEmpty() || part.startsWith(".")) {
                return null;
            }
        }
        Path f = dir.resolve(path).normalize();
        return f.startsWith(dir) && Files.isRegularFile(f) ? f : null;
    }

    /** The type a file is served as, by its name. */
    public static String contentType(String path) {
        String name = path.substring(path.lastIndexOf('/') + 1);
        int dot = name.lastIndexOf('.');
        String ext = dot < 0 ? "" : name.substring(dot + 1);
        return switch (ext) {
            case "json", "" -> "application/json";
            case "geojson" -> "application/geo+json";
            case "png" -> "image/png";
            case "ttf" -> "font/ttf";
            case "bin" -> "application/octet-stream";
            case "gz" -> "application/gzip";
            case "wasm" -> "application/wasm";
            case "js" -> "text/javascript";
            default -> "application/octet-stream";
        };
    }

    /** Whether a file of this type is worth a gzipped copy: text, which compresses. */
    static boolean compressible(String path) {
        String type = contentType(path);
        return type.startsWith("application/json") || type.equals("application/geo+json") || type.equals("font/ttf");
    }

    /**
     * A hash of every file under {@code dir}, links followed, in the order of their paths: each its path from
     * {@code dir}, a 0 and its contents; {@link #HASH_CHARS} hex characters.
     */
    public static String hash(Path dir) throws IOException {
        List<Path> files;
        try (Stream<Path> walk = Files.walk(dir, FileVisitOption.FOLLOW_LINKS)) {
            files = walk.filter(Files::isRegularFile)
                    .sorted((a, b) -> rel(dir, a).compareTo(rel(dir, b)))
                    .toList();
        }
        MessageDigest d = sha256();
        byte[] buf = new byte[1 << 16];
        for (Path f : files) {
            d.update(rel(dir, f).getBytes(StandardCharsets.UTF_8));
            d.update((byte) 0);
            try (InputStream in = Files.newInputStream(f)) {
                for (int n; (n = in.read(buf)) > 0; ) {
                    d.update(buf, 0, n);
                }
            } catch (NoSuchFileException e) {
                throw new IOException(f + " went away while it was hashed", e);
            }
        }
        return hex(d);
    }

    // The path with / between its names whatever the platform's separator, so a hash is the same everywhere.
    private static String rel(Path dir, Path f) {
        return dir.relativize(f).toString().replace(f.getFileSystem().getSeparator(), "/");
    }

    static MessageDigest sha256() {
        try {
            return MessageDigest.getInstance("SHA-256");
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    static String hex(MessageDigest d) {
        return HexFormat.of().formatHex(d.digest()).substring(0, HASH_CHARS);
    }
}
