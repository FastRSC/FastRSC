package fastrsc.server.ops;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The crash reports on disk, their ring of packets, and the tool that reads them. */
class CrashReportsTest {

    private final List<String> lines = new ArrayList<>();
    private long now = 1_700_000_000_000L;

    private CrashReports reports(Path dir, long cap) {
        return new CrashReports(dir, cap, "kimchi", "coleslaw", lines::add, () -> now);
    }

    @Test
    void a_report_is_written_whole_under_its_own_name(@TempDir Path dir) throws Exception {
        Path at = reports(dir, 1 << 20).write("fail-fast", "a bug", new IllegalStateException("boom"), 42, "the state\n", "the packets\n");
        assertNotNull(at);
        assertFalse(at.getFileName().toString().endsWith(CrashReports.PART));
        String crash = Files.readString(at.resolve("crash.txt"));
        assertTrue(crash.contains("why: a bug") && crash.contains("world: kimchi") && crash.contains("realm: coleslaw")
                && crash.contains("tick: 42") && crash.contains("jar: ") && crash.contains("IllegalStateException: boom"), crash);
        assertEquals("the state\n", Files.readString(at.resolve("state.txt")));
        assertEquals("the packets\n", Files.readString(at.resolve("inbound.txt")));
        try (var s = Files.list(dir)) {
            assertEquals(List.of(at), s.toList(), "nothing left part made");
        }
    }

    @Test
    void the_same_failure_is_reported_once_in_ten_minutes(@TempDir Path dir) throws Exception {
        CrashReports r = reports(dir, 1 << 20);
        IllegalStateException e = new IllegalStateException("boom");
        assertNotNull(r.write("tick-exception", "a tick", e, 1, "", ""));
        now += 1_000;
        assertNull(r.write("tick-exception", "a tick", e, 2, "", ""));
        assertNull(r.write("tick-exception", "another", new IllegalArgumentException("other"), 2, "", ""), "one a minute");
        assertNotNull(r.write("fail-fast", "a bug", new IllegalArgumentException("other"), 2, "", ""), "a fail-fast always");
        now += CrashReports.REPEAT_MS;
        assertNotNull(r.write("tick-exception", "a tick", e, 3, "", ""));
        assertEquals(3, CrashReports.list(dir).size());
    }

    @Test
    void past_the_cap_the_oldest_go_and_the_newest_stays(@TempDir Path dir) throws Exception {
        String big = "x".repeat(4_000);
        CrashReports r = reports(dir, 10_000);
        List<Path> written = new ArrayList<>();
        for (int i = 0; i < 5; i++) {
            now += 1_000;
            written.add(r.write("fail-fast", "bug " + i, null, i, big, ""));
        }
        List<CrashReports.Bundle> left = CrashReports.list(dir);
        long total = left.stream().mapToLong(CrashReports.Bundle::bytes).sum();
        assertTrue(total <= 10_000, "within the cap: " + total);
        assertEquals(written.getLast(), left.getLast().path(), "the newest kept");
        assertFalse(Files.exists(written.getFirst()), "the oldest pruned");
        assertTrue(lines.stream().anyMatch(l -> l.contains("pruned")));
    }

    @Test
    void a_part_made_report_is_not_listed(@TempDir Path dir) throws Exception {
        Files.createDirectories(dir.resolve("20260101-000000-000-kimchi-fail-fast" + CrashReports.PART));
        assertEquals(List.of(), CrashReports.list(dir));
    }

    @Test
    void the_tool_lists_and_shows_them(@TempDir Path dir) throws Exception {
        Path at = reports(dir, 1 << 20).write("fail-fast", "a bug", null, 7, "the state\n", "the packets\n");
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        assertEquals(0, CrashTool.run(new String[] {"list", dir.toString()}, new PrintStream(bytes, true, StandardCharsets.UTF_8)));
        String listed = bytes.toString(StandardCharsets.UTF_8);
        assertTrue(listed.contains(at.getFileName().toString()) && listed.contains("a bug") && listed.contains("1 reports"), listed);
        bytes.reset();
        assertEquals(0, CrashTool.run(new String[] {"show", dir.toString(), "last"}, new PrintStream(bytes, true, StandardCharsets.UTF_8)));
        String shown = bytes.toString(StandardCharsets.UTF_8);
        assertTrue(shown.contains("why: a bug") && shown.contains("the state") && shown.contains("the packets"), shown);
    }
}
