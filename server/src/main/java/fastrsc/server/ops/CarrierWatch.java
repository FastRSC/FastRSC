package fastrsc.server.ops;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Queue;
import java.util.concurrent.ConcurrentLinkedQueue;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;
import java.util.function.LongSupplier;
import java.util.function.Supplier;

/**
 * Whether this JVM's virtual threads run, watched from a platform thread: once a second it starts a virtual thread, and
 * writes a byte to a loopback socket that a virtual thread reads, so a wake through the I/O poller is seen too. Past
 * {@link #STALL_SECONDS} that the oldest of them started has waited unrun, or unread, every virtual thread the network,
 * the feeds and the store run on has stalled: an ALERT in each world's log, and a report of its own holding every
 * thread's stack, once a stall; and a line when they run again. One per JVM, whichever world starts it first; each world
 * adds its log while it runs.
 */
public final class CarrierWatch {

    static final long STALL_SECONDS = 5;
    static final long ROUND_NANOS = TimeUnit.SECONDS.toNanos(1);
    static final String THREADS = "threads.json";

    private static CarrierWatch running;

    private final List<Consumer<String>> logs = new CopyOnWriteArrayList<>();
    private final LongSupplier clock;
    private final Consumer<Runnable> startVirtual;
    private final CrashReports reports;
    private final Supplier<String> dump;
    /** The start times of the virtual threads started and not yet run, oldest first. */
    private final Queue<long[]> unrun = new ConcurrentLinkedQueue<>();
    /** The times of the bytes written to the loopback socket and not yet read, oldest first. */
    private final Queue<long[]> unread = new ConcurrentLinkedQueue<>();
    private OutputStream poke;
    private volatile boolean polling;
    private long lastRound;
    private boolean rounded;
    private boolean stalled;
    private long stalledSince;
    private volatile double stalledSeconds;

    /**
     * Rounds timed by {@code clock} (nanoseconds); reports to {@code dir}, under the cap {@code capBytes}, stamped by
     * {@code wallClock} (milliseconds), {@code dump} worked out only for a report written.
     */
    CarrierWatch(LongSupplier clock, LongSupplier wallClock, Consumer<Runnable> startVirtual, Path dir, long capBytes, String realm,
            Supplier<String> dump) {
        this.clock = clock;
        this.startVirtual = startVirtual;
        this.reports = new CrashReports(dir, capBytes, "jvm", realm, this::line, wallClock);
        this.dump = dump;
    }

    /**
     * Watches from now on, {@code log} told of a stall until the returned action is run; the watch, when it starts here,
     * writes its reports to {@code dir} under the cap {@code capBytes}.
     */
    public static synchronized Runnable watch(Consumer<String> log, Path dir, long capBytes, String realm) {
        if (running == null) {
            running = new CarrierWatch(System::nanoTime, System::currentTimeMillis,
                    r -> Thread.ofVirtual().name("carrier watch run").start(r), dir, capBytes, realm, CarrierWatch::threadDump);
            running.logs.add(log);
            running.start();
        } else {
            running.logs.add(log);
        }
        CarrierWatch w = running;
        return () -> w.logs.remove(log);
    }

    void log(Consumer<String> log) {
        logs.add(log);
    }

    private void start() {
        try {
            ServerSocket server = new ServerSocket(0, 1, InetAddress.getLoopbackAddress());
            Socket out = new Socket(InetAddress.getLoopbackAddress(), server.getLocalPort());
            Socket in = server.accept();
            server.close();
            poke = out.getOutputStream();
            polling = true;
            Thread.ofVirtual().name("carrier watch poll").start(() -> read(in));
        } catch (IOException e) {
            line("carrier watch: no loopback socket, watching the scheduler alone: " + e);
        }
        Metrics.add(out -> out.gauge("fastrsc_virtual_threads_stalled_seconds",
                "Seconds the oldest virtual thread the carrier watch started, or loopback byte it wrote, has waited to run or be read.",
                Exposition.labels(), stalledSeconds));
        Thread.ofPlatform().daemon().name("carrier watch").start(this::loop);
    }

    private void read(Socket s) {
        try (InputStream in = s.getInputStream()) {
            while (in.read() >= 0) {
                unread.poll();
            }
        } catch (IOException e) {
            // the watch's own socket went; the scheduler is still watched
        }
        polling = false;
    }

    private void loop() {
        while (true) {
            try {
                Thread.sleep(TimeUnit.NANOSECONDS.toMillis(ROUND_NANOS));
            } catch (InterruptedException e) {
                return;
            }
            round();
        }
    }

    /** The virtual threads and bytes sent so far judged, then one more of each sent. The watch's thread. */
    void round() {
        long now = clock.getAsLong();
        // A round this late means the watch itself was held (a pause of the whole JVM, or of this thread): what it sent
        // before may not have had a carrier's moment since, so it is judged next round.
        boolean late = rounded && now - lastRound > 2 * ROUND_NANOS;
        lastRound = now;
        rounded = true;
        long notRun = waited(unrun, now);
        long notRead = polling ? waited(unread, now) : 0;
        long since = Math.max(notRun, notRead);
        stalledSeconds = since / 1e9;
        long stall = TimeUnit.SECONDS.toNanos(STALL_SECONDS);
        if (since > stall && !stalled && !late) {
            stalled = true;
            stalledSince = now - since;
            alert(notRun > stall, since);
        } else if (since < TimeUnit.SECONDS.toNanos(2) && stalled) {
            stalled = false;
            line("virtual threads run again after " + (now - stalledSince) / 1_000_000_000 + " s");
        }
        long[] started = {now};
        unrun.add(started);
        startVirtual.accept(() -> unrun.remove(started));
        if (poke != null && polling) {
            long[] written = {now};
            unread.add(written);
            try {
                poke.write(1);
            } catch (IOException e) {
                polling = false;
            }
        }
    }

    private static long waited(Queue<long[]> q, long now) {
        long[] oldest = q.peek();
        return oldest == null ? 0 : now - oldest[0];
    }

    private void alert(boolean scheduler, long since) {
        String what = scheduler ? "virtual threads have not run" : "the I/O poller has woken no virtual thread";
        String why = what + " for " + since / 1_000_000_000 + " s: the network, the feeds and the store wait for them";
        Path report = reports.writeNow("carriers-stalled", why, Map.of(THREADS, dump));
        line("ALERT " + why + (report != null ? "; every thread's stack in " + report.resolve(THREADS) : "; the report could not be written"));
    }

    /** Every thread's stack, virtual ones too, as the JDK's JSON thread dump. */
    private static String threadDump() {
        try {
            Path f = Files.createTempFile("fastrsc-threads", ".json");
            Files.delete(f);
            java.lang.management.ManagementFactory.getPlatformMXBean(com.sun.management.HotSpotDiagnosticMXBean.class)
                    .dumpThreads(f.toString(), com.sun.management.HotSpotDiagnosticMXBean.ThreadDumpFormat.JSON);
            String text = Files.readString(f, StandardCharsets.UTF_8);
            Files.delete(f);
            return text;
        } catch (IOException | RuntimeException e) {
            return "the thread dump failed: " + e;
        }
    }

    private void line(String text) {
        for (Consumer<String> l : logs) {
            l.accept(text);
        }
    }
}
