package fastrsc.web.map;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;

import java.net.URI;
import java.util.Map;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicReference;
import org.junit.jupiter.api.Test;

/** Each world's link: its JVM endpoint's name at the origin, read again a second on, the last read kept on a failure. */
class WorldLinksTest {

    @Test
    void a_worlds_link_is_its_jvms_endpoint_at_the_origin_read_again_a_second_on() {
        AtomicLong now = new AtomicLong(1_000);
        AtomicInteger reads = new AtomicInteger();
        AtomicReference<Map<Integer, String>> published = new AtomicReference<>(Map.of(1, "radium-1", 2, "radium-1"));
        WorldLinks links = new WorldLinks(URI.create("wss://fastrsc.example"), () -> {
            reads.incrementAndGet();
            Map<Integer, String> m = published.get();
            if (m == null) {
                throw new IllegalStateException("the database out of reach");
            }
            return m;
        }, now::get);
        assertEquals("wss://fastrsc.example/ws/radium-1", links.url(1));
        assertEquals("wss://fastrsc.example/ws/radium-1", links.url(2), "the worlds of one JVM share its link");
        assertNull(links.url(3), "a world no endpoint serves has none");
        assertEquals(1, reads.get(), "read once for them all");

        published.set(Map.of(1, "radium-1", 2, "radium-2"));
        now.addAndGet(WorldLinks.FRESH_NANOS - 1);
        assertEquals("wss://fastrsc.example/ws/radium-1", links.url(2), "within the second, the names read");
        now.addAndGet(1);
        assertEquals("wss://fastrsc.example/ws/radium-2", links.url(2), "past it, read again");

        published.set(null);
        now.addAndGet(WorldLinks.FRESH_NANOS);
        assertEquals("wss://fastrsc.example/ws/radium-2", links.url(2), "a failed read keeps the names read before");
        assertEquals(3, reads.get());
    }

    @Test
    void an_endpoint_published_with_its_port_is_reached_through_the_proxy_or_on_that_port() {
        Map<Integer, String> published = Map.of(1, "radium-1:43490", 1001, "kimchi-1:43500", 2, "world-2:43492");
        WorldLinks proxied = new WorldLinks(URI.create("wss://fastrsc.example"), () -> published, () -> 0);
        assertEquals("wss://fastrsc.example/ws/radium-1", proxied.url(1));
        assertEquals("wss://fastrsc.example/ws/kimchi-1", proxied.url(1001));
        WorldLinks direct = new WorldLinks(URI.create("ws://127.0.0.1:9"), true, () -> published, () -> 0);
        assertEquals("ws://127.0.0.1:43490/ws/radium-1", direct.url(1));
        assertEquals("ws://127.0.0.1:43500/ws/kimchi-1", direct.url(1001));
        assertEquals("ws://127.0.0.1:43492/ws/world-2", direct.url(2), "a port a world as well as a port a realm");
        WorldLinks named = new WorldLinks(URI.create("ws://127.0.0.1:43490"), true, () -> Map.of(1, "radium-1"), () -> 0);
        assertEquals("ws://127.0.0.1:43490/ws/radium-1", named.url(1), "a name alone is at the origin");
    }
}
