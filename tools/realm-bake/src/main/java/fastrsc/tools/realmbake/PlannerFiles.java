package fastrsc.tools.realmbake;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.defs.BoundaryLocs;
import openrsc.gamedata.defs.DoorDef;
import openrsc.gamedata.defs.ObjectDef;
import openrsc.gamedata.defs.SceneryLocs;
import openrsc.gamedata.landscape.LandscapeSource;
import openrsc.gamedata.landscape.RawSector;

/**
 * The hosted planner's files of a realm, which the bot lab's bots route with beside its walker file under {@code
 * api/nav/} (web/frontend's {@code lab/bots/game/walker.ts}): the void taken off the map ({@code cut}) and its kept
 * walks ({@code edges}), the planner's labels ({@code lbl}), the legs between its paid arcs ({@code paid}), and the
 * walking distances to each scenery and wall a player can act on ({@code sites}) or those sites alone, whose distances
 * the lab builds as its bots ask ({@code sitelist}). The walker's own tool makes them (bot-lang-rs/walk {@code
 * examples/table.rs labfiles}, built by {@code :bot-lang-rs:walkerTools}) from the walker file, each tile's ground
 * overlay and the sites ({@link #sites}), so they are always of the walker file they stand beside. The walker is
 * private: a build without it has no tools, and its bakes none of these.
 */
public final class PlannerFiles {

    /** What the lab's bots load of a realm beside its walker file, by what follows {@code <key>.} in a bake. */
    public static final List<String> HOSTED = List.of("cut", "edges", "lbl", "paid", "sites", "sitelist");

    /** The map's tiles: a floor's rows, and the floors stacked (the walker's {@code World::width}, {@code height}). */
    private static final int WIDTH = 1008;

    private static final int FLOOR_ROWS = 944;
    private static final int FLOORS = 4;
    /** A sector of the landscape no file holds: its tiles' overlay (the tools read it as no floor drawn). */
    private static final byte MISSING = (byte) 255;

    private PlannerFiles() {}

    /** Where the bake keeps {@code part} of the realm {@code key}'s files. */
    public static String path(String key, String part) {
        return "api/nav/" + key + "." + part;
    }

    /**
     * Each tile's ground overlay as the server's loader stores it, a byte a tile, row by row ({@code y * WIDTH + x},
     * the floors stacked): what the client draws a floor on, which tells the void (walkable, nothing drawn) from the
     * ground.
     */
    public static byte[] overlay(LandscapeSource landscape) {
        int n = RawSector.REGION_SIZE;
        byte[] out = new byte[WIDTH * FLOOR_ROWS * FLOORS];
        for (int floor = 0; floor < FLOORS; floor++) {
            for (int sx = 0; sx + n <= WIDTH; sx += n) {
                for (int sy = 0; sy < FLOOR_ROWS; sy += n) {
                    RawSector s = landscape.sector(floor, sx / n + 48, sy / n + 37);
                    for (int xx = 0; xx < n; xx++) {
                        for (int yy = 0; yy < n; yy++) {
                            int y = sy + yy;
                            if (y >= FLOOR_ROWS) {
                                continue;
                            }
                            out[(floor * FLOOR_ROWS + y) * WIDTH + sx + xx] =
                                    s == null ? MISSING : s.groundOverlay[xx * n + yy];
                        }
                    }
                }
            }
        }
        return out;
    }

    /**
     * The sites a player can act on, a line each (the walker's {@code Site::parse_list}): each scenery, {@code scenery id
     * x y dir}, and each wall where the world keeps it ({@link RulerWorld#registered}), {@code wall id x y dir}, whose
     * def has a first action other than walking there or a second other than examining it, the menu the client offers;
     * and each wall def of that menu, {@code walldef id}, which a wall the world puts in a placed one's place (a door
     * opened or shut) may be.
     */
    public static byte[] sites(ServerData data) {
        StringBuilder out = new StringBuilder();
        for (SceneryLocs.Loc l : data.sceneryLocs()) {
            ObjectDef d = data.object(l.id());
            if (d != null && acts(d.command1(), d.command2())) {
                site(out, "scenery", l.id(), l.pos().x(), l.pos().y(), l.direction());
            }
        }
        List<BoundaryLocs.Loc> walls =
                RulerWorld.registered(data.boundaryLocs(), l -> List.of(l.pos().x(), l.pos().y(), l.direction()));
        for (BoundaryLocs.Loc l : walls) {
            DoorDef d = data.doorDefs().get(l.id());
            if (d != null && acts(d.command1(), d.command2())) {
                site(out, "wall", l.id(), l.pos().x(), l.pos().y(), l.direction());
            }
        }
        for (int id = 0; id < data.doorDefs().size(); id++) {
            DoorDef d = data.doorDefs().get(id);
            if (d != null && acts(d.command1(), d.command2())) {
                out.append("walldef ").append(id).append('\n');
            }
        }
        return out.toString().getBytes(java.nio.charset.StandardCharsets.US_ASCII);
    }

    private static void site(StringBuilder out, String kind, int id, int x, int y, int dir) {
        out.append(kind).append(' ').append(id).append(' ').append(x).append(' ').append(y).append(' ').append(dir)
                .append('\n');
    }

    /** Whether a def of these commands is acted on: its first other than WalkTo, or its second other than Examine. */
    static boolean acts(String command1, String command2) {
        return other(command1, "WalkTo") || other(command2, "Examine");
    }

    private static boolean other(String command, String none) {
        return command != null && !command.isBlank() && !command.equalsIgnoreCase(none);
    }

    /**
     * Makes the realm's files of the walker file {@code walk}, the landscape's {@code overlay} and its {@code sites}
     * ({@link #sites}) with the walker's {@code tools} (the folder of its {@code table}), in {@code scratch}.
     *
     * @return the hosted files, by {@link #HOSTED}'s names
     */
    public static Map<String, Path> make(Path tools, Path walk, byte[] overlay, byte[] sites, Path scratch)
            throws IOException {
        Path ground = scratch.resolve("overlay.bin");
        Files.write(ground, overlay);
        Path list = scratch.resolve("sites.txt");
        Files.write(list, sites);
        Path out = scratch.resolve("hosted");
        run(scratch, tools.resolve("table"), "labfiles", walk, ground, list, out);
        Map<String, Path> files = new LinkedHashMap<>();
        for (String part : HOSTED) {
            files.put(part, scratch.resolve("hosted." + part));
        }
        for (Path f : files.values()) {
            if (!Files.isRegularFile(f)) {
                throw new IOException("the walker's tools wrote no " + f.getFileName());
            }
        }
        return files;
    }

    /**
     * What a folder of planner files made beforehand holds beside the realm {@code <key>}'s files ({@code <key>.cut} and
     * the rest of {@link #HOSTED}), by what follows {@code <key>.}: the walker file, the overlay and the sites they were
     * made of ({@link PlannerInputs} writes them).
     */
    public static final List<String> INPUTS = List.of("in-walk", "in-overlay", "in-sites");

    /**
     * The hosted files of the realm {@code key} in {@code dir}, a folder of them made beforehand by the walker's tools
     * the bake is given (web's plannerFiles), when they were made of this walker file {@code walk}, {@code overlay} and
     * {@code sites}; else null.
     */
    public static Map<String, Path> given(Path dir, String key, Path walk, byte[] overlay, byte[] sites)
            throws IOException {
        Map<String, Path> files = new LinkedHashMap<>();
        for (String part : HOSTED) {
            files.put(part, dir.resolve(key + "." + part));
        }
        for (String part : INPUTS) {
            files.put(part, dir.resolve(key + "." + part));
        }
        for (Path f : files.values()) {
            if (!Files.isRegularFile(f)) {
                return null;
            }
        }
        boolean same = Files.mismatch(files.get("in-walk"), walk) == -1
                && Arrays.equals(Files.readAllBytes(files.get("in-overlay")), overlay)
                && Arrays.equals(Files.readAllBytes(files.get("in-sites")), sites);
        if (!same) {
            return null;
        }
        INPUTS.forEach(files::remove);
        return files;
    }

    /** Runs a tool to its end in {@code dir}, what it prints kept in a log beside its files; fails with its last lines. */
    private static void run(Path dir, Path tool, Object... args) throws IOException {
        if (!Files.isExecutable(tool)) {
            throw new IOException("no walker tool " + tool + ": :bot-lang-rs:walkerTools builds it");
        }
        List<String> command = new java.util.ArrayList<>(List.of(tool.toString()));
        for (Object a : args) {
            command.add(a.toString());
        }
        Path log = dir.resolve(tool.getFileName() + ".log");
        ProcessBuilder pb = new ProcessBuilder(command).directory(dir.toFile()).redirectErrorStream(true);
        pb.redirectOutput(log.toFile());
        int exit;
        try {
            exit = pb.start().waitFor();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new UncheckedIOException(new IOException("interrupted running " + tool.getFileName(), e));
        }
        if (exit != 0) {
            List<String> said = Files.readAllLines(log, java.nio.charset.StandardCharsets.ISO_8859_1);
            throw new IOException(tool.getFileName() + " " + args[0] + " failed (" + exit + "): "
                    + String.join(" | ", said.subList(Math.max(0, said.size() - 8), said.size())));
        }
    }
}
