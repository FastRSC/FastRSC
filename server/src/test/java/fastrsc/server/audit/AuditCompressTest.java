package fastrsc.server.audit;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.SplittableRandom;
import java.util.zip.GZIPInputStream;
import java.util.zip.GZIPOutputStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * Past hours' audit files compressed a slice at a time: the file whole and no {@code .gz} until its last slice, then the
 * {@code .gz} holding every byte and the file gone; a {@code .gz} a death left before appended to; and a stop part-way
 * leaving the file whole for the next boot to compress.
 */
class AuditCompressTest {

    private static final String PAST = "test_world-20251117-10.audit";

    private static byte[] hour(int size) {
        SplittableRandom r = new SplittableRandom(7);
        StringBuilder sb = new StringBuilder(size + 100);
        while (sb.length() < size) {
            sb.append("T\t").append(1_763_000_000_000L + r.nextInt(3_600_000)).append('\t').append(r.nextInt(5000)).append("\t1\t")
                    .append(r.nextInt(2000)).append("\tStress").append(r.nextInt(12_000)).append("\tsave\t0\t\n");
        }
        return sb.substring(0, size).getBytes(StandardCharsets.US_ASCII);
    }

    private static byte[] gunzip(Path gz) throws IOException {
        try (InputStream in = new GZIPInputStream(Files.newInputStream(gz))) {
            return in.readAllBytes();
        }
    }

    @Test
    void a_past_hours_file_is_compressed_a_slice_a_round_and_is_gone_only_once_its_gz_holds_it_all(@TempDir Path dir) throws Exception {
        byte[] bytes = hour(1_000_000);
        Path file = dir.resolve(PAST);
        Files.write(file, bytes);
        List<String> lines = new ArrayList<>();
        AuditLog log = new AuditLog(null, dir, "test_world", 1, false, lines::add, AuditLog.HELD);
        log.slice = 256 << 10;
        log.rotated.add(file);
        for (int round = 1; round <= 3; round++) {
            log.compressSlice();
            assertArrayEquals(bytes, Files.readAllBytes(file), "round " + round + ": the file whole");
            assertFalse(Files.exists(dir.resolve(PAST + ".gz")), "round " + round + ": no gz before the last slice");
        }
        log.compressSlice();
        assertFalse(Files.exists(file), "gone once read to its end");
        assertFalse(Files.exists(dir.resolve(PAST + ".gz.tmp")));
        assertArrayEquals(bytes, gunzip(dir.resolve(PAST + ".gz")));
        log.compressSlice();
        assertTrue(lines.isEmpty(), lines.toString());
    }

    @Test
    void a_gz_a_death_left_is_appended_to_as_a_member_of_its_own(@TempDir Path dir) throws Exception {
        byte[] before = "B\t0\t0\t1\t0\tan earlier run's line\n".repeat(1000).getBytes(StandardCharsets.US_ASCII);
        try (OutputStream out = new GZIPOutputStream(Files.newOutputStream(dir.resolve(PAST + ".gz")))) {
            out.write(before, 0, 10_000);
        }
        byte[] after = hour(50_000);
        Files.write(dir.resolve(PAST), after);
        AuditLog log = new AuditLog(null, dir, "test_world", 1, false, line -> {}, AuditLog.HELD);
        log.rotated.add(dir.resolve(PAST));
        log.compressSlice();
        byte[] all = gunzip(dir.resolve(PAST + ".gz"));
        assertEquals(10_000 + after.length, all.length);
        assertArrayEquals(after, java.util.Arrays.copyOfRange(all, 10_000, all.length));
        assertFalse(Files.exists(dir.resolve(PAST)));
    }

    @Test
    void a_stop_part_way_leaves_the_file_whole_and_the_next_boot_compresses_it(@TempDir Path dir) throws Exception {
        byte[] bytes = hour(1_000_000);
        Path file = dir.resolve(PAST);
        Files.write(file, bytes);
        List<String> lines = new java.util.concurrent.CopyOnWriteArrayList<>();
        AuditLog first = new AuditLog(null, dir, "test_world", 1, false, lines::add, AuditLog.HELD);
        first.slice = 64 << 10;
        AuditLog.start(first, "Test World");
        long deadline = System.nanoTime() + 10_000_000_000L;
        while (!Files.exists(dir.resolve(PAST + ".gz.tmp")) && System.nanoTime() < deadline) {
            Thread.sleep(50);
        }
        assertTrue(Files.exists(dir.resolve(PAST + ".gz.tmp")), "under way");
        first.close();
        assertArrayEquals(bytes, Files.readAllBytes(file), "the file whole after the stop");
        assertFalse(Files.exists(dir.resolve(PAST + ".gz")));
        assertTrue(lines.isEmpty(), "a stop is no failure: " + lines);

        AuditLog second = AuditLog.start(new AuditLog(null, dir, "test_world", 1, false, lines::add, AuditLog.HELD), "Test World");
        deadline = System.nanoTime() + 10_000_000_000L;
        while (Files.exists(file) && System.nanoTime() < deadline) {
            Thread.sleep(50);
        }
        second.close();
        assertFalse(Files.exists(file));
        assertFalse(Files.exists(dir.resolve(PAST + ".gz.tmp")));
        assertArrayEquals(bytes, gunzip(dir.resolve(PAST + ".gz")));
        assertTrue(lines.isEmpty(), lines.toString());
    }
}
