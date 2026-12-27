package fastrsc.harness.sizing;

import static org.junit.jupiter.api.Assumptions.assumeTrue;

import fastrsc.harness.rrec.Rec;
import fastrsc.harness.rrec.RrecReader;
import fastrsc.server.net.BotWire;
import fastrsc.server.net.BotZstd;
import java.lang.management.ManagementFactory;
import java.lang.management.ThreadMXBean;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import org.junit.jupiter.api.Test;

/**
 * What a bot link's zstd costs and saves (docs/bot-transport.md §7): each recording under {@code -Dfastrsc.botZstdCorpus}
 * carried as one link, every connection a channel, its OUT bytes of a tick one batch of DATA frames ended by BATCH, through
 * the link's own compressor ({@link BotZstd}, window 2^MAX_WINDOW_LOG) at levels 1 and 3; then every recording at once on one link,
 * their ticks laid side by side. Prints, per link, the bytes a tick raw and compressed and the compressor's CPU a tick,
 * the best of three passes on a fresh stream. Runs only with the property.
 */
class BotZstdBench {

    private static final ThreadMXBean CPU = ManagementFactory.getThreadMXBean();

    /** One recording's batches, a tick each: every connection's OUT bytes of the tick, in the recording's order. */
    private record Link(String name, int bots, List<List<Object[]>> ticks) {}

    @Test
    void a_links_compression_on_recorded_swarms() throws Exception {
        String corpus = System.getProperty("fastrsc.botZstdCorpus");
        assumeTrue(corpus != null, "no -Dfastrsc.botZstdCorpus");
        List<Path> files;
        try (var s = Files.walk(Path.of(corpus))) {
            files = s.filter(p -> p.getFileName().toString().endsWith(".rrec")).sorted().toList();
        }
        List<Link> links = new ArrayList<>();
        for (Path f : files) {
            links.add(read(f));
        }
        System.out.printf("bot link zstd, %s on %d cores%n", System.getProperty("os.arch"), Runtime.getRuntime().availableProcessors());
        for (Link l : links) {
            report(l);
        }
        if (links.size() > 1) {
            report(together(links));
        }
    }

    private static Link read(Path f) throws Exception {
        List<List<Object[]>> ticks = new ArrayList<>();
        Set<Integer> conns = new HashSet<>();
        try (RrecReader r = RrecReader.open(f)) {
            for (Rec rec : r.records()) {
                switch (rec) {
                    case Rec.TickStart _ -> ticks.add(new ArrayList<>());
                    case Rec.Out o when !ticks.isEmpty() && o.bytes().length > 0 -> {
                        conns.add(o.conn());
                        ticks.getLast().add(new Object[] {o.conn(), o.bytes()});
                    }
                    default -> {}
                }
            }
        }
        String name = f.getFileName().toString();
        return new Link(name.substring(0, name.indexOf('#') < 0 ? name.length() : name.indexOf('#')), conns.size(), ticks);
    }

    /** Every link's ticks laid side by side on one link, each link's connections channels of their own. */
    private static Link together(List<Link> links) {
        int longest = links.stream().mapToInt(l -> l.ticks().size()).max().orElse(0);
        List<List<Object[]>> ticks = new ArrayList<>();
        for (int t = 0; t < longest; t++) {
            List<Object[]> batch = new ArrayList<>();
            for (int i = 0; i < links.size(); i++) {
                List<List<Object[]>> lt = links.get(i).ticks();
                if (t < lt.size()) {
                    for (Object[] d : lt.get(t)) {
                        batch.add(new Object[] {i * 10_000 + (int) d[0], d[1]});
                    }
                }
            }
            ticks.add(batch);
        }
        return new Link("all " + links.size() + " at once", links.stream().mapToInt(Link::bots).sum(), ticks);
    }

    private static List<BotWire.Out> batches(Link l) {
        List<BotWire.Out> out = new ArrayList<>();
        long seq = 0;
        for (List<Object[]> tick : l.ticks()) {
            BotWire.Out b = new BotWire.Out(4096);
            for (Object[] d : tick) {
                byte[] bytes = (byte[]) d[1];
                b.data((int) d[0], bytes, 0, bytes.length);
            }
            b.frame(BotWire.control(BotWire.BATCH), new BotWire.Out(10).uv(seq++));
            out.add(b);
        }
        return out;
    }

    private static void report(Link l) throws Exception {
        List<BotWire.Out> batches = batches(l);
        long raw = batches.stream().mapToLong(BotWire.Out::size).sum();
        int maxBatch = batches.stream().mapToInt(BotWire.Out::size).max().orElse(0);
        int n = batches.size();
        StringBuilder line = new StringBuilder(String.format("%-28s %3d bots, %5d ticks: raw %7.0f B a tick (largest %6d)", l.name(),
                l.bots(), n, raw / (double) n, maxBatch));
        for (int level : new int[] {1, 3}) {
            long sent = 0;
            long bestCpu = Long.MAX_VALUE;
            long[] wallBest = null;
            for (int pass = 0; pass < 3; pass++) {
                long[] wall = new long[n];
                long cpu = 0;
                sent = 0;
                try (BotZstd z = new BotZstd(level, BotWire.MAX_WINDOW_LOG)) {
                    BotWire.Out wire = new BotWire.Out(1 << 16);
                    for (int i = 0; i < n; i++) {
                        BotWire.Out b = batches.get(i);
                        wire.reset();
                        long c0 = CPU.getCurrentThreadCpuTime();
                        long t0 = System.nanoTime();
                        z.compress(b.array(), 0, b.size(), wire);
                        wall[i] = System.nanoTime() - t0;
                        cpu += CPU.getCurrentThreadCpuTime() - c0;
                        sent += wire.size();
                    }
                }
                if (cpu < bestCpu) {
                    bestCpu = cpu;
                    wallBest = wall;
                }
            }
            long[] sorted = wallBest.clone();
            Arrays.sort(sorted);
            long wallSum = Arrays.stream(sorted).sum();
            line.append(String.format("; level %d: %6.0f B a tick, %5.2f%% of raw (%4.1fx), cpu %6.1f us a tick, wall p50 %5.1f p99 %6.1f us,"
                            + " %5.0f MB/s", level, sent / (double) n, 100.0 * sent / raw, raw / (double) sent, bestCpu / 1000.0 / n,
                    sorted[n / 2] / 1000.0, sorted[Math.min(n - 1, (int) (n * 0.99))] / 1000.0, raw / (wallSum / 1e9) / 1e6));
        }
        System.out.println(line);
    }
}
