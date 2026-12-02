package fastrsc.server.audit;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * The audit log's writer: each flush numbered and written in order by a thread of the log's own, the game thread never
 * held by the disk, a waiter released only once its flush is in the file, and a stop that writes every line.
 */
class AuditLogWriterTest {

    @Test
    void a_flush_returns_at_once_and_its_waiter_goes_only_once_its_lines_are_in_the_file(@TempDir Path dir) throws Exception {
        AuditLog log = AuditLog.open(null, dir, "Test World", 1, false, line -> {});
        log.awaitWritten(log.handed());
        CountDownLatch disk = new CountDownLatch(1);
        CountDownLatch atDisk = new CountDownLatch(1);
        log.writing = seq -> {
            atDisk.countDown();
            try {
                disk.await();
            } catch (InterruptedException e) {
                throw new IllegalStateException(e);
            }
        };
        long before = log.handed();
        log.text('T', 7, "1\talice\tsave\t0\t");
        long seq = log.flush();
        assertEquals(before + 1, seq);
        assertEquals(seq, log.handed());
        assertTrue(atDisk.await(10, TimeUnit.SECONDS), "the writer at the disk");
        log.text('T', 7, "2\tbob\tsave\t0\t");
        assertEquals(seq + 1, log.flush(), "a flush while the disk holds the last is handed over too");
        Thread waiter = Thread.ofPlatform().start(() -> log.awaitWritten(seq));
        waiter.join(500);
        assertTrue(waiter.isAlive(), "the waiter held while its flush is");
        assertFalse(contents(dir).contains("alice"));
        disk.countDown();
        waiter.join(10_000);
        assertFalse(waiter.isAlive());
        assertTrue(contents(dir).contains("\talice\tsave\t"), "its lines in the file once the waiter goes");
        log.awaitWritten(seq + 1);
        log.close();
        List<String> kinds = new ArrayList<>();
        for (String l : contents(dir).split("\n")) {
            kinds.add(l.substring(0, 1) + (l.contains("alice") ? " alice" : l.contains("bob") ? " bob" : ""));
        }
        assertEquals(List.of("B", "T alice", "T bob", "Z"), kinds);
    }

    @Test
    void the_lines_of_many_flushes_keep_their_order_and_a_flush_after_the_stop_is_written_at_once(@TempDir Path dir)
            throws Exception {
        AuditLog log = AuditLog.open(null, dir, "Test World", 1, false, line -> {});
        for (int i = 0; i < 2_000; i++) {
            log.text('T', i, i + "\tsave");
            if (i % 3 == 0) {
                log.flush();
            }
        }
        log.flush();
        log.halt();
        log.text('T', 9999, "after\tsave");
        long last = log.flush();
        log.awaitWritten(last);
        String[] lines = contents(dir).split("\n");
        assertEquals("B", lines[0].substring(0, 1));
        for (int i = 0; i < 2_000; i++) {
            assertTrue(lines[i + 1].endsWith("\t" + i + "\tsave"), lines[i + 1]);
        }
        assertTrue(lines[2_001].endsWith("\tafter\tsave"), "no Z for a halt, and the late line after the rest");
        assertEquals(2_002, lines.length);
        assertEquals(2_002, log.lines());
    }

    @Test
    void a_flush_interrupted_while_it_waits_for_room_still_hands_its_lines_over(@TempDir Path dir) throws Exception {
        AuditLog log = AuditLog.start(new AuditLog(null, dir, "test_world", 1, false, line -> {}, 64), "Test World");
        log.awaitWritten(log.handed());
        CountDownLatch disk = new CountDownLatch(1);
        log.writing = seq -> {
            try {
                disk.await();
            } catch (InterruptedException e) {
                throw new IllegalStateException(e);
            }
        };
        log.text('T', 1, "1\talice\tsave\t0\t");
        long first = log.flush();
        java.util.concurrent.atomic.AtomicLong second = new java.util.concurrent.atomic.AtomicLong(-1);
        java.util.concurrent.atomic.AtomicBoolean flagged = new java.util.concurrent.atomic.AtomicBoolean();
        Thread game = Thread.ofPlatform().start(() -> {
            log.text('T', 2, "2\tbob\tsave\t0\t" + "x".repeat(80));
            second.set(log.flush());
            flagged.set(Thread.currentThread().isInterrupted());
        });
        long deadline = System.nanoTime() + 10_000_000_000L;
        while (game.getState() != Thread.State.WAITING) {
            assertTrue(System.nanoTime() < deadline, "the flush waiting for room");
            Thread.sleep(10);
        }
        game.interrupt();
        game.join(500);
        assertTrue(game.isAlive(), "still waiting for room once interrupted");
        disk.countDown();
        game.join(10_000);
        assertEquals(first + 1, second.get(), "its flush handed over and numbered");
        assertTrue(flagged.get(), "the interrupt kept for the caller");
        log.awaitWritten(second.get());
        assertTrue(contents(dir).contains("\t2\tbob\tsave\t"), "its lines written");
        log.close();
    }

    @Test
    void a_world_without_a_log_never_waits() {
        AuditLog log = new AuditLog(null);
        log.text('T', 1, "1\talice\tsave");
        assertEquals(0, log.flush());
        log.awaitWritten(log.handed());
    }

    private static String contents(Path dir) throws Exception {
        List<Path> files = new ArrayList<>();
        try (var in = Files.newDirectoryStream(dir, "*.audit")) {
            in.forEach(files::add);
        }
        files.sort(null);
        StringBuilder b = new StringBuilder();
        for (Path p : files) {
            b.append(Files.readString(p));
        }
        return b.toString();
    }
}
