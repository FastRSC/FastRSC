package fastrsc.sandbox;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.testing.TestInputs;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Base64;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The lab's bots are the hosted engine's (docs/hosted-engine.md §1, §9): a shipped script, run by the same characters from
 * the same seed, gives the same commands each tick in the lab, the engine's module and the world's on Node
 * ({@code web/frontend/src/lab/bots/game/conformance.ts}, which prints its), as through {@code fastrsc-hosted} on the
 * same world on this JVM, the engine's process stepped over its standard input and output. Each side prints, a step a
 * line, the bytes the engine answered the world's TICK frame with; the test holds them the same, line by line. The lab
 * plans on the realm's labels, the engine on its table: the same routes and prices.
 *
 * <p>Gradle's {@code engineConformanceTest} names its inputs: Node ({@code sandbox.node}), the lab's side
 * ({@code sandbox.labConformance}), the engine's process ({@code sandbox.hostedEngine}), the realm's walker files and
 * placement ({@code sandbox.labNav}, {@code sandbox.labPlace}), the folder the engine keeps its table planner's files in
 * ({@code sandbox.hostedTables}), the lab's defs and scripts ({@code sandbox.labDefs},
 * {@code sandbox.labScripts}), and the data root the lab's radium bundle is made from.
 */
@Tag("engine-conformance")
class EngineConformanceTest {

    private static final String SCRIPT = "woodcutter";
    private static final int BOTS = 2;
    private static final int STEPS = 200;
    private static final String SEED = "1";
    /** The world the sandbox's world serves on its link. */
    private static final int WORLD = 1;
    private static final int WELCOME = 1;
    private static final int TICK = 2;
    /** The engine's COMMANDS frame, and its MEMORY entry's kind. */
    private static final int COMMANDS = 2;
    private static final int MEMORY = 8;

    @Test
    void theLabAndFastrscHostedSendTheSameCommandsForTheSameScriptSeedAndStart(@TempDir Path dir) throws Exception {
        List<String> lab = lab(dir);
        List<String> bots = lab.stream().filter(l -> l.startsWith("bot ")).toList();
        List<String> labSteps = lab.stream().filter(l -> l.startsWith("step ")).toList();
        assertEquals(BOTS, bots.size(), "the lab's bots:\n" + String.join("\n", lab));
        List<String> jvm = hosted(dir, bots);
        StringBuilder differ = new StringBuilder();
        int differing = 0;
        for (int i = 0; i < Math.max(labSteps.size(), jvm.size()); i++) {
            String l = i < labSteps.size() ? labSteps.get(i) : "(nothing)";
            String j = i < jvm.size() ? jvm.get(i) : "(nothing)";
            if (!l.equals(j) && differing++ < 10) {
                differ.append("\nlab:            ").append(l).append("\nfastrsc-hosted: ").append(j);
            }
        }
        assertEquals("", differ.toString(), differing + " steps differ");
        // An empty COMMANDS frame is 15 bytes.
        long commanded = labSteps.stream().filter(l -> l.substring(l.indexOf(' ', 5) + 1).length() > 30).count();
        assertTrue(commanded >= STEPS / 10, "the bots sent commands in " + commanded + " of " + STEPS + " steps");
    }

    /** The lab's side's lines: its bots, then its steps. */
    private static List<String> lab(Path dir) throws Exception {
        Path out = dir.resolve("lab.out");
        Path err = dir.resolve("lab.err");
        ProcessBuilder pb = new ProcessBuilder(property("sandbox.node"), property("sandbox.labConformance"), SCRIPT,
                Integer.toString(BOTS), Integer.toString(STEPS), SEED).redirectOutput(out.toFile()).redirectError(err.toFile());
        pb.environment().put("TZ", "UTC");
        Process p = pb.start();
        try {
            if (!p.waitFor(5, TimeUnit.MINUTES)) {
                throw new IllegalStateException("the lab's side did not end in 5 minutes");
            }
        } finally {
            p.destroyForcibly();
        }
        assertEquals(0, p.exitValue(), "the lab's side:\n" + tail(err));
        return Files.readAllLines(out, StandardCharsets.UTF_8);
    }

    /** fastrsc-hosted's steps on this JVM's world, its characters as the lab's {@code bots} lines set theirs up. */
    private static List<String> hosted(Path dir, List<String> bots) throws Exception {
        Map<String, String> overrides = new TreeMap<>();
        overrides.put("lockstep", "true");
        overrides.put("boot_seed", SEED);
        overrides.put("clock_origin", "1735689600000");
        overrides.put("digest", "false");
        overrides.put("npc_sleep", "true");
        Path scripts = Path.of(property("sandbox.labScripts"));
        StringBuilder list = new StringBuilder();
        try (Sandbox world = Sandbox.boot(TestInputs.dataRoot(), "uranium.conf", overrides, dir.resolve("logs"))) {
            world.seed(Long.parseLong(SEED));
            int link = world.engineOpen();
            for (String b : bots) {
                String[] f = b.split(" ");
                world.character(Character.parse(new String(Base64.getDecoder().decode(f[3]), StandardCharsets.UTF_8)));
                assertTrue(world.hostedToken(f[1], f[2]), f[1] + "'s hosted token kept");
                list.append(String.join("\t", Integer.toString(WORLD), "lab", f[1], f[2],
                        scripts.resolve(SCRIPT + ".ts").toString())).append('\n');
            }
            Path listFile = dir.resolve("bots.tsv");
            Files.writeString(listFile, list);
            Path log = dir.resolve("hosted.log");
            String realm = "radium:nav=" + Path.of(property("sandbox.labNav")).resolve("radium") + ",placement="
                    + Path.of(property("sandbox.labPlace")).resolve("radium.tsv");
            ProcessBuilder pb = new ProcessBuilder(property("sandbox.hostedEngine"), "run", "--stdio", "--bots",
                    listFile.toString(), "--ticks", Integer.toString(STEPS * 2), "--realm", realm, "--tables",
                    property("sandbox.hostedTables"), "--defs",
                    property("sandbox.labDefs")).redirectError(log.toFile());
            Process p = pb.start();
            ScheduledExecutorService watch = Executors.newSingleThreadScheduledExecutor();
            // A run that hangs ends with the process, whose stream then ends.
            watch.schedule(p::destroyForcibly, 5, TimeUnit.MINUTES);
            try {
                return drive(world, link, p, log);
            } finally {
                p.destroyForcibly();
                watch.shutdownNow();
            }
        }
    }

    /** The world stepped with the engine's process on its link: each step's answers to the world's TICK, as hex. */
    private static List<String> drive(Sandbox world, int link, Process p, Path log) throws Exception {
        DataInputStream from = new DataInputStream(p.getInputStream());
        OutputStream to = p.getOutputStream();
        // The engine's HELLO.
        world.engineWrite(link, frame(from, log));
        List<String> steps = new ArrayList<>();
        ByteArrayOutputStream pending = new ByteArrayOutputStream();
        for (int n = 0; n < STEPS; n++) {
            world.tick();
            byte[] read = world.engineRead(link);
            assertTrue(read != null, "the world closed the engine's link at step " + n);
            pending.write(read);
            byte[] b = pending.toByteArray();
            List<Integer> kinds = new ArrayList<>();
            int at = 0;
            while (b.length - at >= 5) {
                int len = (b[at] & 0xff) << 24 | (b[at + 1] & 0xff) << 16 | (b[at + 2] & 0xff) << 8 | b[at + 3] & 0xff;
                if (b.length - at - 4 < len) {
                    break;
                }
                int kind = b[at + 4] & 0xff;
                if (kind == WELCOME) {
                    int world0 = (b[at + 9] & 0xff) << 8 | b[at + 10] & 0xff;
                    assertEquals(WORLD, world0, "the world the link serves");
                }
                kinds.add(kind);
                at += 4 + len;
            }
            to.write(b, 0, at);
            to.flush();
            pending.reset();
            pending.write(b, at, b.length - at);
            ByteArrayOutputStream answers = new ByteArrayOutputStream();
            ByteArrayOutputStream ticks = new ByteArrayOutputStream();
            for (int kind : kinds) {
                if (kind == WELCOME || kind == TICK) {
                    byte[] f = frame(from, log);
                    answers.write(f);
                    if (kind == TICK) {
                        ticks.write(withoutMemory(f));
                    }
                }
            }
            steps.add("step " + n + " " + HexFormat.of().formatHex(ticks.toByteArray()));
            if (answers.size() > 0) {
                world.engineWrite(link, answers.toByteArray());
            }
        }
        return steps;
    }

    /**
     * A COMMANDS frame of the engine's without its MEMORY entries: fastrsc-hosted sends each bot's memory to the world
     * to keep (docs/hosted-engine.md §10), and the lab keeps it itself.
     */
    private static byte[] withoutMemory(byte[] f) {
        java.nio.ByteBuffer b = java.nio.ByteBuffer.wrap(f);
        b.getInt();
        if (b.get() != COMMANDS) {
            return f;
        }
        int world = b.getShort() & 0xFFFF;
        int join = b.getInt();
        long count = b.getInt() & 0xFFFFFFFFL;
        ByteArrayOutputStream kept = new ByteArrayOutputStream();
        int n = 0;
        for (long i = 0; i < count; i++) {
            int from = b.position();
            int kind = b.get() & 0xFF;
            b.getInt();
            int length = b.getShort() & 0xFFFF;
            b.position(b.position() + length);
            if (kind != MEMORY) {
                kept.write(f, from, b.position() - from);
                n++;
            }
        }
        if (n == count) {
            return f;
        }
        byte[] entries = kept.toByteArray();
        return java.nio.ByteBuffer.allocate(4 + 11 + entries.length).putInt(11 + entries.length).put((byte) COMMANDS)
                .putShort((short) world).putInt(join).putInt(n).put(entries).array();
    }

    /** The engine's next frame, its length first. */
    private static byte[] frame(DataInputStream from, Path log) throws IOException {
        try {
            int len = from.readInt();
            byte[] f = new byte[4 + len];
            f[0] = (byte) (len >>> 24);
            f[1] = (byte) (len >>> 16);
            f[2] = (byte) (len >>> 8);
            f[3] = (byte) len;
            from.readFully(f, 4, len);
            return f;
        } catch (EOFException e) {
            throw new IllegalStateException("fastrsc-hosted ended:\n" + tail(log), e);
        }
    }

    private static String tail(Path log) throws IOException {
        List<String> lines = Files.readAllLines(log, StandardCharsets.UTF_8);
        return String.join("\n", lines.subList(Math.max(0, lines.size() - 40), lines.size()));
    }

    private static String property(String key) {
        String v = System.getProperty(key);
        if (v == null || v.isBlank()) {
            throw new IllegalStateException("-D" + key + " is not set: run it through Gradle's :sandbox:engineConformanceTest");
        }
        return v;
    }
}
