import fastrsc.server.net.BotTransport;
import fastrsc.server.ops.Exposition;
import fastrsc.server.ops.Histogram;
import fastrsc.server.ops.WorldMetrics;
import fastrsc.server.protocol.ClientProfile.Family;
import java.io.PrintStream;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;

/**
 * Writes the vectors tests/ops.rs holds the Rust metrics to, from the Java server's own classes: three worlds'
 * metrics driven through a fixed sequence of ticks, joins and leaves, login answers, saves, contained failures,
 * connections, bot links and audit counts, then their realms' totals; and an exposition of odd values and labels with
 * a histogram of its own. The JVM's own metrics are not written.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/MetricsVectors.java >
 * rust/server/tests/vectors/metrics.txt}
 */
public final class MetricsVectors {

    static final long[] TICKS = {0, 1, 5_000_000, 5_000_001, 10_000_000, 430_000_000, 640_000_000, 640_000_001, 5_000_000_000L,
            9_000_000_000L, -3};

    static final double[] VALUES = {Double.NaN, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY, 1e15, 1e15 - 1, -1e15, -1e15 + 1,
            0.1, -0.0, 1e-7, 1e-300, Long.MAX_VALUE, Long.MIN_VALUE, 123456789.123, 2.5, -2.5, 1e21, 1e7 + 0.5, Double.MIN_VALUE,
            Double.MAX_VALUE, 100.0 / 3, 0.001, 1e-3 * 3, 4.35, 9007199254740993.0, 1e16, 12345678.9, 1e6, 1e-5};

    public static void main(String[] args) throws Exception {
        PrintStream out = new PrintStream(System.out, true, StandardCharsets.UTF_8);
        WorldMetrics a = new WorldMetrics(1, "cabbage", "Cabbage \"one\"\\ \n line");
        WorldMetrics b = new WorldMetrics(2, "cabbage", "Two");
        WorldMetrics c = new WorldMetrics(-3, "uran\"ium\n", "\u00dcn\u00efc\u00f8d\u00e9 \u2713 \ud83d\ude00");
        for (int i = 0; i < TICKS.length; i++) {
            a.tick(TICKS[i], i);
        }
        a.late();
        a.late();
        a.late();
        a.skipped(5);
        a.skipped(Long.MAX_VALUE - 5);
        a.joined(Family.CUSTOM);
        a.joined(Family.CUSTOM);
        a.joined(Family.R235);
        a.left(Family.R235);
        a.left(Family.R38);
        a.joined(Family.R177);
        a.loginAnswered(0, true);
        a.loginAnswered(0, true);
        a.loginAnswered(64, true);
        a.loginAnswered(3, false);
        a.loginAnswered(3, false);
        a.loginAnswered(255, false);
        a.loginAnswered(256, false);
        a.loginAnswered(-1, false);
        a.loginAnswered(7, false);
        a.loginAnswered(0x1_0A, false);
        a.loginQueue(4);
        a.saved(1_000_000, WorldMetrics.Saved.WRITTEN);
        a.saved(2_000_000, WorldMetrics.Saved.WRITTEN);
        a.saved(30_000_000_000L, WorldMetrics.Saved.UNREACHABLE);
        a.saved(30_000_000_001L, WorldMetrics.Saved.UNREACHABLE);
        a.saved(0, WorldMetrics.Saved.SESSION_LOST);
        a.saved(2_500_000_000L, WorldMetrics.Saved.FAILED);
        a.savesWaiting(2);
        a.savesFailing(1);
        a.notBuiltContained();
        a.notBuiltContained();
        a.unreachableContained();
        a.pluginException();
        a.pluginException();
        a.pluginException();
        a.engineException();
        a.connections(() -> new int[] {3, 4});
        a.botLinks(() -> new BotTransport.LinkTotals(2, 5, 3, 1, 1L << 40, 1_500_000_000L, 0, Long.MAX_VALUE, 12345));
        a.audit(() -> new long[] {10, 2048, 1});
        b.tick(1_000_000, 7);
        b.botLinks(() -> null);
        b.audit(() -> new long[] {Long.MAX_VALUE, -1, 0});
        c.tick(3_000_000_000L, Integer.MIN_VALUE);
        c.connections(() -> new int[] {Integer.MAX_VALUE, -1});
        c.savesWaiting(-7);
        a.register();
        b.register();
        c.register();

        out.println("== worlds");
        Exposition worlds = new Exposition();
        a.write(worlds);
        b.write(worlds);
        c.write(worlds);
        Method realms = WorldMetrics.class.getDeclaredMethod("writeRealms", Exposition.class);
        realms.setAccessible(true);
        realms.invoke(null, worlds);
        out.print(worlds.text());
        out.println("== reads");
        out.println("online " + a.online() + " " + b.online() + " " + c.online());
        out.println("ticks " + a.ticks() + " late " + a.lateCount() + " skipped " + a.skippedCount());
        out.println("logins " + a.loginsAccepted() + " refusals " + a.refusals(3) + " " + a.refusals(255) + " " + a.refusals(-1) + " "
                + a.refusals(10));
        for (WorldMetrics.Saved s : WorldMetrics.Saved.values()) {
            out.println("saved " + s + " " + a.savedCount(s));
        }
        out.println("contained " + a.notBuiltCount() + " " + a.unreachableCount() + " " + a.pluginExceptions() + " "
                + a.engineExceptions());
        a.deregister();
        b.deregister();
        c.deregister();

        out.println("== values");
        Exposition x = new Exposition();
        for (int i = 0; i < VALUES.length; i++) {
            x.gauge("odd_values", "Values that are no whole number below 10^15.", Exposition.labels("at", Integer.toString(i)), VALUES[i]);
        }
        x.counter("odd_labels", "Help with \"quotes\" and \\ back\nslash.",
                Exposition.labels("k", "a\\b\"c\nd\re\tf \u2713 \ud83d\ude00", "empty", ""), 1);
        x.counter("odd_labels", "Help ignored.", new String[0], 2);
        x.gauge("odd_values", "Help ignored, as is the type.", Exposition.labels("at", "again"), 3);
        x.histogram("given", "A histogram from counts.", Exposition.labels("w", "1"), new double[] {0.1, 1, 2.5}, new long[] {1, 0, 3, 2},
                7.25);
        x.histogram("given", "A histogram from counts.", new String[0], new double[] {}, new long[] {4}, Double.NaN);
        Histogram h = new Histogram(0.001, 0.5, 1, 1e-10);
        h.record(0);
        h.record(1_000_000);
        h.record(1_000_001);
        h.record(-5);
        h.record(2_000_000_000L);
        h.record(500_000_000);
        Method write = Histogram.class.getDeclaredMethod("write", Exposition.class, String.class, String.class, String[].class);
        write.setAccessible(true);
        write.invoke(h, x, "recorded_seconds", "A histogram recorded.", Exposition.labels("a", "b"));
        out.println("count " + h.count());
        out.print(x.text());
    }
}
