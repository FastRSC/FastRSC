package fastrsc.server.net;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.StandardProtocolFamily;
import java.net.UnixDomainSocketAddress;
import java.nio.ByteBuffer;
import java.nio.channels.SocketChannel;
import java.nio.file.Path;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The hosted engine's socket takes links from its own user's processes alone ({@code SO_PEERCRED}). */
class EngineSocketTest {

    /** Whether a line holding {@code what} is logged within ten seconds. */
    private static boolean logged(List<String> lines, String what) throws InterruptedException {
        long until = System.nanoTime() + 10_000_000_000L;
        while (System.nanoTime() < until) {
            if (lines.stream().anyMatch(l -> l.contains(what))) {
                return true;
            }
            Thread.sleep(5);
        }
        return false;
    }

    @Test
    void a_link_from_a_process_of_another_user_is_refused_and_one_of_its_own_user_taken(@TempDir Path dir) throws Exception {
        String me = System.getProperty("user.name");
        String other = me + "-not";

        List<String> lines = new CopyOnWriteArrayList<>();
        try (EngineSocket _ = EngineSocket.listen(new EngineLinks(lines::add), dir.resolve("other.sock"), lines::add, other);
                SocketChannel c = SocketChannel.open(StandardProtocolFamily.UNIX)) {
            c.connect(UnixDomainSocketAddress.of(dir.resolve("other.sock")));
            c.configureBlocking(false);
            long until = System.nanoTime() + 10_000_000_000L;
            int n = 0;
            while (n == 0 && System.nanoTime() < until) {
                try {
                    n = c.read(ByteBuffer.allocate(1));
                } catch (java.io.IOException e) {
                    n = -1;
                }
                if (n == 0) {
                    Thread.sleep(5);
                }
            }
            assertEquals(-1, n, "the link closed within ten seconds");
            assertTrue(logged(lines, "from user " + me + ", not " + other + ": refused"), lines.toString());
            assertFalse(lines.stream().anyMatch(l -> l.endsWith(" opened")), "no link opened: " + lines);
        }

        List<String> own = new CopyOnWriteArrayList<>();
        try (EngineSocket _ = EngineSocket.listen(new EngineLinks(own::add), dir.resolve("own.sock"), own::add);
                SocketChannel c = SocketChannel.open(StandardProtocolFamily.UNIX)) {
            c.connect(UnixDomainSocketAddress.of(dir.resolve("own.sock")));
            assertTrue(logged(own, " opened"), "its own user's link taken: " + own);
            assertFalse(own.stream().anyMatch(l -> l.contains("refused")), own.toString());
        }
    }
}
