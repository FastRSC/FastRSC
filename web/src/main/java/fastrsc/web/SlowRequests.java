package fastrsc.web;

import jakarta.servlet.Filter;
import jakarta.servlet.FilterChain;
import jakarta.servlet.ServletException;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.ServletResponse;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.lang.management.GarbageCollectorMXBean;
import java.lang.management.ManagementFactory;
import java.lang.management.ThreadInfo;
import java.lang.management.ThreadMXBean;
import java.time.Duration;
import java.util.List;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.Consumer;
import org.jspecify.annotations.Nullable;
import org.springframework.web.servlet.HandlerMapping;

/**
 * Logs each request under {@link #PATTERNS} that takes {@code slow} or more, with where its time went, one line:
 *
 * <pre>slow request: GET /api/worlds 200 in 5234 ms on http-nio-…-exec-7: cpu 3 ms, blocked 5100 ms (2), waited 0 ms (0),
 * db 0 ms (0), gc 0 ms, in flight 12 then 13</pre>
 *
 * <p>The route is the handler's pattern, else the path, never the query. {@code cpu} is the thread's own CPU time;
 * {@code blocked} the time and times it waited to enter a monitor, and {@code waited} to be woken from a wait or a park
 * (a database pool's wait among them); {@code db} the time in {@link Backend#call} and the calls; {@code gc} the
 * process's collection time meanwhile; {@code in flight} the requests under {@link #PATTERNS} in progress as it started,
 * itself included, and as it ended. A {@code -} is a count the JVM does not keep. The wait for a Tomcat thread comes
 * before the filter and is not in it: {@link StallWatch} logs the process not running at all. Thread-safe.
 */
final class SlowRequests implements Filter {

    static final String[] PATTERNS = {"/api/*"};

    private static final ThreadMXBean THREADS = ManagementFactory.getThreadMXBean();
    private static final List<GarbageCollectorMXBean> COLLECTORS = ManagementFactory.getGarbageCollectorMXBeans();
    /** The request on this thread; null outside one. */
    private static final ThreadLocal<InFlight> CURRENT = new ThreadLocal<>();

    /** A request in progress, and its database time, ns, and calls so far. */
    private static final class InFlight {
        final ServletRequest request;
        long dbNanos;
        long dbCalls;

        InFlight(ServletRequest request) {
            this.request = request;
        }
    }

    private final long slowNanos;
    private final Consumer<String> log;
    private final boolean contention;
    private final AtomicInteger inFlight = new AtomicInteger();

    /** Turns on the JVM's monitor contention counts, which {@code blocked} and {@code waited} read, where it keeps them. */
    SlowRequests(Duration slow, Consumer<String> log) {
        this.slowNanos = slow.toNanos();
        this.log = log;
        boolean c = THREADS.isThreadContentionMonitoringSupported();
        if (c) {
            THREADS.setThreadContentionMonitoringEnabled(true);
        }
        this.contention = c;
    }

    /** Counts {@code nanos} and a call to the database time of the request on this thread, if any. */
    static void database(long nanos) {
        InFlight r = CURRENT.get();
        if (r != null) {
            r.dbNanos += nanos;
            r.dbCalls++;
        }
    }

    /** The request on this thread as its line names it ({@code GET /api/site}); null outside one. */
    static @Nullable String route() {
        InFlight r = CURRENT.get();
        return r == null ? null : route(r.request);
    }

    private static String route(ServletRequest request) {
        if (!(request instanceof HttpServletRequest http)) {
            return "?";
        }
        Object pattern = http.getAttribute(HandlerMapping.BEST_MATCHING_PATTERN_ATTRIBUTE);
        return http.getMethod() + ' ' + (pattern instanceof String p ? p : http.getRequestURI());
    }

    /** The process's collection time so far, ms, over every collector. */
    static long gcMillis() {
        long ms = 0;
        for (GarbageCollectorMXBean c : COLLECTORS) {
            ms += Math.max(0, c.getCollectionTime());
        }
        return ms;
    }

    @Override
    public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
            throws IOException, ServletException {
        InFlight current = new InFlight(request);
        InFlight outer = CURRENT.get();
        CURRENT.set(current);
        int atStart = inFlight.incrementAndGet();
        long gc0 = gcMillis();
        long cpu0 = cpuNanos();
        ThreadInfo t0 = contention ? THREADS.getThreadInfo(Thread.currentThread().threadId()) : null;
        long start = System.nanoTime();
        try {
            chain.doFilter(request, response);
        } finally {
            long took = System.nanoTime() - start;
            int atEnd = inFlight.getAndDecrement();
            if (outer == null) {
                CURRENT.remove();
            } else {
                CURRENT.set(outer);
            }
            if (took >= slowNanos) {
                long cpu1 = cpuNanos();
                ThreadInfo t1 = contention ? THREADS.getThreadInfo(Thread.currentThread().threadId()) : null;
                log.accept(line(request, response, took, cpu0 < 0 || cpu1 < 0 ? -1 : cpu1 - cpu0, t0, t1, current,
                        gcMillis() - gc0, atStart, atEnd));
            }
        }
    }

    private static long cpuNanos() {
        return THREADS.isCurrentThreadCpuTimeSupported() ? THREADS.getCurrentThreadCpuTime() : -1;
    }

    private static String line(ServletRequest request, ServletResponse response, long tookNanos, long cpuNanos,
            @Nullable ThreadInfo t0, @Nullable ThreadInfo t1, InFlight current, long gcMs, int atStart, int atEnd) {
        StringBuilder s = new StringBuilder("slow request: ").append(route(request));
        if (response instanceof HttpServletResponse http) {
            s.append(' ').append(http.getStatus());
        }
        s.append(" in ").append(ms(tookNanos)).append(" ms on ").append(Thread.currentThread().getName());
        s.append(": cpu ").append(cpuNanos < 0 ? "-" : ms(cpuNanos)).append(" ms");
        boolean counted = t0 != null && t1 != null && t0.getBlockedTime() >= 0 && t1.getBlockedTime() >= 0;
        s.append(", blocked ").append(counted ? t1.getBlockedTime() - t0.getBlockedTime() : "-")
                .append(" ms (").append(counted ? t1.getBlockedCount() - t0.getBlockedCount() : "-").append(')');
        s.append(", waited ").append(counted ? t1.getWaitedTime() - t0.getWaitedTime() : "-")
                .append(" ms (").append(counted ? t1.getWaitedCount() - t0.getWaitedCount() : "-").append(')');
        s.append(", db ").append(ms(current.dbNanos)).append(" ms (").append(current.dbCalls).append(')');
        s.append(", gc ").append(gcMs).append(" ms");
        s.append(", in flight ").append(atStart).append(" then ").append(atEnd);
        return s.toString();
    }

    private static long ms(long nanos) {
        return nanos / 1_000_000;
    }
}
