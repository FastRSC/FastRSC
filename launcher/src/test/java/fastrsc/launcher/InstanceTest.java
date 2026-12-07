package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.net.InetAddress;
import java.net.ServerSocket;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.concurrent.atomic.AtomicInteger;
import javax.swing.SwingUtilities;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * One window a data folder (docs/launcher-tunnel.md §10.3): the first claims it and serves its port, a second asks it to
 * show itself and ends; a launcher started in the first's place by an update waits for it rather than show it; a stale
 * record is nothing running.
 */
class InstanceTest {

    @TempDir
    Path dir;

    @Test
    void a_second_window_shows_the_first_and_ends() throws Exception {
        AtomicInteger shown = new AtomicInteger();
        assertFalse(Instance.holdWindow(dir, 0, shown::incrementAndGet), "the first window holds the folder");
        Instance.Running first = Instance.find(dir, Instance.WINDOW);
        assertNotNull(first);
        assertEquals(ProcessHandle.current().pid(), first.pid());
        if (Files.getFileAttributeView(dir, java.nio.file.attribute.PosixFileAttributeView.class) != null) {
            assertEquals("rw-------", PosixFilePermissions.toString(Files.getPosixFilePermissions(Instance.file(dir, Instance.WINDOW))));
        }
        assertNull(Instance.find(dir, Instance.TUNNEL), "a window is no tunnel");

        AtomicInteger second = new AtomicInteger();
        assertTrue(Instance.holdWindow(dir, 0, second::incrementAndGet), "a second start ends");
        SwingUtilities.invokeAndWait(() -> {});
        assertEquals(1, shown.get(), "the first window shown");
        assertEquals(0, second.get());

        assertFalse(Instance.holdWindow(dir, first.pid(), second::incrementAndGet), "a successor waits for the window it replaces");
        SwingUtilities.invokeAndWait(() -> {});
        assertEquals(1, shown.get(), "and does not show it");

        assertEquals(401, Instance.call(first.port(), "wrong", "POST", "/window/show", Instance.ANSWER).status());
        assertEquals(405, Instance.call(first.port(), first.secret(), "GET", "/window/show", Instance.ANSWER).status());
    }

    @Test
    void a_stale_record_is_nothing_running() throws Exception {
        int port;
        try (ServerSocket s = new ServerSocket(0, 1, InetAddress.getLoopbackAddress())) {
            port = s.getLocalPort();
        }
        Files.writeString(Instance.file(dir, Instance.WINDOW), "pid=999999999\nport=" + port + "\nsecret=x\n");
        assertNull(Instance.find(dir, Instance.WINDOW), "its pid gone");
        Files.writeString(Instance.file(dir, Instance.WINDOW), "pid=" + ProcessHandle.current().pid() + "\nport=" + port + "\nsecret=x\n");
        assertNull(Instance.find(dir, Instance.WINDOW), "its port not answering");
        assertFalse(Instance.showWindow(dir));
    }
}
