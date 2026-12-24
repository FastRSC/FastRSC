import fastrsc.server.ops.CrashReports;
import fastrsc.server.ops.InboundLog;
import fastrsc.server.ops.InboundLogWriter;
import fastrsc.server.ops.InboundRecords;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.function.Supplier;

/**
 * The Java server's crash reports and inbound log for tests/ops_tools.rs, run live by the test with the server's jar on
 * the class path ({@code java -cp <jar> OpsVectors.java <mode> ...}):
 * <ul>
 * <li>{@code crash <dir>}: three reports written by {@code CrashReports} on a fixed clock;
 * <li>{@code inbound <dir> <ring file>}: {@link #sequence}'s records through an {@code InboundLog} and its
 * {@code InboundLogWriter} into {@code dir}, and the ring's bytes into the ring file;
 * <li>{@code tool <class> <arguments file>}: the tool ({@code CrashTool} or {@code InboundTool}) run on each line's
 * tab-separated arguments, each run's output followed by {@code -- exit <status> --}.
 * </ul>
 * tests/ops_tools.rs makes the same with the Rust server's own and compares.
 */
public final class OpsVectors {

    public static void main(String[] args) throws Exception {
        switch (args[0]) {
            case "crash" -> crash(Path.of(args[1]));
            case "inbound" -> inbound(Path.of(args[1]), Path.of(args[2]));
            case "tool" -> tool(args[1], Path.of(args[2]));
            default -> throw new IllegalArgumentException(args[0]);
        }
    }

    private static void crash(Path dir) {
        long[] now = {1_700_000_000_000L};
        CrashReports r = new CrashReports(dir, 1 << 20, "kimchi 1", "coleslaw", line -> {}, () -> now[0]);
        r.write("fail-fast", "a bug", null, 42, "the state\n", "the packets\n");
        now[0] += 61_234;
        r.write("tick-exception", "an exception in the server tick", new IllegalStateException("boom"), 7, "world kimchi\n", "");
        now[0] += 60_001;
        Map<String, Supplier<String>> files = new LinkedHashMap<>();
        files.put("threads.json", () -> "{\"threads\": []}");
        r.writeNow("carriers-stalled", "the shards have not run for 6 s", files);
    }

    /** The records both logs take, in order: the Rust test's {@code sequence} is this one. */
    static void sequence(InboundLog log) {
        long wall = 1_700_000_000_000L;
        log.player(1, wall, 1, 42, "bob", 0);
        log.player(1, wall, 2, 43, "Alice Two", 12);
        log.player(1, wall, 3, 44, "Zo\u00eb the longest name of them all", 5);
        for (int i = 0; i < 400; i++) {
            long tick = 1 + i / 10;
            long at = wall + i * 600L + i % 3;
            int who = i % 4;
            int index = who + 1;
            long id = who == 3 ? 99 : 42 + who;
            int opcode = (i * 37) % 256;
            int flags = 0;
            if (i % 17 == 0) {
                flags |= InboundLog.WITHHELD;
            }
            if (i % 23 == 0) {
                flags |= InboundLog.WITHHELD | InboundLog.MALFORMED;
            }
            if (i % 29 == 0) {
                flags |= InboundLog.WITHHELD | InboundLog.IGNORED;
            }
            if (i % 13 == 0) {
                flags |= InboundLog.DUEL_DECLINABLE;
            }
            if (i % 31 == 0) {
                flags |= InboundLog.MAP;
            }
            int n = i == 200 ? 6_000 : (i * 7) % 40;
            byte[] payload = new byte[n];
            for (int k = 0; k < n; k++) {
                payload[k] = (byte) (i * 31 + k * 7);
            }
            log.packet(tick, at, index, id, opcode, flags, payload, n);
            if (i % 50 == 25) {
                log.session(tick, at, index, id, i % 100 == 25, i);
            }
            if (i % 10 == 9) {
                log.tickEnd(at);
            }
        }
    }

    private static void inbound(Path dir, Path ring) throws Exception {
        InboundLogWriter writer = new InboundLogWriter(dir, 64L << 20, "kimchi-1001", 8,
                InboundRecords.segment(1001, InboundRecords.BANK_NOTES | InboundRecords.EQUIPMENT_TAB, "kimchi-1001", "kimchi"),
                line -> {});
        InboundLog log = new InboundLog(2048, writer);
        sequence(log);
        log.close();
        Files.write(ring, log.ringBytes());
    }

    private static void tool(String name, Path argsFile) throws Exception {
        Method run = Class.forName("fastrsc.server.ops." + name).getDeclaredMethod("run", String[].class, PrintStream.class);
        run.setAccessible(true);
        PrintStream stdout = new PrintStream(System.out, true, StandardCharsets.UTF_8);
        for (String line : Files.readAllLines(argsFile, StandardCharsets.UTF_8)) {
            String[] args = line.isEmpty() ? new String[0] : line.split("\t", -1);
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            int status = (int) run.invoke(null, args, new PrintStream(bytes, true, StandardCharsets.UTF_8));
            stdout.print(bytes.toString(StandardCharsets.UTF_8));
            stdout.println("-- exit " + status + " --");
        }
    }

    private OpsVectors() {}
}
