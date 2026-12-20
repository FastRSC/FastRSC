package fastrsc.sandbox;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The module keeps nothing a tick leaves behind: a world ticked as the bot lab ticks it, a bot walking and chopping in it,
 * holds no more after 5,000 more ticks than before them.
 */
class RetainedTest {

    private static final int WARM_UP = 500;
    private static final int TICKS = 5_000;
    /** What the heap may differ by between two full collections: a few hundred kB of the engine's own. */
    private static final long SLACK = 1024 * 1024;

    @Test
    void aTickLeavesNothingBehind(@TempDir Path dir) throws Exception {
        Path bundle = null;
        try (var found = Files.newDirectoryStream(Path.of(Played.property("sandbox.labBundle")), "world-*.bundle")) {
            for (Path b : found) {
                bundle = b;
            }
        }
        fastrsc.testing.TestInputs.require("the lab's radium bundle (:sandbox:labBundleRadium)", bundle != null,
                "it is made from the test data root, -Pfastrsc.dataRoot");
        Path log = dir.resolve("node.log");
        ProcessBuilder pb = new ProcessBuilder(Played.property("sandbox.node"), "--expose-gc", Played.property("sandbox.retainedJs"),
                Played.property("sandbox.runtime"), Played.property("sandbox.wasm"), bundle.toString(), "uranium.conf",
                Integer.toString(WARM_UP), Integer.toString(TICKS)).redirectErrorStream(true).redirectOutput(log.toFile());
        pb.environment().put("TZ", "UTC");
        Process p = pb.start();
        try {
            if (!p.waitFor(10, TimeUnit.MINUTES)) {
                throw new IllegalStateException("the module did not tick " + (WARM_UP + TICKS) + " times in 10 minutes");
            }
        } finally {
            p.destroyForcibly();
        }
        List<String> lines = Files.readAllLines(log, StandardCharsets.UTF_8);
        assertEquals(0, p.exitValue(), String.join("\n", lines));
        Map<String, Long> read = new HashMap<>();
        for (String line : lines) {
            String[] f = line.split(" ");
            if (f[0].equals("heap")) {
                read.put("heap " + f[1], Long.parseLong(f[2]));
            } else if (f[0].equals("logs")) {
                read.put("logs", Long.parseLong(f[1]));
            }
        }
        assertTrue(read.getOrDefault("logs", 0L) > 0, "the bot chopped: " + read);
        long before = read.get("heap " + WARM_UP);
        long after = read.get("heap " + (WARM_UP + TICKS));
        System.out.printf("heap after %d ticks %d B, after %d more %d B: %+d B a tick%n", WARM_UP, before, TICKS, after,
                (after - before) / TICKS);
        assertTrue(after - before < SLACK, (after - before) + " B more held after " + TICKS + " ticks");
    }
}
