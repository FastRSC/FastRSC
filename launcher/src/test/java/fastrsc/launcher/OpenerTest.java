package fastrsc.launcher;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.URI;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.TimeUnit;
import javax.swing.SwingUtilities;
import org.junit.jupiter.api.Test;

/** Which opener takes a page or a folder on each system, and what comes after one that fails. */
class OpenerTest {

    private static final URI PAGE = URI.create("https://fastrsc.example/link");
    private static final URI FOLDER = URI.create("file:///srv/FastRSC/Radium/Plutonium/");

    /** Each step tried, in order: the command's words, or "desktop". */
    private final List<String> tried = new ArrayList<>();

    private Opener opener(String os, Integer exit, boolean desktopWorks) {
        return new Opener(os, command -> {
            tried.add(String.join(" ", command));
            if (exit == null) {
                throw new IOException("no such program");
            }
            return new Exited(exit);
        }, uri -> {
            tried.add("desktop");
            if (!desktopWorks) {
                throw new IOException("Failed to show URI");
            }
        });
    }

    @Test
    void linux_opens_with_xdg_open_first_and_not_the_desktop_when_it_exits_0() {
        assertTrue(opener("linux", 0, true).open(FOLDER));
        assertEquals(List.of("xdg-open " + FOLDER), tried);
    }

    @Test
    void linux_falls_back_to_the_desktop_when_xdg_open_exits_non_zero() {
        assertTrue(opener("linux", 4, true).open(PAGE));
        assertEquals(List.of("xdg-open " + PAGE, "desktop"), tried);
    }

    @Test
    void linux_falls_back_to_the_desktop_when_xdg_open_cannot_start() {
        assertTrue(opener("linux", null, true).open(PAGE));
        assertEquals(List.of("xdg-open " + PAGE, "desktop"), tried);
    }

    @Test
    void linux_reports_nothing_opened_when_both_fail() {
        assertFalse(opener("linux", 3, false).open(FOLDER));
        assertEquals(List.of("xdg-open " + FOLDER, "desktop"), tried);
    }

    @Test
    void an_xdg_open_still_running_after_the_wait_is_opened() {
        Opener o = new Opener("linux", command -> {
            tried.add(String.join(" ", command));
            return new Running();
        }, uri -> tried.add("desktop"));
        assertTrue(o.open(PAGE));
        assertEquals(List.of("xdg-open " + PAGE), tried);
    }

    @Test
    void windows_and_macos_try_the_desktop_first_then_their_opener() {
        assertTrue(opener("windows", 0, true).open(PAGE));
        assertEquals(List.of("desktop"), tried);
        tried.clear();
        assertTrue(opener("windows", 1, false).open(PAGE));
        assertEquals(List.of("desktop", "rundll32 url.dll,FileProtocolHandler " + PAGE), tried);
        tried.clear();
        assertTrue(opener("macos", 1, false).open(FOLDER));
        assertEquals(List.of("desktop", "open " + FOLDER), tried);
        tried.clear();
        assertFalse(opener("macos", null, false).open(FOLDER));
        assertEquals(List.of("desktop", "open " + FOLDER), tried);
    }

    @Test
    void it_refuses_swings_thread() throws Exception {
        SwingUtilities.invokeAndWait(() -> assertThrows(IllegalStateException.class, () -> opener("linux", 0, true).open(PAGE)));
        assertTrue(tried.isEmpty(), "nothing started");
    }

    /** A process that has exited with {@code exit}. */
    private static class Exited extends Process {
        private final int exit;

        Exited(int exit) {
            this.exit = exit;
        }

        @Override
        public OutputStream getOutputStream() {
            return OutputStream.nullOutputStream();
        }

        @Override
        public InputStream getInputStream() {
            return InputStream.nullInputStream();
        }

        @Override
        public InputStream getErrorStream() {
            return InputStream.nullInputStream();
        }

        @Override
        public int waitFor() {
            return exit;
        }

        @Override
        public boolean waitFor(long timeout, TimeUnit unit) {
            return true;
        }

        @Override
        public int exitValue() {
            return exit;
        }

        @Override
        public void destroy() {
        }
    }

    /** A process that never exits. */
    private static final class Running extends Exited {
        Running() {
            super(0);
        }

        @Override
        public boolean waitFor(long timeout, TimeUnit unit) {
            return false;
        }

        @Override
        public int exitValue() {
            throw new IllegalThreadStateException("running");
        }
    }
}
