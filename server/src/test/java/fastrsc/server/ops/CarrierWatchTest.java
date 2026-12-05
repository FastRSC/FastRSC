package fastrsc.server.ops;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The carrier watch's rounds on a clock of the test's, its virtual threads run when the test says: a stall alerts once,
 * with a report of its own naming its thread dump, whatever reports came before; a watch held itself does not alert.
 */
class CarrierWatchTest {

    private static final long SECOND = TimeUnit.SECONDS.toNanos(1);

    private long now = 1_000 * SECOND;
    private final List<Runnable> started = new ArrayList<>();
    private final List<String> lines = new ArrayList<>();
    private final AtomicInteger dumps = new AtomicInteger();

    private CarrierWatch watch(Path dir) {
        CarrierWatch w = new CarrierWatch(() -> now, () -> now / 1_000_000, started::add, dir, 1 << 20, "kimchi", () -> {
            dumps.incrementAndGet();
            return "{\"threads\": []}";
        });
        w.log(lines::add);
        return w;
    }

    private void runStarted() {
        for (Runnable r : started) {
            r.run();
        }
        started.clear();
    }

    @Test
    void a_watch_held_itself_does_not_alert(@TempDir Path dir) throws Exception {
        CarrierWatch w = watch(dir);
        w.round();
        runStarted();
        // The watch's thread held for 10 s while the carriers ran what it had started.
        now += 10 * SECOND;
        w.round();
        now += SECOND;
        runStarted();
        w.round();
        // The whole JVM held for 10 s: what the watch started just before has not run when it looks again.
        now += 10 * SECOND;
        w.round();
        runStarted();
        now += SECOND;
        w.round();
        runStarted();
        now += SECOND;
        w.round();
        assertEquals(List.of(), lines);
        assertEquals(0, dumps.get(), "no thread dump made");
        assertEquals(List.of(), CrashReports.list(dir));
    }

    @Test
    void a_stall_alerts_once_naming_its_report_and_every_stall_has_one(@TempDir Path dir) throws Exception {
        CarrierWatch w = watch(dir);
        for (int incident = 1; incident <= 2; incident++) {
            for (int i = 0; i < 8; i++) {
                w.round();
                now += SECOND;
            }
            List<String> alerts = lines.stream().filter(l -> l.startsWith("ALERT")).toList();
            assertEquals(incident, alerts.size(), "one alert a stall: " + lines);
            String alert = alerts.getLast();
            assertTrue(alert.startsWith("ALERT virtual threads have not run for 6 s"), alert);
            Path threads = Path.of(alert.substring(alert.indexOf("every thread's stack in ") + "every thread's stack in ".length()));
            assertEquals(CarrierWatch.THREADS, threads.getFileName().toString());
            assertEquals("{\"threads\": []}", Files.readString(threads));
            assertTrue(Files.readString(threads.resolveSibling("crash.txt")).contains("realm: kimchi"));
            assertEquals(incident, dumps.get(), "a dump for each report, none for a round that writes none");
            runStarted();
            w.round();
            assertEquals("virtual threads run again after 8 s", lines.getLast());
            runStarted();
            now += SECOND;
        }
        assertEquals(2, CrashReports.list(dir).size(), "two stalls within a minute, two reports");
    }
}
