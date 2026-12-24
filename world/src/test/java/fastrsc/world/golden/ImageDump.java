package fastrsc.world.golden;

import fastrsc.testing.TestInputs;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.RateTable;
import fastrsc.world.drops.NpcDrops;
import fastrsc.world.drops.NpcDropsFormat;
import fastrsc.world.map.Landscape;
import fastrsc.world.map.TileDirections;
import fastrsc.world.map.WorldArea;
import fastrsc.world.spawn.MoveRestrict;
import fastrsc.world.spawn.NpcLoc;
import fastrsc.world.spawn.SceneryIds;
import fastrsc.world.spawn.SpawnChanges;
import fastrsc.world.spawn.SpawnTiles;
import fastrsc.world.spawn.StillSpawns;
import fastrsc.world.spawn.Wander2001;
import java.io.IOException;
import java.io.OutputStream;
import java.lang.reflect.RecordComponent;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.zip.GZIPOutputStream;

/**
 * The whole world image of a realm as text, one value a line, for the Rust port's loaders to be held to
 * ({@code rust/world/tests/golden.rs} writes the same text from its own image and compares the bytes): every setting,
 * every definition's fields in order, each hash-ordered collection in its iteration order, every region's tiles as a
 * hash and a sample of regions in full, the spawns, the quests, the drop tables and the spawn tables' answers for each
 * NPC spawn.
 *
 * <p>{@code ImageDump <out dir> [<data root> [<upstream's server directory>]]} writes {@code <realm>.txt.gz} for each
 * realm of {@link #REALMS} and each damaged data root of {@link Damage}, and {@code SHA256SUMS}, each dump's hash before
 * compression; the two directories are the test inputs {@code fastrsc.dataRoot} and {@code world.upstreamServer} unless
 * named.
 */
public final class ImageDump {

    /** Each dump's name, which of the two directories it boots from, and the conf it boots. */
    static final String[][] REALMS = {
        {"root-uranium", "root", "uranium.conf"},
        {"root-rsccabbage", "root", "rsccabbage.conf"},
        {"root-rsccoleslaw", "root", "rsccoleslaw.conf"},
        {"root-default", "root", "default.conf"},
        {"root-authentic-live", "root", "authentic-live.conf"},
        {"upstream-preservation", "upstream", "preservation.conf"},
        {"upstream-openpk", "upstream", "openpk.conf"},
        {"upstream-2001scape", "upstream", "2001scape.conf"},
    };

    private final StringBuilder out = new StringBuilder(1 << 22);

    private ImageDump() {}

    public static void main(String[] args) throws IOException, NoSuchAlgorithmException {
        Path outDir = Path.of(args[0]);
        Path root = args.length > 1 ? Path.of(args[1]) : TestInputs.dir("fastrsc.dataRoot");
        Path upstream = args.length > 2 ? Path.of(args[2]) : TestInputs.dir("world.upstreamServer");
        Files.createDirectories(outDir);
        StringBuilder sums = new StringBuilder();
        for (String[] realm : REALMS) {
            write(outDir, sums, realm[0], dump(realm[0], realm[1].equals("root") ? root : upstream, realm[2]));
        }
        for (Damage.Case c : Damage.cases()) {
            Path copy = Files.createTempDirectory("fastrsc-world-damaged");
            try {
                c.apply(c.source().equals("root") ? root : upstream, copy);
                write(outDir, sums, c.name(), dumpOrError(c.name(), copy, c.conf()));
            } finally {
                Damage.delete(copy);
            }
        }
        Files.writeString(outDir.resolve("SHA256SUMS"), sums, StandardCharsets.UTF_8);
    }

    private static void write(Path outDir, StringBuilder sums, String name, String dump) throws IOException, NoSuchAlgorithmException {
        byte[] text = dump.getBytes(StandardCharsets.UTF_8);
        // The header carries no time, so the same dump is the same file.
        try (OutputStream out = new GZIPOutputStream(Files.newOutputStream(outDir.resolve(name + ".txt.gz")))) {
            out.write(text);
        }
        sums.append(HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(text))).append("  ")
                .append(name).append(".txt\n");
    }

    /** {@link #dump}, or where the server does not boot, the exception that stops it, the directory's path out of it. */
    public static String dumpOrError(String name, Path dir, String conf) {
        try {
            return dump(name, dir, conf);
        } catch (IOException | RuntimeException e) {
            return "image=" + quote(name) + "\nerror=" + quote(e.toString().replace(dir.toString(), "<root>")) + "\n";
        }
    }

    /** The dump of the image a server started from {@code dir} with {@code conf} boots. */
    public static String dump(String name, Path dir, String conf) throws IOException {
        ImageDump d = new ImageDump();
        ConfSettings.Loaded loaded = ConfSettings.forServer(dir, conf);
        ServerConfig config = ConfigParser.parse(loaded.settings(), dir, loaded.configFile());
        WorldImage image = WorldImage.build(dir, config);
        d.line("image", quote(name));
        new TreeMap<>(loaded.settings().values()).forEach((k, v) -> d.line("settings{" + quote(k) + "}", quote(v)));
        d.line("config.configFile", quote(config.configFile()));
        d.fields("config.database", config.database());
        d.fields("config.game", config.game());
        d.fields("config.client", config.client());
        d.fields("config.retro", config.retro());
        d.fields("config.custom", config.custom());
        d.fields("config.party", config.party());
        d.fields("config.discord", config.discord());
        d.fields("config.bank", config.bank());
        d.fields("config.kills", config.kills());
        d.fields("config.checks", config.checks());
        d.fields("config.events", config.events());
        d.fields("key", image.key());
        d.fields("definitions", image.definitions());
        d.landscape(image.landscape());
        d.directions(TileDirections.load(dir, config.game().basedMapData(), config.game().memberWorld()));
        d.fields("spawns", image.spawns());
        d.value("quests", image.quests().quests());
        d.drops(config, image.drops());
        d.spawnTables(image.spawns().npcs());
        List<String> problems = new ArrayList<>();
        for (String p : image.problems()) {
            problems.add(p.replace(dir.toString(), "<root>"));
        }
        d.value("problems", problems);
        return d.out.toString();
    }

    private void line(String path, String value) {
        out.append(path).append('=').append(value).append('\n');
    }

    /** A record's components, each under its name. */
    private void fields(String path, Record r) {
        for (RecordComponent c : r.getClass().getRecordComponents()) {
            value(path + "." + c.getName(), get(r, c));
        }
    }

    /** A collection an element a line, after its size, in its iteration order; any other value on one line. */
    private void value(String path, Object v) {
        if (v instanceof SceneryIds ids) {
            line(path + ".size", String.valueOf(ids.size()));
            for (int i = 0; i < ids.size(); i++) {
                line(path + "[" + i + "]", ids.tile(i) + ":" + ids.id(i));
            }
        } else if (v instanceof Collection<?> c) {
            line(path + ".size", String.valueOf(c.size()));
            int i = 0;
            for (Object e : c) {
                line(path + "[" + i++ + "]", inline(e));
            }
        } else if (v instanceof Map<?, ?> m) {
            line(path + ".size", String.valueOf(m.size()));
            for (Map.Entry<?, ?> e : m.entrySet()) {
                line(path + "{" + inline(e.getKey()) + "}", inline(e.getValue()));
            }
        } else {
            line(path, inline(v));
        }
    }

    private static Object get(Record r, RecordComponent c) {
        try {
            c.getAccessor().setAccessible(true);
            return c.getAccessor().invoke(r);
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    static String inline(Object v) {
        StringBuilder b = new StringBuilder();
        inline(b, v);
        return b.toString();
    }

    private static void inline(StringBuilder b, Object v) {
        switch (v) {
            case null -> b.append("null");
            case String s -> b.append(quote(s));
            case Double d -> b.append(bits(d));
            case Integer i -> b.append(i.intValue());
            case Long l -> b.append(l.longValue());
            case Short s -> b.append(s.shortValue());
            case Boolean f -> b.append(f.booleanValue());
            case Enum<?> e -> b.append(e.name());
            case RateTable t -> {
                b.append('[');
                for (int i = 0; i < t.size(); i++) {
                    b.append(i == 0 ? "" : ",").append(bits(t.rate(i)));
                }
                b.append(']');
            }
            case Record r -> {
                b.append('{');
                RecordComponent[] cs = r.getClass().getRecordComponents();
                for (int i = 0; i < cs.length; i++) {
                    b.append(i == 0 ? "" : ",").append(cs[i].getName()).append('=');
                    inline(b, get(r, cs[i]));
                }
                b.append('}');
            }
            case Collection<?> c -> {
                b.append('[');
                int i = 0;
                for (Object e : c) {
                    b.append(i++ == 0 ? "" : ",");
                    inline(b, e);
                }
                b.append(']');
            }
            case Map<?, ?> m -> {
                b.append('{');
                int i = 0;
                for (Map.Entry<?, ?> e : m.entrySet()) {
                    b.append(i++ == 0 ? "" : ",");
                    inline(b, e.getKey());
                    b.append(':');
                    inline(b, e.getValue());
                }
                b.append('}');
            }
            default -> throw new IllegalArgumentException("no dump of " + v.getClass());
        }
    }

    /** A double's bits, sixteen hex digits. */
    private static String bits(double d) {
        String h = Long.toHexString(Double.doubleToRawLongBits(d));
        return "0".repeat(16 - h.length()) + h;
    }

    /** Text between quotes: printable ASCII as it is, a quote, a backslash and every other UTF-16 unit as {@code \\uXXXX}. */
    static String quote(String s) {
        StringBuilder b = new StringBuilder(s.length() + 2).append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c < ' ' || c > '~' || c == '"' || c == '\\') {
                String h = Integer.toHexString(c);
                b.append("\\u").append("0".repeat(4 - h.length())).append(h);
            } else {
                b.append(c);
            }
        }
        return b.append('"').toString();
    }

    private static final long FNV_OFFSET = 0xcbf29ce484222325L;
    private static final long FNV_PRIME = 0x100000001b3L;

    /** Whether a region's tiles are written in full: every 37th, and every fifth of the row the fourth plane's spill ends in. */
    static boolean sampled(int region) {
        return region % 37 == 0 || (WorldArea.regionY(region) == 78 && WorldArea.regionX(region) % 5 == 0);
    }

    /**
     * Each region: whether it exists and is shared, and the FNV-1a hash of its 2,304 tiles' eight values as the accessors
     * answer them, tile {@code (x % 48) * 48 + y % 48} after tile; a sampled region's bytes too.
     */
    private void landscape(Landscape l) {
        line("landscape.cells", String.valueOf(l.cells()));
        byte[] tile = new byte[8 * WorldArea.TILES_PER_REGION];
        for (int r = 0; r < WorldArea.REGIONS; r++) {
            int x0 = WorldArea.regionX(r) * WorldArea.REGION_SIZE;
            int y0 = WorldArea.regionY(r) * WorldArea.REGION_SIZE;
            int at = 0;
            for (int i = 0; i < WorldArea.TILES_PER_REGION; i++) {
                int x = x0 + i / WorldArea.REGION_SIZE;
                int y = y0 + i % WorldArea.REGION_SIZE;
                tile[at++] = (byte) l.traversalMask(x, y);
                tile[at++] = (byte) ((l.projectileAllowed(x, y) ? 1 : 0) | (l.originalProjectileAllowed(x, y) ? 2 : 0));
                tile[at++] = l.overlay(x, y);
                tile[at++] = l.elevation(x, y);
                tile[at++] = l.horizontalWall(x, y);
                tile[at++] = l.verticalWall(x, y);
                short diagonal = l.diagonalWall(x, y);
                tile[at++] = (byte) (diagonal >> 8);
                tile[at++] = (byte) diagonal;
            }
            long h = FNV_OFFSET;
            for (byte b : tile) {
                h = (h ^ (b & 0xff)) * FNV_PRIME;
            }
            String hash = Long.toHexString(h);
            line("landscape.region[" + r + "]", (!l.exists(r) ? "absent" : l.shared(r) ? "shared" : "own") + " "
                    + "0".repeat(16 - hash.length()) + hash);
            if (sampled(r)) {
                line("landscape.tiles[" + r + "]", HexFormat.of().formatHex(tile));
            }
        }
    }

    private void directions(TileDirections d) {
        line("directions.size", String.valueOf(d.tiles().length));
        for (int i = 0; i < d.tiles().length; i++) {
            line("directions[" + i + "]", d.tiles()[i] + ":" + d.directions()[i]);
        }
    }

    /** The tables as {@link NpcDropsFormat} writes them, then the iteration orders its sorting hides. */
    private void drops(ServerConfig config, NpcDrops drops) {
        String text = NpcDropsFormat.write(config.custom().wantOpenpkPoints(), config.custom().wantCustomQuests(), drops);
        int i = 0;
        for (String l : text.split("\n")) {
            line("drops[" + i++ + "]", quote(l));
        }
        value("drops.tables.keys", drops.tables().keySet());
        value("drops.boneless", drops.boneless());
        value("drops.batBoned", drops.batBoned());
        value("drops.bigBoned", drops.bigBoned());
        value("drops.dragons", drops.dragons());
        value("drops.ashes", drops.ashes());
        if (drops.badLuck() == null) {
            line("drops.badLuck", "null");
        } else {
            value("drops.badLuck.keys", drops.badLuck().modifiers().keySet());
        }
    }

    /** What the spawn tables answer for each NPC spawn of the image, and the tables that do not depend on it. */
    private void spawnTables(List<NpcLoc> npcs) {
        StringBuilder restrict = new StringBuilder();
        for (int id = -1; id < 1200; id++) {
            restrict.append(MoveRestrict.of(id));
        }
        line("moveRestrict", restrict.toString());
        value("spawnChanges.added", SpawnChanges.added());
        for (int i = 0; i < npcs.size(); i++) {
            NpcLoc n = npcs.get(i);
            line("spawnTables[" + i + "]", "none=" + SpawnChanges.none(n) + ",retype=" + inline(SpawnChanges.retype(n)) + ",moved="
                    + SpawnTiles.moved(n) + ",move=" + inline(SpawnTiles.move(n)) + ",still=" + StillSpawns.still(n) + ",pin="
                    + inline(StillSpawns.pin(n)) + ",radius=" + Wander2001.radius(n) + ",typeRadius=" + Wander2001.typeRadius(n)
                    + ",fitRadius=" + Wander2001.fitRadius(n) + ",squareRadius=" + Wander2001.squareRadius(n) + ",box="
                    + inline(Wander2001.box(n)));
        }
    }
}
