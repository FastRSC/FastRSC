package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Instant;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * A world's log file written by a thread of its own: the lines in the calls' order with their instants, every one written
 * by a stop, and a caller never held while the disk holds the writes, the lines past what the queue keeps dropped and
 * counted.
 */
class ServerLogTest {

    @Test
    void lines_keep_their_calls_order_and_a_stop_writes_every_one(@TempDir Path dir) throws Exception {
        ServerLog log = new ServerLog(dir, "Test World");
        List<Thread> callers = new ArrayList<>();
        for (int t = 0; t < 3; t++) {
            int caller = t;
            callers.add(Thread.ofPlatform().start(() -> {
                for (int i = 0; i < 2_000; i++) {
                    log.line("caller " + caller + " line " + i);
                }
            }));
        }
        for (Thread t : callers) {
            t.join();
        }
        log.trace(new IllegalStateException("traced"));
        log.close();
        List<String> lines = Files.readAllLines(dir.resolve("test_world.log"));
        int[] next = new int[3];
        Instant last = Instant.MIN;
        int traced = -1;
        for (int i = 0; i < lines.size(); i++) {
            String l = lines.get(i);
            if (l.contains("traced")) {
                traced = i;
                break;
            }
            String[] f = l.split(" ");
            Instant at = Instant.parse(f[0]);
            assertTrue(!at.isBefore(last), "instants in the file's order at " + i);
            last = at;
            assertEquals("INFO", f[1]);
            int caller = Integer.parseInt(f[3]);
            assertEquals(next[caller]++, Integer.parseInt(f[5]), "caller " + caller + "'s lines in its order");
        }
        assertEquals(List.of(2_000, 2_000, 2_000), List.of(next[0], next[1], next[2]));
        assertEquals("java.lang.IllegalStateException: traced", lines.get(traced), "the trace after every line before it");
        assertTrue(lines.get(traced + 1).trim().startsWith("at "), lines.get(traced + 1));
    }

    @Test
    void a_caller_is_never_held_by_a_stalled_disk_and_the_lines_past_the_bound_are_dropped_and_counted(@TempDir Path dir)
            throws Exception {
        CountDownLatch released = new CountDownLatch(1);
        CountDownLatch stalled = new CountDownLatch(1);
        ByteArrayOutputStream written = new ByteArrayOutputStream();
        OutputStream disk = new OutputStream() {
            @Override
            public void write(int b) throws IOException {
                write(new byte[] {(byte) b}, 0, 1);
            }

            @Override
            public void write(byte[] b, int off, int len) throws IOException {
                stalled.countDown();
                try {
                    released.await();
                } catch (InterruptedException e) {
                    throw new IOException(e);
                }
                synchronized (written) {
                    written.write(b, off, len);
                }
            }
        };
        int held = 1 << 16;
        ServerLog log = new ServerLog(dir.resolve("stalled.log"), disk, "Stalled", held);
        log.line("line 0");
        assertTrue(stalled.await(10, java.util.concurrent.TimeUnit.SECONDS), "the writer at the disk");
        // Each line is its instant, its level and its text: 40 characters or so, so this is about twice the bound.
        int calls = 2 * held / 40;
        // The disk is let go only once every call has returned: a call held by it would never return.
        java.util.concurrent.CompletableFuture<Void> callers = java.util.concurrent.CompletableFuture.runAsync(() -> {
            for (int i = 1; i < calls; i++) {
                log.line("line " + i);
            }
        });
        callers.get(60, java.util.concurrent.TimeUnit.SECONDS);
        released.countDown();
        log.drain();
        log.line("after");
        log.line("last");
        log.close();
        String[] lines = written.toString(StandardCharsets.UTF_8).split(System.lineSeparator());
        int kept = lines.length - 3;
        for (int i = 0; i < kept; i++) {
            assertTrue(lines[i].endsWith(" INFO line " + i), "a prefix of the calls, in order: " + lines[i]);
        }
        assertTrue(kept > calls / 3 && kept < calls, kept + " of " + calls + " kept");
        assertTrue(lines[kept].endsWith(" WARN the server log dropped " + (calls - kept) + " lines while the disk held its writes"),
                lines[kept]);
        assertTrue(lines[kept + 1].endsWith(" INFO after"), "the count just before the first line kept after the gap");
        assertTrue(lines[kept + 2].endsWith(" INFO last"));
    }

    @Test
    void a_stop_writes_the_count_of_lines_dropped_at_the_end(@TempDir Path dir) throws Exception {
        CountDownLatch released = new CountDownLatch(1);
        ByteArrayOutputStream written = new ByteArrayOutputStream();
        OutputStream disk = new OutputStream() {
            @Override
            public void write(int b) throws IOException {
                write(new byte[] {(byte) b}, 0, 1);
            }

            @Override
            public void write(byte[] b, int off, int len) throws IOException {
                try {
                    released.await();
                } catch (InterruptedException e) {
                    throw new IOException(e);
                }
                written.write(b, off, len);
            }
        };
        ServerLog log = new ServerLog(dir.resolve("stopped.log"), disk, "Stopped", 100);
        log.line("one");
        log.line("two");
        log.line("three");
        log.line("four");
        released.countDown();
        log.close();
        String[] lines = written.toString(StandardCharsets.UTF_8).split(System.lineSeparator());
        assertEquals(3, lines.length, String.join("|", lines));
        assertTrue(lines[0].endsWith(" INFO one") && lines[1].endsWith(" INFO two"), String.join("|", lines));
        assertTrue(lines[2].endsWith(" WARN the server log dropped 2 lines while the disk held its writes"), lines[2]);
    }
}
