package fastrsc.web;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import jakarta.servlet.FilterChain;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.lang.management.ManagementFactory;
import java.lang.reflect.Proxy;
import java.time.Duration;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.Test;
import org.springframework.web.servlet.HandlerMapping;

/**
 * {@link SlowRequests} logs a request at or over its threshold with where its time went, and nothing of one under it;
 * {@link StallWatch} logs the process not running for its threshold.
 */
class SlowRequestsTest {

    private static final Pattern LINE = Pattern.compile("slow request: GET /api/hiscores/\\{realm} 200 in (\\d+) ms on "
            + "(.+): cpu (\\d+) ms, blocked (\\d+) ms \\((\\d+)\\), waited (\\d+) ms \\((\\d+)\\), db (\\d+) ms \\((\\d+)\\), "
            + "gc (\\d+) ms, in flight 1 then 1");

    private static HttpServletRequest request(Map<String, Object> attributes) {
        return (HttpServletRequest) Proxy.newProxyInstance(
                SlowRequestsTest.class.getClassLoader(), new Class<?>[] {HttpServletRequest.class}, (p, m, a) ->
                        switch (m.getName()) {
                            case "getMethod" -> "GET";
                            case "getRequestURI" -> "/api/hiscores/radium";
                            case "getAttribute" -> attributes.get((String) a[0]);
                            default -> throw new UnsupportedOperationException(m.getName());
                        });
    }

    private static HttpServletResponse ok() {
        return (HttpServletResponse) Proxy.newProxyInstance(
                SlowRequestsTest.class.getClassLoader(), new Class<?>[] {HttpServletResponse.class}, (p, m, a) ->
                        switch (m.getName()) {
                            case "getStatus" -> 200;
                            default -> throw new UnsupportedOperationException(m.getName());
                        });
    }

    @Test
    void aSlowRequestIsLoggedWithWhereItsTimeWent() throws Exception {
        List<String> lines = new CopyOnWriteArrayList<>();
        SlowRequests filter = new SlowRequests(Duration.ofMillis(200), lines::add);
        Object lock = new Object();
        CountDownLatch held = new CountDownLatch(1);
        Thread holder = Thread.ofPlatform().start(() -> {
            synchronized (lock) {
                held.countDown();
                try {
                    Thread.sleep(300);
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                }
            }
        });
        assertTrue(held.await(5, TimeUnit.SECONDS));
        FilterChain chain = (rq, rs) -> {
            synchronized (lock) {
                SlowRequests.database(TimeUnit.MILLISECONDS.toNanos(40));
                SlowRequests.database(TimeUnit.MILLISECONDS.toNanos(2));
            }
        };
        filter.doFilter(request(Map.of(HandlerMapping.BEST_MATCHING_PATTERN_ATTRIBUTE, "/api/hiscores/{realm}")),
                ok(), chain);
        holder.join();

        assertEquals(1, lines.size(), lines.toString());
        Matcher m = LINE.matcher(lines.getFirst());
        assertTrue(m.matches(), lines.getFirst());
        assertTrue(Long.parseLong(m.group(1)) >= 200, "took");
        assertEquals(Thread.currentThread().getName(), m.group(2));
        if (ManagementFactory.getThreadMXBean().isThreadContentionMonitoringSupported()) {
            assertTrue(Long.parseLong(m.group(4)) >= 150, "blocked on the monitor: " + m.group(4));
            assertEquals("1", m.group(5), "entered once contended");
        }
        assertEquals("42", m.group(8), "db time");
        assertEquals("2", m.group(9), "db calls");
    }

    @Test
    void aQuickRequestIsNotLoggedAndCallsOutsideOneAreNotCounted() throws Exception {
        List<String> lines = new CopyOnWriteArrayList<>();
        SlowRequests quick = new SlowRequests(Duration.ofSeconds(5), lines::add);
        quick.doFilter(request(Map.of()), ok(), (rq, rs) -> SlowRequests.database(1));
        assertEquals(List.of(), lines);

        SlowRequests.database(TimeUnit.SECONDS.toNanos(9));
        SlowRequests all = new SlowRequests(Duration.ZERO, lines::add);
        all.doFilter(request(Map.of()), ok(), (rq, rs) -> {});
        assertEquals(1, lines.size());
        assertTrue(lines.getFirst().startsWith("slow request: GET /api/hiscores/radium 200 in "), lines.getFirst());
        assertTrue(lines.getFirst().contains(", db 0 ms (0), "), lines.getFirst());
    }

    @Test
    void aStallOfTheProcessIsLogged() throws Exception {
        List<String> lines = new CopyOnWriteArrayList<>();
        CountDownLatch logged = new CountDownLatch(1);
        boolean[] stalled = {false};
        try (StallWatch _ = new StallWatch(Duration.ofMillis(200), ms -> {
                    Thread.sleep(stalled[0] ? ms : ms + 400);
                    stalled[0] = true;
                }, line -> {
                    lines.add(line);
                    logged.countDown();
                })) {
            assertTrue(logged.await(5, TimeUnit.SECONDS));
            Thread.sleep(3 * StallWatch.PERIOD_MS);
        }
        assertEquals(1, lines.size(), lines.toString());
        Matcher m = Pattern.compile("website stalled: (\\d+) ms, gc \\d+ ms").matcher(lines.getFirst());
        assertTrue(m.matches(), lines.getFirst());
        assertTrue(Long.parseLong(m.group(1)) >= 400, lines.getFirst());
    }
}
