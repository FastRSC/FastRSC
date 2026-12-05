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
}
