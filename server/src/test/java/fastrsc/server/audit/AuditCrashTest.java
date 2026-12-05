package fastrsc.server.audit;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.ArrayList;
import java.util.List;
import java.util.SplittableRandom;
import java.util.concurrent.atomic.AtomicLong;
import java.util.zip.GZIPInputStream;
import java.util.zip.GZIPOutputStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;
import org.junit.jupiter.params.provider.ValueSource;

/**
 * The audit log's compression killed at each of its points, and the next boot's: every hour's lines in its {@code .gz}
 * exactly once, whichever point it died at, the source gone only once they are; an earlier run's {@code .gz} never cut
 * into; the writer's hours never going back with the clock; and the reader reporting a broken member and reading on.
 */
class AuditCrashTest {

    private static final String PAST = "test_world-20251117-10.audit";
    /** 2025-11-17T10:00:00Z. */
    private static final long H10 = 1_763_373_600_000L;
    private static final long HOUR = 3_600_000L;

    private static byte[] hour(int size, int seed) {
        SplittableRandom r = new SplittableRandom(seed);
        StringBuilder sb = new StringBuilder(size + 100);
        while (sb.length() < size) {
            sb.append("T\t").append(H10 + r.nextInt(3_600_000)).append('\t').append(r.nextInt(5000)).append("\t1\t").append(r.nextInt(2000))
                    .append("\tStress").append(r.nextInt(12_000)).append("\tsave\t0\t\n");
        }
        return sb.substring(0, size).getBytes(StandardCharsets.US_ASCII);
    }

    private static byte[] gunzip(Path gz) throws IOException {
        try (InputStream in = new GZIPInputStream(Files.newInputStream(gz))) {
            return in.readAllBytes();
        }
    }

    private static byte[] concat(byte[] a, byte[] b) {
        byte[] out = java.util.Arrays.copyOf(a, a.length + b.length);
        System.arraycopy(b, 0, out, a.length, b.length);
        return out;
    }

    private static AuditLog unstarted(Path dir, List<String> lines) {
        AuditLog log = new AuditLog(null, dir, "test_world", 1, false, lines::add, AuditLog.HELD);
        log.slice = 128 << 10;
        return log;
    }

    /** Rounds until the queue and the file under way are done. */
    private static void compressAll(AuditLog log, Path file) {
        for (int i = 0; i < 1000 && Files.exists(file); i++) {
            log.compressSlice();
        }
    }

    /** The files a run leaves besides the hours' own. */
    private static List<String> leftovers(Path dir) throws IOException {
        List<String> out = new ArrayList<>();
        try (var files = Files.newDirectoryStream(dir)) {
            for (Path p : files) {
                String n = p.getFileName().toString();
                if (n.endsWith(".tmp") || n.endsWith(".new")) {
                    out.add(n);
                }
            }
        }
        return out;
    }

    @ParameterizedTest
    @ValueSource(strings = {"slice", "tmp written", "moved", "directory forced", "source deleted"})
    void a_kill_at_any_point_of_a_first_compression_leaves_the_hour_once_after_the_next_boot(String at, @TempDir Path dir)
            throws Exception {
        byte[] bytes = hour(400_000, 1);
        Path file = dir.resolve(PAST);
        Files.write(file, bytes);
        List<String> lines = new ArrayList<>();
        AuditLog first = unstarted(dir, lines);
        first.step = s -> {
            if (s.equals(at)) {
                throw new IllegalStateException("killed at " + s);
            }
        };
        first.rotated.add(file);
        compressAll(first, file);
        if (!at.equals("source deleted")) {
            assertTrue(Files.exists(file), "the source kept, killed at " + at);
        }
        if (Files.exists(dir.resolve(PAST + ".gz"))) {
            assertArrayEquals(bytes, gunzip(dir.resolve(PAST + ".gz")), "a gz there holds the whole hour");
        }

        AuditLog next = unstarted(dir, new ArrayList<>());
        next.rotated.add(file);
        compressAll(next, file);
        assertFalse(Files.exists(file));
        assertArrayEquals(bytes, gunzip(dir.resolve(PAST + ".gz")), "the hour once, killed at " + at);
        assertEquals(List.of(), leftovers(dir));
    }

    @ParameterizedTest
    @ValueSource(strings = {"slice", "tmp written", "appending", "moved", "directory forced", "source deleted"})
    void a_kill_at_any_point_of_adding_to_an_earlier_runs_gz_never_cuts_into_it(String at, @TempDir Path dir) throws Exception {
        byte[] before = hour(150_000, 2);
        try (OutputStream out = new GZIPOutputStream(Files.newOutputStream(dir.resolve(PAST + ".gz")))) {
            out.write(before);
        }
        byte[] bytes = hour(400_000, 3);
        Path file = dir.resolve(PAST);
        Files.write(file, bytes);
        AuditLog first = unstarted(dir, new ArrayList<>());
        first.step = s -> {
            if (s.equals(at)) {
                throw new IllegalStateException("killed at " + s);
            }
        };
        first.rotated.add(file);
        compressAll(first, file);
        byte[] seen = gunzip(dir.resolve(PAST + ".gz"));
        assertTrue(java.util.Arrays.equals(before, seen) || java.util.Arrays.equals(concat(before, bytes), seen),
                "the gz is the earlier run's, or that and the hour, killed at " + at);

        AuditLog next = unstarted(dir, new ArrayList<>());
        next.rotated.add(file);
        compressAll(next, file);
        assertFalse(Files.exists(file));
        assertArrayEquals(concat(before, bytes), gunzip(dir.resolve(PAST + ".gz")), "each once, killed at " + at);
        assertEquals(List.of(), leftovers(dir));
    }

    @Test
    void an_interrupt_in_the_end_of_a_compression_leaves_the_source_until_the_hour_is_on_disk(@TempDir Path dir) throws Exception {
        byte[] bytes = hour(300_000, 4);
        Path file = dir.resolve(PAST);
        Files.write(file, bytes);
        List<String> lines = new ArrayList<>();
        AuditLog first = unstarted(dir, lines);
        first.step = s -> {
            if (s.equals("tmp written")) {
                Thread.currentThread().interrupt();
            }
        };
        first.rotated.add(file);
        try {
            compressAll(first, file);
        } finally {
            Thread.interrupted();
        }
        assertTrue(Files.exists(file), "the source kept");
        assertEquals(1, lines.size(), "reported: " + lines);

        AuditLog next = unstarted(dir, new ArrayList<>());
        next.rotated.add(file);
        compressAll(next, file);
        assertArrayEquals(bytes, gunzip(dir.resolve(PAST + ".gz")));
        assertEquals(List.of(), leftovers(dir));
    }

    @Test
    void a_boot_queues_earlier_hours_oldest_first_and_leaves_a_later_hours_file_to_its_hour(@TempDir Path dir) throws Exception {
        for (String h : List.of("12", "09", "11", "10", "14")) {
            Files.write(dir.resolve("test_world-20251117-" + h + ".audit"), ("x" + h + "\n").getBytes(StandardCharsets.US_ASCII));
        }
        AuditLog log = new AuditLog(null, dir, "test_world", 1, false, line -> {}, AuditLog.HELD);
        log.clock = () -> H10 + 2 * HOUR + 60_000;
        AuditLog.start(log, "Test World");
        List<String> queued = new ArrayList<>();
        for (Path p : log.rotated) {
            queued.add(p.getFileName().toString());
        }
        log.close();
        assertEquals(List.of("test_world-20251117-09.audit", "test_world-20251117-10.audit", "test_world-20251117-11.audit"), queued);
        assertTrue(Files.exists(dir.resolve("test_world-20251117-14.audit")));
    }

    @Test
    void the_writer_never_goes_back_to_an_hour_it_left_when_the_clock_steps_back(@TempDir Path dir) throws Exception {
        AtomicLong now = new AtomicLong(H10 + 50 * 60_000);
        AuditLog log = new AuditLog(null, dir, "test_world", 1, false, line -> {}, AuditLog.HELD);
        log.clock = now::get;
        AuditLog.start(log, "Test World");
        log.text('T', 1, "1\tten\tsave\t0\t");
        log.awaitWritten(log.flush());
        now.set(H10 + HOUR + 5 * 60_000);
        log.text('T', 2, "2\televen\tsave\t0\t");
        log.awaitWritten(log.flush());
        now.set(H10 + 55 * 60_000);
        log.text('T', 3, "3\tstepped-back\tsave\t0\t");
        log.awaitWritten(log.flush());
        long deadline = System.nanoTime() + 10_000_000_000L;
        while (Files.exists(dir.resolve(PAST)) && System.nanoTime() < deadline) {
            Thread.sleep(50);
        }
        log.close();
        String ten = new String(gunzip(dir.resolve(PAST + ".gz")), StandardCharsets.US_ASCII);
        String eleven = Files.readString(dir.resolve("test_world-20251117-11.audit"));
        assertTrue(ten.contains("\tten\t") && !ten.contains("eleven") && !ten.contains("stepped-back"), ten);
        assertTrue(eleven.contains("\televen\t") && eleven.contains("\tstepped-back\t"), eleven);
        assertFalse(Files.exists(dir.resolve(PAST)));
    }

    @Test
    void a_boot_behind_an_earlier_runs_clock_writes_on_its_later_hour_when_that_hour_comes(@TempDir Path dir) throws Exception {
        Path eleven = dir.resolve("test_world-20251117-11.audit");
        Files.writeString(eleven, "T\t0\t0\t1\t9\tearlier-run\tsave\t0\t\t\n");
        AtomicLong now = new AtomicLong(H10 + 30 * 60_000);
        AuditLog log = new AuditLog(null, dir, "test_world", 1, false, line -> {}, AuditLog.HELD);
        log.clock = now::get;
        AuditLog.start(log, "Test World");
        log.text('T', 1, "1\tthis-run-at-ten\tsave\t0\t");
        log.awaitWritten(log.flush());
        now.set(H10 + HOUR + 60_000);
        log.text('T', 2, "2\tthis-run-at-eleven\tsave\t0\t");
        log.awaitWritten(log.flush());
        long deadline = System.nanoTime() + 10_000_000_000L;
        while (Files.exists(dir.resolve(PAST)) && System.nanoTime() < deadline) {
            Thread.sleep(50);
        }
        log.close();
        String atEleven = Files.readString(eleven);
        assertTrue(atEleven.startsWith("T\t0\t0\t1\t9\tearlier-run\t") && atEleven.contains("\tthis-run-at-eleven\t"), atEleven);
        String ten = new String(gunzip(dir.resolve(PAST + ".gz")), StandardCharsets.US_ASCII);
        assertTrue(ten.contains("\tthis-run-at-ten\t"), ten);
    }

    @Test
    void the_reader_reports_a_broken_member_and_reads_the_members_after_it(@TempDir Path dir) throws Exception {
        String a = "H\t" + (H10 + 1000) + "\t3\t1\t1\talice\tI\t42\t0\t-5\tdrop\t100\n";
        String b = "H\t" + (H10 + 2000) + "\t3\t1\t2\tbob\tI\t42\t0\t5\ttake\t100\n".repeat(50);
        String c = "H\t" + (H10 + 3000) + "\t4\t1\t3\tcarol\tI\t42\t0\t5\ttake\t101\n";
        ByteArrayOutputStream gz = new ByteArrayOutputStream();
        gz.write(member(a));
        byte[] cut = member(b);
        gz.write(cut, 0, cut.length / 2);
        gz.write(member(c));
        Files.write(dir.resolve("test_world-20251117-10.audit.gz"), gz.toByteArray());
        ByteArrayOutputStream text = new ByteArrayOutputStream();
        AuditTool.run(new String[] {dir.toString(), "Test World", "trace", "3", "42"}, new PrintStream(text, true, StandardCharsets.UTF_8));
        String out = text.toString(StandardCharsets.UTF_8);
        assertTrue(out.contains("BROKEN") && out.contains("reading on at byte " + (member(a).length + cut.length / 2)), out);
        assertTrue(out.contains("carol"), "the member after the broken one read: " + out);
        assertFalse(out.contains("no hand-over"), out);
    }

    @Test
    void the_reader_reports_a_last_member_cut_short(@TempDir Path dir) throws Exception {
        String a = "H\t" + (H10 + 1000) + "\t3\t1\t1\talice\tI\t42\t0\t-5\tdrop\t100\n";
        byte[] whole = member(a);
        byte[] cut = member("H\t" + (H10 + 2000) + "\t3\t1\t2\tbob\tI\t42\t0\t5\ttake\t100\n".repeat(20));
        ByteArrayOutputStream gz = new ByteArrayOutputStream();
        gz.write(whole);
        gz.write(cut, 0, cut.length - 3);
        Files.write(dir.resolve("test_world-20251117-10.audit.gz"), gz.toByteArray());
        ByteArrayOutputStream text = new ByteArrayOutputStream();
        AuditTool.run(new String[] {dir.toString(), "Test World", "trace", "1", "42"}, new PrintStream(text, true, StandardCharsets.UTF_8));
        String out = text.toString(StandardCharsets.UTF_8);
        assertTrue(out.contains("BROKEN") && out.contains("cut short") && out.contains("nothing after it"), out);
        assertTrue(out.contains("alice"), out);
    }

    private static String drops(int from, int to) {
        StringBuilder sb = new StringBuilder();
        for (int i = from; i < to; i++) {
            sb.append("H\t").append(H10 + 1000 + i).append("\t3\t1\t1\talice\tI\t42\t0\t-1\tdrop\t").append(100 + i).append('\n');
        }
        return sb.toString();
    }

    private static String trace(Path dir, String who) throws IOException {
        ByteArrayOutputStream text = new ByteArrayOutputStream();
        AuditTool.run(new String[] {dir.toString(), "Test World", "trace", who, "42"}, new PrintStream(text, true, StandardCharsets.UTF_8));
        return text.toString(StandardCharsets.UTF_8);
    }

    private static int count(String out, String what) {
        return out.split(java.util.regex.Pattern.quote(what), -1).length - 1;
    }

    @ParameterizedTest
    @CsvSource({"0,0", "3,0", "0,4", "3,4"})
    void the_reader_reads_an_hour_its_gz_and_its_plain_file_both_hold_once(int grown, int appended, @TempDir Path dir)
            throws Exception {
        // appended: the file grew after a first death, and its growth was added as a member of its own before a second.
        byte[] gz = member(drops(0, 5));
        if (appended > 0) {
            gz = concat(gz, member(drops(5, 5 + appended)));
        }
        Files.write(dir.resolve(PAST + ".gz"), gz);
        Files.writeString(dir.resolve(PAST), drops(0, 5 + appended + grown));
        String out = trace(dir, "1");
        for (int i = 0; i < 5 + appended + grown; i++) {
            assertEquals(1, count(out, "drop pair " + (100 + i) + " "), "pair " + (100 + i) + " once: " + out);
        }
        assertFalse(out.contains("BROKEN"), out);
    }

    @Test
    void a_plain_file_gone_between_the_listing_and_its_reading_is_nothing_to_read(@TempDir Path dir) throws Exception {
        Files.write(dir.resolve(PAST + ".gz"), member(drops(0, 2)));
        Files.createSymbolicLink(dir.resolve("test_world-20251117-11.audit"), dir.resolve("gone"));
        String out = trace(dir, "1");
        assertEquals(1, count(out, "drop pair 100 "), out);
        assertEquals(1, count(out, "drop pair 101 "), out);
    }

    /**
     * A death between the rename and the delete, a boot within the same hour writing on, a compression of the grown file
     * killed at {@code at}, and a boot within the same hour writing on again: each part once.
     */
    @ParameterizedTest
    @ValueSource(strings = {"none", "slice", "tmp written", "appending", "moved", "directory forced", "source deleted"})
    void a_source_written_on_after_its_gz_took_it_whole_adds_only_what_was_written_after(String at, @TempDir Path dir)
            throws Exception {
        byte[] first = hour(300_000, 5);
        try (OutputStream out = new GZIPOutputStream(Files.newOutputStream(dir.resolve(PAST + ".gz")))) {
            out.write(first);
        }
        byte[] after = hour(200_000, 6);
        Path file = dir.resolve(PAST);
        Files.write(file, concat(first, after));
        AuditLog log = unstarted(dir, new ArrayList<>());
        log.step = s -> {
            if (s.equals(at)) {
                throw new IllegalStateException("killed at " + s);
            }
        };
        log.rotated.add(file);
        compressAll(log, file);
        byte[] more = hour(100_000, 7);
        Files.write(file, more, StandardOpenOption.CREATE, StandardOpenOption.APPEND);

        AuditLog next = unstarted(dir, new ArrayList<>());
        next.rotated.add(file);
        compressAll(next, file);
        assertFalse(Files.exists(file));
        assertArrayEquals(concat(concat(first, after), more), gunzip(dir.resolve(PAST + ".gz")), "each byte once, killed at " + at);
        assertEquals(List.of(), leftovers(dir));
    }

    @Test
    void a_gz_s_members_that_hold_a_source_s_start_together_are_found_whatever_came_before_them(@TempDir Path dir) throws Exception {
        byte[] a = hour(50_000, 8);
        byte[] b = hour(60_000, 9);
        byte[] c = hour(70_000, 10);
        Path gz = dir.resolve(PAST + ".gz");
        Files.write(gz, concat(concat(member(new String(c, StandardCharsets.US_ASCII)), member(new String(a, StandardCharsets.US_ASCII))),
                member(new String(b, StandardCharsets.US_ASCII))));
        Path file = dir.resolve(PAST);
        Files.write(file, concat(concat(a, b), c));
        assertEquals(a.length + b.length, AuditLog.held(gz, file), "the last two, in order");
        Files.write(file, concat(b, a));
        assertEquals(b.length, AuditLog.held(gz, file), "the last alone");
        Files.write(file, concat(a, c));
        assertEquals(0, AuditLog.held(gz, file), "not in order");
        Files.write(gz, java.util.Arrays.copyOf(Files.readAllBytes(gz), (int) Files.size(gz) - 3));
        assertEquals(0, AuditLog.held(gz, file), "a member cut short holds nothing");
        assertEquals(0, AuditLog.held(dir.resolve("none.gz"), file));
    }

    @Test
    void a_legacy_member_cut_short_and_then_made_again_whole_is_read_once(@TempDir Path dir) throws Exception {
        byte[] whole = member(drops(0, 40));
        ByteArrayOutputStream gz = new ByteArrayOutputStream();
        gz.write(whole, 0, whole.length / 2);
        gz.write(whole);
        Files.write(dir.resolve(PAST + ".gz"), gz.toByteArray());
        String out = trace(dir, "1");
        assertTrue(out.contains("BROKEN") && out.contains("read there"), out);
        for (int i = 0; i < 40; i++) {
            assertEquals(1, count(out, "drop pair " + (100 + i) + " "), "pair " + (100 + i) + " once: " + out);
        }
    }

    private static byte[] member(String s) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        try (OutputStream out = new GZIPOutputStream(b)) {
            out.write(s.getBytes(StandardCharsets.US_ASCII));
        }
        return b.toByteArray();
    }
}
