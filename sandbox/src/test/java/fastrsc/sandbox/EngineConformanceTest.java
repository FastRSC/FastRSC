package fastrsc.sandbox;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.net.EngineFrames;
import fastrsc.server.net.HostedWire;
import fastrsc.testing.TestInputs;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Base64;
import java.util.Deque;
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
        // An empty COMMANDS batch on the wire is at most 8 bytes.
        long commanded = labSteps.stream().filter(l -> l.substring(l.indexOf(' ', 5) + 1).length() > 16).count();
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

    /**
     * The world stepped with the engine's process on its link, the link's wire passed on each way: each step's answers to
     * the world's TICK, as hex, written on the wire again without their MEMORY entries, as the lab's engine writes them.
     */
    private static List<String> drive(Sandbox world, int link, Process p, Path log) throws Exception {
        InputStream from = p.getInputStream();
        OutputStream to = p.getOutputStream();
        // The world's frames read off its wire, the engine's off its own, and the engine's answers written again.
        HostedWire.EngineEnd worldSays = new HostedWire.EngineEnd();
        HostedWire.ServerEnd engineSays = new HostedWire.ServerEnd(HostedWire.Trusted.grant());
        HostedWire.EngineEnd again = new HostedWire.EngineEnd();
        Deque<EngineFrames.Frame> fromEngine = new ArrayDeque<>();
        ByteArrayOutputStream raw = new ByteArrayOutputStream();
        // The engine's HELLO.
        EngineFrames.Frame hello = next(from, engineSays, fromEngine, raw, log);
        again.write(EngineFrames.frame(hello.type(), hello.body()));
        world.engineWrite(link, take(raw));
        List<String> steps = new ArrayList<>();
        for (int n = 0; n < STEPS; n++) {
            world.tick();
            byte[] read = world.engineRead(link);
            assertTrue(read != null, "the world closed the engine's link at step " + n);
            List<Integer> kinds = new ArrayList<>();
            worldSays.feed(read, 0, read.length, f -> {
                if (f.type() == EngineFrames.WELCOME) {
                    EngineFrames.In in = new EngineFrames.In(f.body());
                    in.u16();
                    in.u16();
                    assertEquals(WORLD, in.u16(), "the world the link serves");
                }
                kinds.add(f.type());
            });
            to.write(read);
            to.flush();
            ByteArrayOutputStream ticks = new ByteArrayOutputStream();
            for (int kind : kinds) {
                if (kind == EngineFrames.WELCOME || kind == EngineFrames.TICK) {
                    EngineFrames.Frame f = next(from, engineSays, fromEngine, raw, log);
                    if (kind == EngineFrames.TICK) {
                        ticks.write(again.write(withoutMemory(EngineFrames.frame(f.type(), f.body()))));
                    }
                }
            }
            steps.add("step " + n + " " + HexFormat.of().formatHex(ticks.toByteArray()));
            if (raw.size() > 0) {
                world.engineWrite(link, take(raw));
            }
        }
        return steps;
    }

    private static byte[] take(ByteArrayOutputStream b) {
        byte[] out = b.toByteArray();
        b.reset();
        return out;
    }

    /** The engine's next frame off its wire; the bytes read for it kept in {@code raw}, to pass on to the world. */
    private static EngineFrames.Frame next(InputStream from, HostedWire.ServerEnd wire, Deque<EngineFrames.Frame> frames,
            ByteArrayOutputStream raw, Path log) throws IOException {
        byte[] buf = new byte[1 << 16];
        while (frames.isEmpty()) {
            int n = from.read(buf);
            if (n < 0) {
                throw new IllegalStateException("fastrsc-hosted ended:\n" + tail(log));
            }
            raw.write(buf, 0, n);
            wire.feed(buf, 0, n, frames::add);
        }
        return frames.poll();
    }

    /**
     * A COMMANDS frame of the engine's without its MEMORY entries: fastrsc-hosted sends each bot's memory to the world
     * to keep (docs/hosted-engine.md §10), and the lab keeps it itself.
     */
    private static byte[] withoutMemory(byte[] f) {
        java.nio.ByteBuffer b = java.nio.ByteBuffer.wrap(f);
        b.getInt();
        if (b.get() != EngineFrames.COMMANDS) {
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
            if (kind != EngineFrames.MEMORY) {
                kept.write(f, from, b.position() - from);
                n++;
            }
        }
        if (n == count) {
            return f;
        }
        byte[] entries = kept.toByteArray();
        return java.nio.ByteBuffer.allocate(4 + 11 + entries.length).putInt(11 + entries.length).put((byte) EngineFrames.COMMANDS)
                .putShort((short) world).putInt(join).putInt(n).put(entries).array();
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
