package fastrsc.server.feed;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import java.lang.management.ManagementFactory;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * What timing the live ticks for the feed costs the game thread a tick, in ns: the allocation counter's two reads, the
 * tick's record ({@link FeedRecorder#timed}) on a tick that reads no memory, the memory's read on one that does, and the
 * records' copy into the sample at the cleanup; and the feed thread's encoding of a tick's records. Each is timed over
 * a batch of calls once compiled. Prints a table; tagged {@code soak}, so it runs only in {@code soakTest}. Needs
 * {@code -Dfastrsc.dataRoot}.
 */
@Tag("soak")
class TickTimesCostBench {

    private static final int WARM = 2_000_000;
    private static final int CALLS = 4_000_000;
    private static final int ROUNDS = 5;
    private static final com.sun.management.ThreadMXBean THREADS =
            (com.sun.management.ThreadMXBean) ManagementFactory.getThreadMXBean();

    static volatile long sink;

    /** A handoff of one sample, given back at once: the cleanup's cost without a feed's thread. */
    private static final class One implements FeedRecorder.Handoff {
        final FeedTick t = new FeedTick();

        @Override
        public FeedTick take() {
            return t;
        }

        @Override
        public void give(FeedTick t) {
            sink += t.timed;
        }

        @Override
        public void back(FeedTick t) {}
    }

    @Test
    void costPerTick() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        One handoff = new One();
        FeedRecorder recorder = new FeedRecorder(world, handoff, 1, line -> {});
        assertTrue(recorder.memoryEvery == 2, "640 ms ticks: the memory every second tick");
        StringBuilder out = new StringBuilder(String.format("tick times cost: %s, %s; best of %d rounds of %d calls%n",
                System.getProperty("java.vm.name"), ManagementFactory.getGarbageCollectorMXBeans().stream()
                        .map(java.lang.management.GarbageCollectorMXBean::getName).toList(), ROUNDS, CALLS));
        long[] t = {0};
        double empty = best(() -> {
            recorder.begin(t[0]);
            recorder.end();
            t[0]++;
        });
        double cleanupWithRecord = best(() -> {
            recorder.begin(t[0]);
            recorder.end();
            recorder.timed(t[0] | 1, 2_000_000, 1_000, 40_000, 2_000);
            t[0]++;
        });
        double alloc = best(() -> {
            long a = THREADS.getCurrentThreadAllocatedBytes();
            sink += THREADS.getCurrentThreadAllocatedBytes() - a;
        });
        double withMemory = best(() -> {
            recorder.begin(t[0]);
            recorder.end();
            recorder.timed(t[0] & ~1L, 2_000_000, 1_000, 40_000, 2_000);
            t[0]++;
        });
        long[] into = new long[5];
        JvmMemory jvm = JvmMemory.acquire();
        double read = best(() -> {
            jvm.read(into);
            sink += into[0];
        });
        JvmMemory.release(jvm);
        FeedTick sample = new FeedTick();
        sample.reset(1_000_001, false);
        sample.timed(new long[] {1_000_000, 2_000_000, 1_000, 40_000, 2_000}, 1);
        FeedWire.Buf buf = new FeedWire.Buf();
        double encodeTick = best(() -> {
            buf.n = 0;
            FeedWire.ticks(buf, sample);
            sink += buf.n;
        });
        sample.memory(new long[] {1_000_000, 300L << 20, 512L << 20, 3, 4, 1}, 1);
        double encodeBoth = best(() -> {
            buf.n = 0;
            FeedWire.ticks(buf, sample);
            sink += buf.n;
        });
        double record = cleanupWithRecord - empty;
        double memory = withMemory - empty;
        double perTick = alloc + (record * (recorder.memoryEvery - 1) + memory) / recorder.memoryEvery;
        out.append(String.format("%-58s %8.1f ns%n", "the allocation counter's two reads", alloc));
        out.append(String.format("%-58s %8.1f ns%n", "a tick's record and its copy into the sample", record));
        out.append(String.format("%-58s %8.1f ns%n", "the same, with the memory read and its record", memory));
        out.append(String.format("%-58s %8.1f ns%n", "  of which the memory's read (JvmMemory.read)", read));
        out.append(String.format("%-58s %8.1f ns%n", "the game thread a tick, the memory every " + recorder.memoryEvery + " ticks", perTick));
        out.append(String.format("%-58s %8.1f ns%n", "the game thread a tick, were the memory read every tick", alloc + memory));
        out.append(String.format("%-58s %8.1f ns%n", "feed thread: a frame's records encoded, a tick's", encodeTick));
        out.append(String.format("%-58s %8.1f ns%n", "feed thread: the same with a memory record", encodeBoth));
        out.append(String.format("%-58s %8.1f ns%n", "(the cleanup's begin and end with neither, the base)", empty));
        System.out.print(out);
        assertTrue(perTick < 1_000, "under a µs a tick: " + perTick + " ns");
    }

    /** The fewest ns a call of {@code r} took, over {@link #ROUNDS} batches of {@link #CALLS}, after a warm-up. */
    private static double best(Runnable r) {
        for (int i = 0; i < WARM; i++) {
            r.run();
        }
        double best = Double.MAX_VALUE;
        for (int k = 0; k < ROUNDS; k++) {
            long t0 = System.nanoTime();
            for (int i = 0; i < CALLS; i++) {
                r.run();
            }
            best = Math.min(best, (System.nanoTime() - t0) / (double) CALLS);
        }
        return best;
    }
}
