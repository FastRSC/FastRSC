package fastrsc.tools.realmbake;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.defs.ObjectDef;
import openrsc.gamedata.defs.SceneryLocs;
import openrsc.gamedata.landscape.LandscapeSource;
import openrsc.gamedata.landscape.RawSector;

/**
 * The hosted planner's files of a realm, which the bot lab's bots route with beside its walker file under {@code
 * api/nav/} (web/frontend's {@code lab/bots/game/walker.ts}): the void taken off the map ({@code cut}) and its kept
 * walks ({@code edges}), the planner's labels ({@code lbl}), the legs between its paid arcs ({@code paid}), and the
 * walking distances to each scenery a player can act on ({@code sites}) or those sites alone, whose distances the lab
 * builds as its bots ask ({@code sitelist}). The walker's own tool makes them (bot-lang-rs/walk {@code
 * examples/table.rs labfiles}, built by {@code :bot-lang-rs:walkerTools}) from the walker file, each tile's ground
 * overlay and the scenery ({@link #scenery}), so they are always of the walker file they stand beside. The walker is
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
     * The scenery a player can act on, a line each, {@code id x y dir}: those whose def has a first action other than
     * walking there or a second other than examining it, the menu the client offers.
     */
    public static byte[] scenery(ServerData data) {
        StringBuilder out = new StringBuilder();
        for (SceneryLocs.Loc l : data.sceneryLocs()) {
            ObjectDef d = data.object(l.id());
            if (d != null && (acts(d.command1(), "WalkTo") || acts(d.command2(), "Examine"))) {
                out.append(l.id()).append(' ').append(l.pos().x()).append(' ').append(l.pos().y()).append(' ')
                        .append(l.direction()).append('\n');
            }
        }
        return out.toString().getBytes(java.nio.charset.StandardCharsets.US_ASCII);
    }

    private static boolean acts(String command, String none) {
        return command != null && !command.isBlank() && !command.equalsIgnoreCase(none);
    }

    /**
     * Makes the realm's files of the walker file {@code walk}, the landscape's {@code overlay} and its {@code scenery}
     * ({@link #scenery}) with the walker's {@code tools} (the folder of its {@code table}), in {@code scratch}.
     *
     * @return the hosted files, by {@link #HOSTED}'s names
     */
    public static Map<String, Path> make(Path tools, Path walk, byte[] overlay, byte[] scenery, Path scratch)
            throws IOException {
        Path ground = scratch.resolve("overlay.bin");
        Files.write(ground, overlay);
        Path sites = scratch.resolve("scenery.txt");
        Files.write(sites, scenery);
        Path out = scratch.resolve("hosted");
        run(scratch, tools.resolve("table"), "labfiles", walk, ground, sites, out);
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
