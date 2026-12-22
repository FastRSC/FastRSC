package fastrsc.server.ops;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.protocol.ClientProfile;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.util.List;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * The text exposition (each family once, its help and type first; label values escaped; a histogram's buckets
 * cumulative), a world's numbers through the endpoint, and what recording them costs the game thread.
 */
class MetricsTest {

    @Test
    void each_family_is_written_once_whichever_source_wrote_it() {
        Exposition out = new Exposition();
        out.gauge("g", "A gauge.", Exposition.labels("world", "1"), 3);
        out.counter("c_total", "A counter.", new String[0], 7);
        out.gauge("g", "A gauge.", Exposition.labels("world", "2", "name", "a \"b\"\\c\nd"), 0.5);
        out.histogram("h_seconds", "A histogram.", Exposition.labels("world", "1"), new double[] {0.1, 1}, new long[] {2, 3, 4}, 12.5);
        assertEquals(String.join("\n",
                "# HELP g A gauge.",
                "# TYPE g gauge",
                "g{world=\"1\"} 3",
                "g{world=\"2\",name=\"a \\\"b\\\"\\\\c\\nd\"} 0.5",
                "# HELP c_total A counter.",
                "# TYPE c_total counter",
                "c_total 7",
                "# HELP h_seconds A histogram.",
                "# TYPE h_seconds histogram",
                "h_seconds_bucket{world=\"1\",le=\"0.1\"} 2",
                "h_seconds_bucket{world=\"1\",le=\"1\"} 5",
                "h_seconds_bucket{world=\"1\",le=\"+Inf\"} 9",
                "h_seconds_sum{world=\"1\"} 12.5",
                "h_seconds_count{world=\"1\"} 9",
                ""), out.text());
    }

    @Test
    void a_histogram_puts_each_duration_in_the_first_bucket_that_holds_it() {
        Histogram h = new Histogram(0.001, 0.01);
        h.record(1_000_000);
        h.record(1_000_001);
        h.record(10_000_000);
        h.record(50_000_000);
        Exposition out = new Exposition();
        h.write(out, "t_seconds", "T.", new String[0]);
        String text = out.text();
        assertTrue(text.contains("t_seconds_bucket{le=\"0.001\"} 1\n"), text);
        assertTrue(text.contains("t_seconds_bucket{le=\"0.01\"} 3\n"), text);
        assertTrue(text.contains("t_seconds_bucket{le=\"+Inf\"} 4\n"), text);
        assertTrue(text.contains("t_seconds_sum 0.062000001\n"), text);
    }

    @Test
    void a_worlds_numbers_are_served_on_the_loopback_address() throws Exception {
        WorldMetrics w = new WorldMetrics(7, "kimchi", "Cabbage 2");
        w.register();
        try (MetricsEndpoint m = MetricsEndpoint.start("127.0.0.1:0")) {
            w.tick(30_000_000, 12);
            w.tick(500_000_000, 13);
            w.late();
            w.skipped(2);
            w.joined(ClientProfile.Family.CUSTOM);
            w.joined(ClientProfile.Family.R235);
            w.joined(ClientProfile.Family.R235);
            w.left(ClientProfile.Family.R235);
            w.loginAnswered(64, true);
            w.loginAnswered(4, false);
            w.loginAnswered(4, false);
            w.loginAnswered(6, false);
            w.loginQueue(3);
            w.saved(5_000_000, WorldMetrics.Saved.WRITTEN);
            w.saved(1_000_000_000, WorldMetrics.Saved.UNREACHABLE);
            w.savesWaiting(1);
            w.notBuiltContained();
            w.unreachableContained();
            w.unreachableContained();
            w.pluginException();
            w.engineException();
            w.connections(() -> new int[] {13, 2});
            HttpResponse<String> r = HttpClient.newHttpClient().send(
                    HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + m.port() + "/metrics")).build(), HttpResponse.BodyHandlers.ofString());
            assertEquals(200, r.statusCode());
            assertEquals("text/plain; version=0.0.4; charset=utf-8", r.headers().firstValue("Content-Type").orElse(""));
            String body = r.body();
            String l = "world=\"7\",realm=\"kimchi\"";
            for (String line : List.of(
                    "fastrsc_world_info{world=\"7\",realm=\"kimchi\",name=\"Cabbage 2\"} 1",
                    "fastrsc_tick_seconds_bucket{" + l + ",le=\"0.05\"} 1",
                    "fastrsc_tick_seconds_bucket{" + l + ",le=\"0.64\"} 2",
                    "fastrsc_tick_seconds_count{" + l + "} 2",
                    "fastrsc_ticks_late_total{" + l + "} 1",
                    "fastrsc_ticks_skipped_total{" + l + "} 2",
                    "fastrsc_players_online{" + l + "} 13",
                    "fastrsc_realm_players_online{realm=\"kimchi\"} 13",
                    "fastrsc_players_by_family{" + l + ",family=\"custom\"} 1",
                    "fastrsc_players_by_family{" + l + ",family=\"r235\"} 1",
                    "fastrsc_connections{" + l + ",transport=\"tcp\"} 13",
                    "fastrsc_connections{" + l + ",transport=\"websocket\"} 2",
                    "fastrsc_logins_total{" + l + "} 1",
                    "fastrsc_login_refusals_total{" + l + ",code=\"4\"} 2",
                    "fastrsc_login_refusals_total{" + l + ",code=\"6\"} 1",
                    "fastrsc_login_queue{" + l + "} 3",
                    "fastrsc_save_seconds_count{" + l + "} 2",
                    "fastrsc_saves_total{" + l + ",outcome=\"written\"} 1",
                    "fastrsc_saves_total{" + l + ",outcome=\"unreachable\"} 1",
                    "fastrsc_saves_waiting{" + l + "} 1",
                    "fastrsc_not_built_contained_total{" + l + "} 1",
                    "fastrsc_unreachable_contained_total{" + l + "} 2",
                    "fastrsc_exceptions_contained_total{" + l + ",kind=\"plugin\"} 1",
                    "fastrsc_exceptions_contained_total{" + l + ",kind=\"engine\"} 1",
                    "# TYPE jvm_memory_used_bytes gauge")) {
                assertTrue(body.contains(line + "\n") || body.contains(line), line + " in\n" + body);
            }
            assertTrue(body.contains("jvm_gc_collection_seconds_count{gc=\""), body);
            HttpResponse<String> post = HttpClient.newHttpClient().send(HttpRequest.newBuilder(URI.create("http://127.0.0.1:" + m.port()
                    + "/metrics")).POST(HttpRequest.BodyPublishers.noBody()).build(), HttpResponse.BodyHandlers.ofString());
            assertEquals(405, post.statusCode());
        } finally {
            w.deregister();
        }
        assertTrue(!Metrics.scrape().contains("world=\"7\""), "a world gone is no longer shown");
    }

    @Test
    void the_address_is_host_and_port_a_port_or_off() throws Exception {
        assertEquals("127.0.0.1", MetricsEndpoint.address("9460").getHostString());
        assertEquals(9461, MetricsEndpoint.address("127.0.0.1:9461").getPort());
        assertTrue(MetricsEndpoint.address("[::1]:9461").getAddress().isLoopbackAddress());
        assertNull(MetricsEndpoint.address("off"));
        assertNull(MetricsEndpoint.start("OFF"));
        assertThrows(IllegalArgumentException.class, () -> MetricsEndpoint.address("localhost:metrics"));
    }

    /** Its cost on the machine it runs on, in the soak tier: the quick and main checks' runners share their cores. */
    @Tag("soak")
    static final class Bench {

        /**
         * What a tick's recording costs the game thread: the duration and the players online, once a tick;
         * and a login's answer and a save's completion as they happen. Measured after a warm-up, printed, and held far below
         * a tick.
         */
        @Test
        void recording_costs_the_game_thread_nanoseconds() {
            WorldMetrics w = new WorldMetrics(1, "radium", "One");
            int n = 5_000_000;
            long sink = 0;
            for (int round = 0; round < 3; round++) {
                long t0 = System.nanoTime();
                for (int i = 0; i < n; i++) {
                    w.tick(40_000_000L + (i & 0xFFFF) * 1_000, 2000);
                }
                long t1 = System.nanoTime();
                for (int i = 0; i < n; i++) {
                    w.loginAnswered(i & 7, (i & 1) == 0);
                    w.saved(2_000_000L + i, WorldMetrics.Saved.WRITTEN);
                }
                long t2 = System.nanoTime();
                sink += w.ticks();
                double perTick = (double) (t1 - t0) / n;
                double perEvent = (double) (t2 - t1) / (2.0 * n);
                if (round == 2) {
                    System.out.printf("metrics cost: %.1f ns a tick, %.1f ns a login answer or save%n", perTick, perEvent);
                    assertTrue(perTick < 1_000, "a tick's recording: " + perTick + " ns");
                    assertTrue(perEvent < 1_000, "an event's recording: " + perEvent + " ns");
                }
            }
            assertTrue(sink > 0);
        }
    }
}
