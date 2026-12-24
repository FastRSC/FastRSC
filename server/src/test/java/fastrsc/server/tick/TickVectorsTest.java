package fastrsc.server.tick;

import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.HexFormat;
import java.util.Random;
import org.junit.jupiter.api.Test;

/**
 * The parity vectors the Rust server's live tick driver and tick times ({@code rust/server}'s {@code LiveTicks},
 * {@code TickTimes}) are held to: what {@link LiveTicks} runs, skips and logs over scripted readings of its clock, polled
 * and driven, and what {@link TickTimes} sums up. Made here from fixed seeds, a line a script, and held to
 * {@code rust/server/tests/vectors/ticks.txt}; what this makes is always written to {@code build/vectors-made}, to copy
 * over the file when it is meant to change.
 *
 * <p>A script's line: its kind and parameters, then one field a step. A poll's step is the clock it was made at and the
 * tick's cost, then what the driver did: {@code t<due>}, {@code s<ticks skipped>}, {@code l<tick>:<slip>:<duration>} and
 * {@code g<log line, hex>}, by commas. A driven script's steps are its parks, {@code p<nanos>:<the clock moved on by>},
 * between the same.
 */
class TickVectorsTest {

    private static final Path FROZEN = Path.of("../rust/server/tests/vectors");
    private static final Path MADE = Path.of("build/vectors-made");
    private static final long MS = 1_000_000L;

    private static void check(String name, StringBuilder out) throws IOException {
        byte[] made = out.toString().getBytes(StandardCharsets.UTF_8);
        Path now = Files.createDirectories(MADE).resolve(name);
        Files.write(now, made);
        Path frozen = FROZEN.resolve(name);
        assertTrue(Files.isRegularFile(frozen), frozen + " is missing: " + now + " is what this code makes");
        assertTrue(Arrays.equals(made, Files.readAllBytes(frozen)), frozen + " is not what this code makes now, " + now);
    }

    private static final class Script implements LiveTicks.Ticks {
        long clock;
        long tick;
        long cost;
        int run;
        int stopAt = -1;
        LiveTicks driver;
        Random costs;
        final StringBuilder did = new StringBuilder();

        void did(String what) {
            did.append(did.isEmpty() ? "" : ",").append(what);
        }

        @Override
        public void tick(long dueNanos) {
            did("t" + dueNanos);
            run++;
            tick++;
            if (costs != null) {
                cost = costs.nextInt(10) == 0 ? (600 + costs.nextInt(900)) * MS : costs.nextInt(40) * MS + costs.nextInt(1000);
            }
            clock += cost;
            if (run == stopAt) {
                driver.stop();
            }
        }

        @Override
        public void skip(long ticks) {
            did("s" + ticks);
            tick += ticks;
        }

        @Override
        public long currentTick() {
            return tick;
        }

        @Override
        public void late(long tick, long slipNanos, long durationNanos) {
            did("l" + tick + ":" + slipNanos + ":" + durationNanos);
        }

        void log(String line) {
            did("g" + HexFormat.of().formatHex(line.getBytes(StandardCharsets.UTF_8)));
        }

        String take() {
            String s = did.isEmpty() ? "-" : did.toString();
            did.setLength(0);
            return s;
        }
    }

    @Test
    void ticks() throws Exception {
        StringBuilder out = new StringBuilder();
        int[] gameTicks = {640, 430, 600, 20, 1};
        for (int seed = 0; seed < 24; seed++) {
            Random r = new Random(seed);
            int gameTick = gameTicks[seed % gameTicks.length];
            int slots = seed % 3 == 0 ? 0 : 1 + r.nextInt(6);
            int slot = slots == 0 ? -1 : r.nextInt(slots);
            Script s = new Script();
            s.clock = seed % 4 == 0 ? Long.MAX_VALUE - 50_000 * MS : r.nextLong(1L << 50);
            long start = s.clock;
            LiveTicks d = slots == 0 ? new LiveTicks(s, () -> s.clock, gameTick, s::log)
                    : new LiveTicks(s, () -> s.clock, gameTick, slot, slots, s::log);
            out.append("poll\t").append(seed).append('\t').append(gameTick).append('\t').append(slot).append('\t').append(slots)
                    .append('\t').append(start);
            for (int step = 0; step < 300; step++) {
                // Mostly upstream's 10 ms poll; now and then a stall of up to a few ticks, and a tick that runs long.
                s.clock += switch (r.nextInt(12)) {
                    case 0 -> r.nextLong(4L * gameTick * MS + 1);
                    case 1 -> r.nextLong(gameTick * MS + 1);
                    default -> 10 * MS;
                };
                s.cost = switch (r.nextInt(15)) {
                    case 0 -> r.nextLong(3L * gameTick * MS + 1);
                    case 1 -> gameTick * MS / 10 + r.nextInt(3) - 1;
                    default -> r.nextLong(gameTick * MS / 20 + 1);
                };
                long at = s.clock;
                long cost = s.cost;
                d.run();
                out.append('\t').append(at).append(' ').append(cost).append(' ').append(s.take());
            }
            out.append('\n');
        }
        for (int seed = 0; seed < 8; seed++) {
            Random r = new Random(100 + seed);
            int gameTick = gameTicks[seed % 3];
            Script s = new Script();
            s.clock = 3_000 * MS + 17 * seed;
            s.costs = new Random(200 + seed);
            int slots = 1 + seed % 4;
            LiveTicks d = new LiveTicks(s, () -> s.clock, gameTick, seed % slots, slots, s::log);
            s.driver = d;
            s.stopAt = 150;
            out.append("drive\t").append(seed).append('\t').append(gameTick).append('\t').append(seed % slots).append('\t')
                    .append(slots).append('\t').append(s.clock);
            StringBuilder steps = new StringBuilder();
            d.drive(nanos -> {
                long moved = r.nextInt(4) == 0 ? nanos / 2 : nanos + r.nextInt(2_000_000);
                steps.append('\t').append(s.take()).append(" p").append(nanos).append(':').append(moved);
                s.clock += moved;
            });
            out.append(steps).append('\t').append(s.take()).append('\n');
        }
        for (int[] bad : new int[][] {{0, 0}, {-1, 3}, {3, 3}, {4, 3}, {0, -1}, {0, 1}, {2, 3}}) {
            Script s = new Script();
            s.clock = 7_777 * MS + 3;
            String got;
            try {
                LiveTicks d = new LiveTicks(s, () -> s.clock, 430, bad[0], bad[1], s::log);
                s.clock += 2 * 430 * MS;
                d.run();
                got = "ok " + s.take();
            } catch (IllegalArgumentException e) {
                got = "refused " + HexFormat.of().formatHex(e.getMessage().getBytes(StandardCharsets.UTF_8));
            }
            out.append("slot\t").append(bad[0]).append('\t').append(bad[1]).append('\t').append(got).append('\n');
        }
        for (int seed = 0; seed < 12; seed++) {
            Random r = new Random(300 + seed);
            int capacity = seed < 2 ? 1 : seed < 4 ? 7 : 100;
            TickTimes times = new TickTimes(capacity);
            out.append("times\t").append(capacity);
            for (int round = 0; round < 6; round++) {
                int n = seed == 4 ? 0 : r.nextInt(3 * capacity + 1);
                StringBuilder added = new StringBuilder();
                for (int i = 0; i < n; i++) {
                    long nanos = r.nextInt(5) == 0 ? r.nextLong(2_000_000_000L) : r.nextLong(40_000_000L);
                    times.add(nanos);
                    added.append(added.isEmpty() ? "" : ",").append(nanos);
                }
                boolean drain = r.nextInt(3) == 0;
                TickTimes.Summary sum = drain ? times.drain() : times.summary();
                out.append('\t').append(added.isEmpty() ? "-" : added).append(' ').append(drain).append(' ')
                        .append(HexFormat.of().formatHex(sum.toString().getBytes(StandardCharsets.UTF_8)));
            }
            out.append('\n');
        }
        check("ticks.txt", out);
    }
}
