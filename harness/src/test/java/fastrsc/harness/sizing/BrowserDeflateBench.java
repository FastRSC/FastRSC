package fastrsc.harness.sizing;

import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RrecReader;
import fastrsc.server.net.BotWire;
import java.lang.management.ManagementFactory;
import java.lang.management.ThreadMXBean;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.zip.Deflater;
import org.junit.jupiter.api.Test;

/**
 * What a browser link's {@code permessage-deflate} costs and saves (docs/bot-transport.md §12.9): each connection of each
 * recording under {@code -Dfastrsc.botZstdCorpus} carried alone, as a browser link carries its one channel, its OUT bytes
 * of a tick one WebSocket message, a DATA frame and BATCH, deflated as the WebSocket wire deflates a message (raw deflate,
 * a sync flush, the tail taken off). Prints, per recording, the bytes a message on the wire (the frame's header counted)
 * raw and deflated, with the context kept at levels 1 and 6 (the wire's) and with none at 6, the first three messages of
 * each link (the login's) apart, and the compressor's CPU a message, the best of three passes. Runs only with the
 * property.
 */
class BrowserDeflateBench {

    private static final ThreadMXBean CPU = ManagementFactory.getThreadMXBean();
    private static final int LOGIN_MESSAGES = 3;

    @Test
    void a_browser_links_deflate_on_recorded_sessions() throws Exception {
        String corpus = System.getProperty("fastrsc.botZstdCorpus");
        assumeTrue(corpus != null, "no -Dfastrsc.botZstdCorpus");
        List<Path> files;
        try (var s = Files.walk(Path.of(corpus))) {
            files = s.filter(p -> p.getFileName().toString().endsWith(".rrec")).sorted().toList();
        }
        System.out.printf("browser link deflate, %s on %d cores%n", System.getProperty("os.arch"), Runtime.getRuntime().availableProcessors());
        for (Path f : files) {
            report(f.getFileName().toString().replaceAll("#.*", ""), links(f));
        }
    }

    /** Each connection's messages, a tick each it was sent anything: its OUT bytes as one DATA frame, then BATCH. */
    private static List<List<byte[]>> links(Path f) throws Exception {
        Map<Integer, List<byte[]>> links = new LinkedHashMap<>();
        Map<Integer, BotWire.Out> tick = new LinkedHashMap<>();
        long seq = 0;
        try (RrecReader r = RrecReader.open(f)) {
            for (Rec rec : r.records()) {
                switch (rec) {
                    case Rec.TickStart _ -> {
                        for (var e : tick.entrySet()) {
                            BotWire.Out m = e.getValue().frame(BotWire.control(BotWire.BATCH), new BotWire.Out(10).uv(seq));
                            links.computeIfAbsent(e.getKey(), k -> new ArrayList<>()).add(java.util.Arrays.copyOf(m.array(), m.size()));
                        }
                        tick.clear();
                        seq++;
                    }
                    case Rec.Out o when o.bytes().length > 0 ->
                        tick.computeIfAbsent(o.conn(), k -> new BotWire.Out(256)).data(0, o.bytes(), 0, o.bytes().length);
                    default -> {}
                }
            }
        }
        return List.copyOf(links.values());
    }

    private static int header(int length) {
        return length < 126 ? 2 : length < 65536 ? 4 : 10;
    }

    private record Result(long sent, long loginSent, long cpuNanos) {}

    private static Result deflate(List<List<byte[]>> links, int level, boolean takeover) {
        byte[] buf = new byte[1 << 17];
        long sent = 0;
        long loginSent = 0;
        long c0 = CPU.getCurrentThreadCpuTime();
        for (List<byte[]> link : links) {
            Deflater d = new Deflater(level, true);
            for (int i = 0; i < link.size(); i++) {
                if (!takeover && i > 0) {
                    d.reset();
                }
                byte[] m = link.get(i);
                d.setInput(m);
                int n = 0;
                int k;
                do {
                    k = d.deflate(buf, n, buf.length - n, Deflater.SYNC_FLUSH);
                    n += k;
                } while (n == buf.length);
                n -= 4;
                sent += n + header(n);
                if (i < LOGIN_MESSAGES) {
                    loginSent += n + header(n);
                }
            }
            d.end();
        }
        return new Result(sent, loginSent, CPU.getCurrentThreadCpuTime() - c0);
    }

    private static void report(String name, List<List<byte[]>> links) {
        long raw = 0;
        long loginRaw = 0;
        long messages = 0;
        for (List<byte[]> link : links) {
            for (int i = 0; i < link.size(); i++) {
                int n = link.get(i).length + header(link.get(i).length);
                raw += n;
                if (i < LOGIN_MESSAGES) {
                    loginRaw += n;
                }
            }
            messages += link.size();
        }
        StringBuilder line = new StringBuilder(String.format("%-22s %3d links, %7d messages: raw %5.0f B a message, the first %d %6.0f B",
                name, links.size(), messages, raw / (double) messages, LOGIN_MESSAGES, loginRaw / (double) Math.min(messages,
                        (long) links.size() * LOGIN_MESSAGES)));
        record Setting(String label, int level, boolean takeover) {}
        for (Setting s : List.of(new Setting("level 1", 1, true), new Setting("level 6", 6, true), new Setting("level 6, no context", 6, false))) {
            Result best = null;
            for (int pass = 0; pass < 3; pass++) {
                Result r = deflate(links, s.level(), s.takeover());
                if (best == null || r.cpuNanos() < best.cpuNanos()) {
                    best = r;
                }
            }
            line.append(String.format("; %s: %5.1f%% of raw (the first %d %5.1f%%), cpu %5.2f us a message", s.label(),
                    100.0 * best.sent() / raw, LOGIN_MESSAGES, 100.0 * best.loginSent() / loginRaw, best.cpuNanos() / 1000.0 / messages));
        }
        System.out.println(line);
    }
}
